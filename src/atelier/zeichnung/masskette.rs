//! Außenmaß der gewählten Wand. Die drei Strecken folgen der tatsächlichen
//! Richtung A nach B, auch wenn sie im Bild von rechts nach links verläuft.
use super::geometrie::{Kante, Ziel};
use super::*;

pub(super) fn zeichnen(
    p: &Painter,
    a: Pos2,
    b: Pos2,
    umriss: Rect,
    w: &Wand,
    (wand, loch): (usize, Option<usize>),
    einheit: &str,
    griffe: &mut griffe::Griffe,
) -> Option<Rect> {
    if a.distance(b) < 23. {
        return None;
    }
    let dir = (b - a).normalized();
    let normal = vec2(dir.y, -dir.x);
    let mitte = a.lerp(b, 0.5);
    let vorzeichen = if (mitte - umriss.center()).dot(normal) >= 0. {
        1.
    } else {
        -1.
    };
    let n = normal * vorzeichen;
    let aussen = umriss.width() * 0.5 * n.x.abs() + umriss.height() * 0.5 * n.y.abs()
        - (mitte - umriss.center()).dot(n);
    let abstand = if aussen < umriss.height().min(umriss.width()) * 0.25 {
        aussen.max(0.) + 28.
    } else {
        32.
    };
    let sicht = p.clip_rect().shrink2(vec2(5., 4.));
    let offset = [n * abstand, n * 30., -n * 30.]
        .into_iter()
        .find(|delta| sicht.shrink(10.).contains(mitte + *delta))?;
    griffe.masskette = Rect::from_two_pos(a + offset, b + offset).expand(10.);
    let Some((j, werte)) =
        loch.and_then(|k| Some((k, w.oeffnungen.get(k)?.masskette(w.laenge())?)))
    else {
        let r = mass(p, a, b, w.laenge(), einheit, offset.dot(normal));
        if !w.fixiert {
            griffe.masszahl(r, Ziel::Laenge(wand));
        }
        return r.is_positive().then_some(r);
    };
    let ziel = |ix: usize| {
        Ziel::Oeffnung(
            wand,
            j,
            [Kante::Station, Kante::Breite, Kante::StationB][ix],
        )
    };
    let stellen = [
        a,
        a.lerp(b, (werte[0] / w.laenge()) as f32),
        a.lerp(b, ((werte[0] + werte[1]) / w.laenge()) as f32),
        b,
    ];
    let strich = Stroke::new(1.0_f32, SUB);
    p.line_segment([a + offset, b + offset], strich);
    for pt in stellen {
        let ende = pt + offset;
        strecke(p, pt, ende + offset.normalized() * 4., EDGE, 1.);
        strecke(
            p,
            ende - (dir + normal) * 3.,
            ende + (dir + normal) * 3.,
            SUB,
            1.3,
        );
    }
    for (pt, text) in [(a + offset - dir * 13., "A"), (b + offset + dir * 13., "B")] {
        if sicht.shrink(8.).contains(pt) {
            griffe.masskette = griffe
                .masskette
                .union(Rect::from_center_size(pt, vec2(20., 20.)));
            p.circle_filled(pt, 8., NAVY);
            p.text(pt, Align2::CENTER_CENTER, text, sem(10.), WHITE);
        }
    }
    let mut reserviert = Rect::NOTHING;
    let mut zettel = Vec::new();
    let mut einzeln = true;
    for (k, wert) in werte.iter().enumerate() {
        let text = format!("{} {einheit}", crate::anzeige::zahl(*wert, 3));
        let g = p.layout_no_wrap(text, sem(11.5), TEAL);
        let mut pt = stellen[k].lerp(stellen[k + 1], 0.5) + offset;
        // An der ersten und letzten Kante darf die Zahl ein Stück nach außen
        // rücken. Der mittlere Wert bleibt genau über der Öffnung.
        let platz = dir.x.abs() * g.size().x + dir.y.abs() * g.size().y + 10.;
        if k != 1 {
            let fehlend = (platz - stellen[k].distance(stellen[k + 1])).max(0.);
            pt += dir * if k == 0 { -fehlend / 2. } else { fehlend / 2. };
        }
        let r = Rect::from_center_size(pt, g.size() + vec2(8., 4.));
        if !sicht.contains_rect(r)
            || zettel
                .iter()
                .any(|(s, _): &(Rect, _)| s.expand(2.).intersects(r))
            || r.expand(10.).contains(a + offset - dir * 13.)
            || r.expand(10.).contains(b + offset + dir * 13.)
        {
            einzeln = false;
        }
        zettel.push((r, g));
    }
    if einzeln && !w.fixiert {
        for (ix, (r, _)) in zettel.iter().enumerate() {
            griffe.masszahl(*r, ziel(ix));
        }
    }
    if !einzeln {
        zettel.clear();
        // Auf einem kleinen Blatt wird die Kette in Leserichtung der Wand
        // zusammengefasst. Die Endpunkte A und B zeigen die Richtung.
        let t = werte.map(|x| crate::anzeige::zahl(x, 3));
        let kette = if dir.x < -0.5 {
            format!("{}  ·  {}  ·  {} {einheit}", t[2], t[1], t[0])
        } else if dir.x > 0.5 {
            format!("{}  ·  {}  ·  {} {einheit}", t[0], t[1], t[2])
        } else {
            format!("{} {einheit}", t[1])
        };
        let g = p.layout_no_wrap(kette, sem(11.), TEAL);
        let r = Rect::from_center_size(mitte + offset, g.size() + vec2(8., 4.));
        if sicht.contains_rect(r)
            && !r.expand(8.).contains(a + offset - dir * 13.)
            && !r.expand(8.).contains(b + offset + dir * 13.)
        {
            if !w.fixiert && dir.x.abs() > 0.5 {
                // In der kompakten Kette trennt die Mitte der beiden Punkte die Klickflächen.
                // Nicht dritteln, denn die Maßzahlen sind unterschiedlich breit.
                let [i, j, k] = if dir.x < 0. { [2, 1, 0] } else { [0, 1, 2] };
                let ende = |s: String| r.left() + 4. + p.layout_no_wrap(s, sem(11.), TEAL).size().x;
                let x = ende(format!("{}  ·", t[i]));
                let y = ende(format!("{}  ·  {}  ·", t[i], t[j]));
                for (ix, links, rechts) in [(i, r.left(), x), (j, x, y), (k, y, r.right())] {
                    griffe.masszahl(
                        Rect::from_min_max(pos2(links, r.top()), pos2(rechts, r.bottom())),
                        ziel(ix),
                    );
                }
            } else if !w.fixiert {
                griffe.masszahl(r, ziel(1));
            }
            zettel.push((r, g));
        } else {
            let g = p.layout_no_wrap(
                crate::sprache::satz!("Breite {} {einheit}", t[1]),
                sem(11.),
                TEAL,
            );
            let r = Rect::from_center_size(mitte + offset, g.size() + vec2(8., 4.));
            if sicht.contains_rect(r) && a.distance(b) > r.width() {
                if !w.fixiert {
                    griffe.masszahl(r, ziel(1));
                }
                zettel.push((r, g));
            }
        }
    }
    for (r, g) in zettel {
        p.rect(r, 4, WHITE, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
        p.galley(r.center() - g.size() * 0.5, g, TEAL);
        griffe.masskette = griffe.masskette.union(r);
        reserviert = reserviert.union(r);
    }
    reserviert.is_positive().then_some(reserviert)
}
