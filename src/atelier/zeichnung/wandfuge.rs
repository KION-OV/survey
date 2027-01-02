//! Aufriss eines achsgleichen Wandpaars. Die gestrichelte Höhe ist die
//! unveränderte Nennhöhe ohne eine mögliche Verlängerung zur Dachfläche.
use super::*;

pub(super) fn zeichnen(b: &Blatt, p: &Painter, r: Rect, m: &Modell) -> bool {
    if b.loch.is_some() || m.staffeln.is_empty() {
        return false;
    }
    let Some(w) = b.objekt(m) else {
        return false;
    };
    let treffer = m.anschluesse();
    let mut felder = treffer
        .iter()
        .filter(|q| (q.frei || q.beleg.is_some()) && (q.unten == w.id || q.oben == w.id));
    let Some(f) = felder.next() else {
        return false;
    };
    if felder.next().is_some() || r.width() < 235. || r.height() < 202. {
        return false;
    }
    let (zoom, pan) = if b.teilen {
        (1., Vec2::ZERO)
    } else {
        (b.zoom, b.pan)
    };
    let p = &p.with_clip_rect(r.shrink(2.));
    let klein = r.width() < 500.;
    let beide = r.width() >= 600.;
    let einheit = if m.einheit == "m" { "m" } else { "rel." };
    let zahl = |z: f64| format!("{z:+.3}").replace('.', crate::sprache::dezimal());
    let text = |v: &str| {
        v.chars()
            .take(if klein { 15 } else { 32 })
            .collect::<String>()
    };
    let title = if klein {
        format!("{} → {}", text(&f.unten), text(&f.oben))
    } else {
        crate::sprache::satz!(
            "Wandanschluss  ·  {} → {}  ·  {:.3} {einheit}",
            text(&f.unten),
            text(&f.oben),
            f.laenge
        )
    };
    p.text(
        r.left_top() + vec2(12., 9.),
        Align2::LEFT_TOP,
        title,
        sem(14.),
        INK,
    );
    let oben = f.anschluss_z + f.hoehe_oben;
    let unten = f.anschluss_z - f.hoehe_unten;
    let t = r.top() + 61.;
    let u = r.bottom() - 73.;
    let breite = if beide { r.width() * 0.5 } else { r.width() };
    let sc = ((u - t) / (oben - unten) as f32).min((breite - 138.) / f.laenge as f32) * zoom;
    let untere = Color32::from_rgb(204, 231, 236);
    let obere = Color32::from_rgb(227, 219, 248);
    let lilat = Color32::from_rgb(99, 67, 156);
    let draw = |x: f32, korrigiert: bool| {
        let links = x - breite * 0.5;
        let feld = p.with_clip_rect(Rect::from_min_max(
            pos2(links + 1., t - 10.),
            pos2(links + breite - 1., u + 10.),
        ));
        let xyz = |s: f64, z: f64| {
            pos2(x, (t + u) * 0.5)
                + pan
                + vec2(
                    (s - f.laenge * 0.5) as f32,
                    ((oben + unten) * 0.5 - z) as f32,
                ) * sc
        };
        let rect = |a: f64, b: f64| Rect::from_two_pos(xyz(0., a), xyz(f.laenge, b));
        let ende = if korrigiert {
            f.anschluss_z
        } else {
            f.eingabe_kopf_z
        };
        let gebunden = f.beleg.is_some();
        let name = match (korrigiert, gebunden) {
            (true, true) => "Gebundener Anschluss",
            (true, false) => "Vorschau der Bindung",
            (false, true) => "Ursprüngliche Höhen",
            (false, false) => "Offene Überlagerung",
        };
        p.text(
            pos2(x, t - 26.),
            Align2::CENTER_TOP,
            crate::sprache::t(name),
            sem(12.5),
            if korrigiert { TEAL } else { WARNUNG },
        );
        for (bereich, hintergrund, linie) in [
            (rect(unten, ende), untere, TEAL),
            (rect(f.anschluss_z, oben), obere, lilat),
        ] {
            feld.rect(
                bereich,
                0,
                hintergrund,
                Stroke::new(1.5_f32, linie),
                StrokeKind::Inside,
            );
        }
        let band = rect(f.anschluss_z, f.eingabe_kopf_z);
        if !korrigiert && band.height() > 0. {
            feld.rect_filled(band, 0, Color32::from_rgb(251, 222, 193));
            let schraffur = feld.with_clip_rect(band);
            let mut x = band.left().max(links) - band.height();
            let rest = band.right().min(links + breite);
            while x <= rest {
                strecke(
                    &schraffur,
                    pos2(x, band.bottom()),
                    pos2(x + band.height(), band.top()),
                    Color32::from_rgb(219, 162, 100),
                    1.,
                );
                let next = x + 10.;
                if next <= x {
                    break;
                }
                x = next;
            }
        }
        let notiz = |a: f64, b: f64, id: &str, farbe: Color32| {
            let bereich = rect(a, b);
            if bereich.height() > 17. && bereich.width() > 28. {
                feld.text(
                    bereich.center(),
                    Align2::CENTER_CENTER,
                    text(id),
                    sem(12.),
                    farbe,
                );
            }
        };
        notiz(unten, f.anschluss_z, &f.unten, TEAL);
        notiz(f.eingabe_kopf_z, oben, &f.oben, lilat);
        for (z, rechts, col) in [
            (unten, false, TEAL),
            (f.anschluss_z, false, TEAL),
            (f.eingabe_kopf_z, true, WARNUNG),
            (oben, true, lilat),
        ] {
            let l = xyz(0., z);
            let d = xyz(f.laenge, z);
            let end = if rechts {
                d + vec2(60., 0.)
            } else {
                l - vec2(60., 0.)
            };
            let start = if rechts { l } else { d };
            if z == f.eingabe_kopf_z {
                feld.add(Shape::dashed_line(
                    &[start, end],
                    Stroke::new(1.3_f32, col),
                    5.,
                    3.,
                ));
            } else {
                strecke(&feld, start, end, col, 1.3);
            }
            feld.text(
                end - vec2(0., 2.),
                if rechts {
                    Align2::RIGHT_BOTTOM
                } else {
                    Align2::LEFT_BOTTOM
                },
                zahl(z),
                sem(11.5),
                col,
            );
        }
    };
    if beide {
        draw(r.left() + breite * 0.5, false);
        draw(r.right() - breite * 0.5, true);
    } else {
        draw(r.center().x, f.beleg.is_some());
    }
    let status = if f.beleg.is_some() {
        "Gebunden"
    } else {
        "Offen"
    };
    let status = crate::sprache::t(status);
    let hinweis = if klein {
        format!("{status} · Δ {:.3} {einheit}", f.ueberdeckung)
    } else {
        crate::sprache::satz!(
            "{status}  ·  Überdeckung vor Bindung {:.3} {einheit}  ·  Anschluss {} {einheit}",
            f.ueberdeckung,
            zahl(f.anschluss_z)
        )
    };
    p.text(
        r.left_bottom() + vec2(12., -34.),
        Align2::LEFT_BOTTOM,
        hinweis,
        sem(12.5),
        INK,
    );
    p.text(
        r.left_bottom() + vec2(12., -10.),
        Align2::LEFT_BOTTOM,
        crate::sprache::t(if klein {
            "Nennhöhen ohne Dachprofil"
        } else {
            "Gestrichelt · Eingabehöhe der unteren Wand vor der Bindung, ohne Dachprofil"
        }),
        sem(11.5),
        SUB,
    );
    true
}
