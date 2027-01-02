use super::*;
use crate::atelier::einpassung::{Einpassung, Paar};
#[derive(Default)]
pub(super) struct Werkzeug {
    auftrag: Einpassung,
    modus: u8,
    start: Option<Punkt>,
    fehler: String,
}
impl Werkzeug {
    pub(super) fn zeigen(
        &mut self,
        ui: &mut Ui,
        m: &Modell,
        l: &Lage,
        k: usize,
        p: &Painter,
        r: &Response,
        zentrum: Pos2,
        s: f32,
    ) -> (bool, Option<Modell>) {
        let at = |[x, y]: Punkt| zentrum + vec2(x as f32, y as f32) * s;
        let pos = |q| at(l.punkt(q));
        let eingabe = &mut self.auftrag;
        let ring = eingabe.bereich.iter().map(|q| pos(*q)).collect::<Vec<_>>();
        let mut ende = false;
        if ring.len() >= 2 {
            p.add(Shape::closed_line(ring.clone(), Stroke::new(1.5_f32, NAVY)));
        }
        for q in ring {
            p.circle_filled(q, 3., NAVY);
        }
        let mut ziel = Vec::new();
        if self.modus != 0 {
            if self.start.is_some() {
                if let Some(g) = m.gebaeude().iter().find(|g| g["id"] == l.id) {
                    ziel.extend(umriss(g).into_iter().map(|q| (q, at(q))));
                }
            } else {
                ziel.extend(
                    m.waende
                        .iter()
                        .filter(|w| w.ebene == k)
                        .flat_map(|w| [w.a, w.b])
                        .chain(m.ebenen[k].kontur.iter().copied())
                        .map(|q| (q, pos(q))),
                );
            }
            for (_, t) in &ziel {
                p.circle_filled(*t, 3.8, WHITE);
                p.circle_filled(*t, 2.7, if self.start.is_some() { TEAL } else { WARNUNG });
            }
        }
        let naechster = r.hover_pos().and_then(|q| {
            ziel.iter()
                .filter(|(_, t)| q.distance(*t) < 15.)
                .min_by(|a, b| q.distance(a.1).total_cmp(&q.distance(b.1)))
        });
        if let Some((_, t)) = naechster {
            p.circle_stroke(*t, 7., Stroke::new(2_f32, NAVY));
        }
        if r.clicked() {
            self.fehler.clear();
            if self.modus == 0 {
                if let Some(q) = r.interact_pointer_pos() {
                    let v = (q - zentrum) / s;
                    eingabe.bereich.push(l.lokal([v.x as f64, v.y as f64]));
                }
            } else if let Some((q, _)) = naechster {
                if let Some(modell) = self.start.take() {
                    eingabe.paare.push(Paar {
                        modell,
                        karte: *q,
                        kontrolle: self.modus == 2,
                    });
                } else {
                    self.start = Some(*q);
                }
            } else {
                self.fehler = "Bitte eine markierte Ecke anklicken.".into();
            }
        }
        if let Some(a) = self.start {
            p.circle_filled(pos(a), 5., WARNUNG);
            if let Some(q) = r.hover_pos() {
                p.line_segment([pos(a), q], Stroke::new(1_f32, WARNUNG));
            }
        }
        for (i, paar) in eingabe.paare.iter().enumerate() {
            let farbe = if paar.kontrolle { NAVY } else { GUT };
            let t = at(paar.karte);
            p.line_segment([pos(paar.modell), t], Stroke::new(2_f32, farbe));
            p.circle_filled(t, 4., farbe);
            p.text(
                t + vec2(4., 4.),
                Align2::LEFT_TOP,
                format!("{}{}", if paar.kontrolle { "K" } else { "P" }, i + 1),
                sem(12.),
                farbe,
            );
        }
        ui.horizontal_wrapped(|ui| {
            for (ix, t) in ["Bereich", "Passpaar", "Kontrollpaar"].iter().enumerate() {
                if ui.selectable_value(&mut self.modus, ix as u8, *t).changed() {
                    self.start = None;
                }
            }
            if ui.button(crate::sprache::t("Zurück")).clicked() {
                if self.modus == 0 {
                    eingabe.bereich.pop();
                } else if self.start.take().is_none() {
                    eingabe.paare.pop();
                }
                self.fehler.clear();
            }
            if ui.button(crate::sprache::t("Abbrechen")).clicked() {
                ende = true;
            }
        });
        ui.label(txt(if self.modus == 0 {
            crate::sprache::t("Um den zu drehenden Bereich klicken. Er gilt für alle Geschosse.")
        } else if self.start.is_none() {
            crate::sprache::t("Eine Modellecke im Bereich anklicken.")
        } else {
            crate::sprache::t("Die passende amtliche Ecke anklicken.")
        }));
        ui.add(
            TextEdit::singleline(&mut eingabe.begruendung)
                .desired_width(ui.available_width())
                .hint_text(crate::sprache::t(
                    "Beleg und Unsicherheiten des Kartenabgleichs",
                )),
        );
        if !self.fehler.is_empty() {
            ui.label(txt(&self.fehler).color(RED));
        }
        if eingabe.paare.iter().filter(|q| !q.kontrolle).count() < 2 {
            ui.label(txt(
                "Zwei Passpaare zum Ausrichten. Kontrollpaare bleiben unabhängig.",
            ));
            return (ende, None);
        }
        match eingabe.vorschau(m) {
            Err(e) => {
                ui.label(txt(e).color(WARNUNG));
            }
            Ok(v) => {
                for w in v.waende.iter().filter(|w| w.ebene == k) {
                    p.line_segment([pos(w.a), pos(w.b)], Stroke::new(1.8_f32, GUT));
                }
                let n = v.einpassungen.last().unwrap();
                let (vor, nach, kontrolle) = n.werte();
                ui.label(txt(crate::sprache::satz!(
                    "Grün · Vorschau {:+.2}° · Passpunkte {vor:.2} m → {nach:.2} m · Kontrolle {}",
                    n.drehung,
                    kontrolle.map_or("offen".into(), |x| format!("{x:.2} m"))
                )));
                if ui
                    .button(crate::sprache::satz!(
                        "{} Wände und {} Anschlüsse anpassen",
                        n.waende.len(),
                        n.anschluesse.len()
                    ))
                    .clicked()
                {
                    return (true, Some(v));
                }
            }
        }
        (ende, None)
    }
}
