//! Gemeinsamer Blick ohne Umschreiben der Modelle. Die Überlagerung
//! verwendet ausschließlich die tatsächlich vorhandenen Achsen und Konturen.
use super::*;
use crate::atelier::abgleich::Pruefung;

pub(super) struct Bezug {
    pub huellen: [Huelle; 2],
    pub winkel: f32,
    pub hoehen: [f32; 2],
}

impl Bezug {
    pub fn neu(a: &Modell, b: &Modell, p: &Pruefung) -> Option<Self> {
        let fit = &p.einpassung;
        let e = &p.eintrag.eingabe;
        if !fit.eingehalten(e.grenze_m) || a.einheit != "m" || b.einheit != "m" {
            return None;
        }
        let [x, y, _] = fit.versatz;
        Some(Self {
            huellen: [Huelle::neu(a, [x, y]), Huelle::neu(b, [0., 0.])],
            winkel: fit.winkel as f32,
            hoehen: e.hoehen.map(|v| v as f32),
        })
    }
}

/// Die Transformation findet in f64 statt. Erst die Verschiebung zum
/// sichtbaren Ausschnitt wird für den Bildschirm auf f32 gekürzt.
pub(super) fn zeichnen(
    ui: &mut Ui,
    a: &Modell,
    b: &Modell,
    p: &Pruefung,
    auswahl: Option<usize>,
) -> Option<usize> {
    let fit = &p.einpassung;
    let e = &p.eintrag.eingabe;
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    let mut linien = Vec::new();
    for (i, m) in [a, b].into_iter().enumerate() {
        let (k, geschoss) = m
            .ebenen
            .iter()
            .enumerate()
            .find(|(_, g)| g.name == e.geschosse[i])?;
        let mut linie = |x, y| {
            let v = [x, y].map(|q| fit.xy(i, q));
            for ort in v {
                for j in 0..2 {
                    min[j] = min[j].min(ort[j]);
                    max[j] = max[j].max(ort[j]);
                }
            }
            linien.push((i, v));
        };
        for w in m.waende.iter().filter(|w| w.ebene == k) {
            linie(w.a, w.b);
        }
        for (&x, &y) in geschoss
            .kontur
            .iter()
            .zip(geschoss.kontur.iter().cycle().skip(1))
        {
            linie(x, y);
        }
    }
    if linien.is_empty() {
        ui.label(txt("Keine Achsen oder Konturen auf diesen Geschossen."));
        return None;
    }
    let breite = ui.available_width();
    let (r, antwort) = ui.allocate_exact_size(
        vec2(breite, (breite * 0.36).clamp(170., 330.)),
        Sense::click(),
    );
    let painter = ui.painter_at(r);
    painter.rect_filled(r, 6., PAPER);
    let farben = [TEAL, WARNUNG];
    let skala = ((r.width() - 28.).max(1.) as f64 / (max[0] - min[0]).max(1e-8))
        .min((r.height() - 28.).max(1.) as f64 / (max[1] - min[1]).max(1e-8));
    let bild = |v: Punkt| {
        let [x, y] = [0, 1].map(|j| ((v[j] - (max[j] + min[j]) / 2.) * skala) as f32);
        r.center() + vec2(x, y)
    };
    for (i, v) in linien {
        painter.line_segment(
            v.map(bild),
            Stroke::new(if i == 0 { 3_f32 } else { 1_f32 }, farben[i]),
        );
    }
    let mut treffer = Vec::new();
    for (j, paar) in p.vergleich.paare.iter().enumerate() {
        let mut getroffen = false;
        for (i, o) in [&paar.links, &paar.rechts].into_iter().enumerate() {
            let mitte = bild(o.mitte);
            let d =
                vec2(o.richtung[0] as f32, o.richtung[1] as f32) * (0.5 * o.breite * skala) as f32;
            painter.line_segment(
                [mitte - d, mitte + d],
                Stroke::new(if i == 0 { 7_f32 } else { 3_f32 }, farben[i]),
            );
            if Some(j) == auswahl {
                painter.circle_stroke(mitte, 8., Stroke::new(1.7_f32, INK));
            }
            getroffen |= antwort
                .interact_pointer_pos()
                .is_some_and(|p| p.distance(mitte) < 9.);
        }
        if getroffen {
            treffer.push(j);
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(bold("━ Links", 12.).color(TEAL));
        ui.label(bold("━ Rechts, eingepasst", 12.).color(WARNUNG));
        ui.label(txt(
            "Wandachsen und Konturen · Für ein eindeutiges Paar die Mitte anklicken.",
        ));
    });
    if antwort.clicked() && treffer.len() == 1 {
        Some(treffer[0])
    } else {
        None
    }
}
