//! Aufriss aus dem 3D-Tiefenpuffer, mit Höhenkoten der tatsächlichen Platten.
use super::*;
use crate::design::{INK, NAVY, WHITE};

pub(super) const FAKTOR: f32 = 0.88;

/// Platz für die Höhe auf derselben Ordinate finden. Ein nahe bei der
/// Außenkante beginnender Mittelteil darf die Koten der seitlichen
/// Teilplatten nicht verdecken. Die gezeichnete Höhe bleibt unverändert.
fn platz(r: Rect, y: f32, mitte: f32, g: Vec2, belegt: &[Rect]) -> Option<Rect> {
    let min = r.left() + g.x * 0.5 + 3.;
    let max = r.right() - g.x * 0.5 - 3.;
    if max < min {
        return None;
    }
    let fenster = |x: f32| Rect::from_center_size(pos2(x.clamp(min, max), y), g);
    let mut kandidaten = vec![mitte.clamp(min, max)];
    for t in belegt
        .iter()
        .filter(|t| t.top() <= y + g.y * 0.5 + 1. && t.bottom() >= y - g.y * 0.5 - 1.)
    {
        kandidaten.extend([t.left() - g.x * 0.5 - 3., t.right() + g.x * 0.5 + 3.]);
    }
    kandidaten
        .into_iter()
        .map(fenster)
        .filter(|t| !belegt.iter().any(|q| q.expand(0.9).intersects(*t)))
        .min_by(|a, b| {
            (a.center().x - mitte)
                .abs()
                .total_cmp(&(b.center().x - mitte).abs())
        })
}

fn farbe(m: &Modell, teil: &str) -> Color32 {
    if teil.is_empty() {
        return TEAL;
    }
    let farben = [
        Color32::from_rgb(180, 76, 15),
        Color32::from_rgb(107, 73, 170),
        Color32::from_rgb(48, 116, 76),
        NAVY,
    ];
    farben[m.staffeln.iter().position(|s| s.name == teil).unwrap_or(0) % farben.len()]
}

#[test]
fn koten_der_teilplatten_bleiben_auf_ihrer_hoehe() {
    let r = Rect::from_min_size(Pos2::ZERO, vec2(270., 160.));
    let groesse = vec2(60., 20.);
    let mut felder = Vec::new();
    for (x, y) in [(0., 60.), (0., 70.), (0., 80.), (270., 70.)] {
        let label = platz(r, y, x, groesse, &felder).unwrap();
        assert_eq!(label.center().y, y);
        assert!(r.contains_rect(label));
        assert!(!felder.iter().any(|q| q.intersects(label)));
        felder.push(label);
    }
    assert!(platz(r, 70., 0., groesse, &felder).is_none());
}

