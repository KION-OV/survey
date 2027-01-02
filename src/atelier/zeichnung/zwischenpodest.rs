//! Vertikaler Schnitt durch zwei zusammengehörige Wandansichten.
//! Alle Koordinaten beziehen sich auf die untere Wandachse. Der Deckenrand
//! ist ohne Ausführungsbeleg nur als offener Zwischenraum bezeichnet.
use super::*;
use crate::atelier::{Modell, Wand};

pub(super) fn zeichnen(
    b: &Blatt,
    p: &Painter,
    r: Rect,
    m: &Modell,
    griffe: &mut griffe::Griffe,
) -> bool {
    let Some(wahl) = b.wand else {
        return false;
    };
    let Ok(liste) = m.fortsetzungen() else {
        return false;
    };
    let mut felder = liste
        .iter()
        .flat_map(|(&k, v)| v.iter().map(move |a| (k, a)))
        .filter(|&(k, a)| k == wahl || a.wand == wahl);
    let Some((oben, f)) = felder
        .clone()
        .find(|(_, a)| a.wand == wahl && b.loch == Some(a.loch))
        .or_else(|| felder.next())
    else {
        return false;
    };
    let unten = f.wand;
    let u = &m.waende[unten];
    let o = &m.waende[oben];
    let Some((z0, z1)) = m.wandfuss(u).zip(m.wandfuss(o)) else {
        return false;
    };
    let h = |w: &Wand| w.hoehe.or(m.ebenen[w.ebene].hoehe);
    let Some((h0, h1)) = h(u).zip(h(o)) else {
        return false;
    };
    let (a, d) = (u.station(o.a), u.station(o.b));
    let x0 = 0f64.min(a.min(d));
    let x1 = u.laenge().max(a.max(d));
    let z2 = z1 + h1;
    let klein = r.width() < 480.;
    let titel = if klein {
        "Zwischenpodest"
    } else {
        "Durchgehende Öffnung am Zwischenpodest"
    };
    let mtext = |z: f64| format!("{z:+.3}").replace('.', crate::sprache::dezimal());
    let rand = if klein { 46. } else { 78. };
    let bild = Rect::from_min_max(r.min + vec2(rand, 66.), r.max - vec2(rand, 66.));
    if bild.width() < 40. || bild.height() < 40. {
        return false;
    }
    let (zoom, pan) = if b.teilen {
        (1., Vec2::ZERO)
    } else {
        (b.zoom, b.pan)
    };
    let sc = (bild.width() / (x1 - x0) as f32).min(bild.height() / (z2 - z0) as f32) * zoom;
    let at = |s: f64, z: f64| {
        bild.center() + pan + vec2((s - (x1 + x0) * 0.5) as f32, ((z2 + z0) * 0.5 - z) as f32) * sc
    };
    let p = &p.with_clip_rect(r.shrink(2.));
    let feld = p.with_clip_rect(Rect::from_min_max(
        r.min + vec2(0., 51.),
        r.max - vec2(0., 40.),
    ));
    for (k, w, z, h) in [(unten, u, z0, h0), (oben, o, z1, h1)] {
        let rect = Rect::from_two_pos(at(u.station(w.a), z), at(u.station(w.b), z + h));
        griffe.traeger(k, rect.intersect(feld.clip_rect()));
        feld.rect(
            rect,
            0,
            Color32::from_rgb(222, 232, 235),
            Stroke::new(1.3_f32, INK),
            StrokeKind::Inside,
        );
        let y = rect.bottom();
        let anfang = at(x0, z) - vec2(rand - 6., 0.);
        strecke(&feld, anfang, pos2(rect.left(), y), INK, 1.);
        feld.text(
            anfang - vec2(0., 3.),
            Align2::LEFT_BOTTOM,
            mtext(z),
            sem(if klein { 10. } else { 12. }),
            TEAL,
        );
        let text = if klein {
            w.id.clone()
        } else {
            format!("{} · {}", w.id, m.ebenen[w.ebene].name)
        };
        if rect.width() > 120. && rect.height() > 30. {
            feld.text(
                rect.left_top() + vec2(7., 6.),
                Align2::LEFT_TOP,
                text,
                sem(12.),
                INK,
            );
        }
    }
    let y1 = at(x0, z1);
    let y0 = at(x0, z0 + h0);
    if y0.y > y1.y + 1. {
        feld.add(Shape::dashed_line(
            &[y1, at(x1, z1)],
            Stroke::new(1.4_f32, WARNUNG),
            6.,
            4.,
        ));
        feld.add(Shape::dashed_line(
            &[y0, at(x1, z0 + h0)],
            Stroke::new(1.4_f32, WARNUNG),
            6.,
            4.,
        ));
    }
    let mut marker = None;
    for (k, w, z) in [(oben, o, z1), (unten, u, z0)] {
        for (j, oe) in w.oeffnungen.iter().enumerate() {
            let Some((uk, h)) = oe.bruestung.zip(oe.hoehe) else {
                continue;
            };
            let s = u.station(w.punkt(oe.ab));
            let e = u.station(w.punkt(oe.ab + oe.breite));
            griffe.schnitt(
                b,
                w,
                (k, j),
                feld.clip_rect(),
                at(s, z + uk),
                at(e, z + uk + h),
                sc,
            );
            let rect = Rect::from_two_pos(at(s, z + uk), at(e, z + uk + h));
            let aktiv =
                (k == wahl && b.loch == Some(j)) || (b.loch.is_none() && k == unten && j == f.loch);
            let col = if aktiv { TEAL } else { SUB };
            let bg = if aktiv {
                Color32::from_rgb(210, 247, 246)
            } else {
                WHITE
            };
            feld.rect(
                rect,
                0,
                bg,
                Stroke::new(if aktiv { 2.6_f32 } else { 1.3_f32 }, col),
                StrokeKind::Inside,
            );
            if rect.width() > 25. && rect.height() > 16. {
                feld.text(rect.center(), Align2::CENTER_CENTER, &oe.id, sem(12.), col);
            }
            if k == unten && j == f.loch {
                marker = Some((rect, z + uk, z + uk + h));
            }
        }
    }
    if let Some((rect, uk, ok)) = marker {
        for (y, k) in [(rect.bottom(), uk), (rect.top(), ok)] {
            let end = at(x1, k) + vec2(rand - 7., 0.);
            let start = pos2(rect.right(), y);
            feld.add(Shape::dashed_line(
                &[start, end],
                Stroke::new(1.2_f32, TEAL),
                4.,
                3.,
            ));
            feld.circle_filled(start, 3., TEAL);
            feld.text(
                end - vec2(0., 3.),
                Align2::RIGHT_BOTTOM,
                mtext(k),
                sem(if klein { 10. } else { 12. }),
                TEAL,
            );
        }
        let info = if klein {
            format!("{} → {}  ·  {} {}", u.id, o.id, mtext(uk - z1), m.einheit)
        } else {
            crate::sprache::satz!(
                "{} → {}  ·  Schwelle {} {} ab oberem Fußboden  ·  Durchgang {} {}",
                u.id,
                o.id,
                mtext(uk - z1),
                m.einheit,
                mtext(ok - uk).trim_start_matches('+'),
                m.einheit
            )
        };
        p.text(
            r.left_top() + vec2(10., 28.),
            Align2::LEFT_TOP,
            info,
            sem(12.),
            TEAL,
        );
    }
    p.text(
        r.left_top() + vec2(10., 7.),
        Align2::LEFT_TOP,
        crate::sprache::t(titel),
        sem(14.),
        INK,
    );
    p.text(
        r.left_bottom() + vec2(10., -9.),
        Align2::LEFT_BOTTOM,
        crate::sprache::t(if klein {
            "Deckenanschluss offen"
        } else {
            "Deckenanschluss offen · Höhen im lokalen Modellbezug"
        }),
        sem(12.),
        WARNUNG,
    );
    true
}