pub(super) fn koten(
    p: &Painter,
    r: Rect,
    m: &Modell,
    b: &Blatt,
    rahmen: Rect,
    _moving: bool,
    solo: bool,
) {
    let abm = rahmen.size().max(vec2(0.001, 0.001));
    let sc = ((r.width() - 76.).max(10.) / abm.x).min((r.height() - 108.).max(10.) / abm.y)
        * b.zoom
        * FAKTOR;
    let mitte = r.center() + b.pan - rahmen.center().to_vec2() * sc - vec2(0., 6.);
    let (sin, cos) = b.drehung.sin_cos();
    let x = |[x, y]: Punkt| mitte.x + sc * (cos * x as f32 - sin * y as f32);
    let farbe = |teil: &str| farbe(m, teil);
    let mut belegt = Vec::<Rect>::new();
    let mut labels = Vec::new();
    let mut eng = false;
    let stamm = m
        .ebenen
        .iter()
        .enumerate()
        .filter(|(k, _)| !solo || *k == b.ebene)
        .filter(|(_, e)| e.z.is_some())
        .flat_map(|(k, _)| {
            m.platten(k)
                .unwrap_or_default()
                .into_iter()
                .map(move |t| (k, t))
        });
    let teil = b.hoehenfilter(m);
    for (k, pl) in stamm {
        if teil.is_some_and(|s| s != pl.staffel) {
            continue;
        }
        let y = mitte.y - pl.z as f32 * sc;
        if y < r.top() + 46. || y > r.bottom() - 32. {
            continue;
        }
        let mut a = f32::INFINITY;
        let mut d = f32::NEG_INFINITY;
        for q in &pl.ring {
            a = a.min(x(*q));
            d = d.max(x(*q))
        }
        if d < r.left() || a > r.right() || d <= a {
            continue;
        }
        let col = farbe(&pl.staffel);
        let links = (a + d) * 0.5 < r.center().x
            || (pl.staffel.is_empty() && (a + d - 2. * r.center().x).abs() < 2.);
        let w: f32 = if k == b.ebene { 2.1 } else { 1.15 };
        let ein = pos2(a.max(r.left()), y);
        let aus = pos2(d.min(r.right()), y);
        p.line_segment(
            [ein, aus],
            Stroke::new(w + 1.6, Color32::from_white_alpha(178)),
        );
        p.add(Shape::dashed_line(
            &[ein, aus],
            Stroke::new(w, col),
            7.,
            2.8,
        ));
        let z = format!("{:+.3}", pl.z).replace('.', ",");
        let galley = p.layout_no_wrap(z, sem(if r.width() < 540. { 10. } else { 12. }), WHITE);
        let groesse = galley.size() + vec2(11., 5.);
        let mitte_x = if links {
            a - 0.5 * groesse.x - 8.
        } else {
            d + 0.5 * groesse.x + 8.
        };
        let pos = if links { ein } else { aus };
        p.circle_filled(pos, 3., col);
        if let Some(label) = platz(r, y, mitte_x, groesse, &belegt) {
            p.line_segment([pos, label.center()], Stroke::new(1.4_f32, col));
            labels.push((label, col, galley));
            belegt.push(label);
        } else {
            eng = true;
        }
    }
    for (label, col, galley) in labels {
        p.rect_filled(label, 3., col);
        p.galley(label.min + vec2(5.5, 2.5), galley, WHITE);
    }
    let unit = if m.einheit == "m" { "m" } else { "rel." };
    let kompakt = r.width() < 510.;
    let titel = if teil.is_some() {
        format!("Einzelansicht · OK Fußboden in {unit}")
    } else if kompakt {
        format!("Fußbodenhöhen · {unit}")
    } else {
        format!(
            "Höhen im Modell · OK Fußboden in {unit} · {:.0}°",
            b.drehung.to_degrees().rem_euclid(360.)
        )
    };
    p.text(
        r.left_top() + vec2(16., 13.),
        Align2::LEFT_TOP,
        titel,
        sem(14.),
        INK,
    );
    let mut x = r.left() + 16.;
    let mut y = r.top() + 35.;
    let kurz = kompakt || m.staffeln.len() > 1;
    for s in std::iter::once(None).chain(m.staffeln.iter().map(Some)) {
        if teil.is_some_and(|n| n != s.map_or("", |s| s.name.as_str())) {
            continue;
        }
        let (col, wort) = if let Some(s) = s {
            let delta = m.dz(&s.name);
            let anteil = s.anteil.map_or(String::new(), |v| {
                if kompakt {
                    String::new()
                } else if (v.abs() - 0.5).abs() < 0.00001 {
                    " · ½ Geschoss".into()
                } else {
                    format!(" · {v:+.2} Geschosse").replace('.', ",")
                }
            });
            let name = if kurz {
                let kurzname = s
                    .name
                    .rsplit(" · ")
                    .next()
                    .unwrap_or(&s.name)
                    .rsplit(" bei ")
                    .next()
                    .unwrap();
                if kurzname.chars().count() > 26 {
                    format!("{}…", kurzname.chars().take(23).collect::<String>())
                } else {
                    kurzname.to_owned()
                }
            } else {
                s.name.clone()
            };
            let wert = format!("{delta:+.3}").replace('.', ",");
            (farbe(&s.name), format!("{name} · {wert} {unit}{anteil}"))
        } else {
            (
                TEAL,
                if m.hauptteil.trim().is_empty() {
                    "Bezug".to_owned()
                } else {
                    format!("{} · Bezug", m.hauptteil)
                },
            )
        };
        let t = p.layout_no_wrap(wort, sem(if kompakt { 10.5 } else { 12. }), col);
        if x + t.size().x + 18. > r.right() {
            x = r.left() + 16.;
            y += 17.;
            if y > r.top() + 72. {
                break;
            }
        }
        p.circle_filled(pos2(x + 4., y + 8.), 4., col);
        let dx = t.size().x + 32.;
        p.galley(pos2(x + 14., y), t, col);
        x += dx;
    }
    p.text(
        r.left_bottom() + vec2(14., -12.),
        Align2::LEFT_BOTTOM,
        if eng {
            "Weitere Höhen beim Zoomen"
        } else if kompakt {
            "Lokaler Höhenbezug"
        } else {
            "Aufriss ohne Gelände · Ziehen dreht · Doppelklick zeigt die Bauteilhöhen"
        },
        sem(11.5),
        SUB,
    );
}
