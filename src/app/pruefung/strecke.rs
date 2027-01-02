//! Bezugspunkte einer zusätzlichen Messung aus der aktuellen Zeichnung nehmen.
use super::*;
use messbuch::strecke::{Art, Objekt, Stelle, Strecke};
pub(super) struct Auswahl {
    s: Strecke,
    suche: [String; 2],
}
impl Auswahl {
    pub fn neu(m: &Modell, z: Option<&Ziel>) -> Self {
        let mut art = Art::Grundriss;
        let obj = match z {
            Some(Ziel::Wand(id) | Ziel::Dicke(id) | Ziel::Lage(id)) => Objekt::Achse(id.clone()),
            Some(Ziel::Oeffnung(w, id)) => Objekt::Fenster(w.clone(), id.clone()),
            Some(Ziel::Dach(n) | Ziel::Dachfenster(n, _)) => Objekt::Dach(*n),
            Some(Ziel::Teilgeschoss(n)) => Objekt::Teil(*n),
            Some(Ziel::Platte(n)) => Objekt::Platte(*n),
            Some(Ziel::Treppe(n)) => Objekt::Lauf(*n),
            Some(Ziel::Strecke(s)) => {
                return Self {
                    s: (**s).clone(),
                    suche: Default::default(),
                }
            }
            Some(Ziel::Aufbau(n) | Ziel::Ebene(n)) => Objekt::Geschoss(n.clone()),
            _ => Objekt::Geschoss(m.ebenen.first().map(|e| e.name.clone()).unwrap_or_default()),
        };
        let ende = match obj {
            Objekt::Achse(..) | Objekt::Fenster(..) => 2,
            Objekt::Geschoss(_) => {
                art = Art::Hoehe;
                1
            }
            _ => 1,
        };
        Self {
            s: Strecke {
                von: Stelle {
                    objekt: obj.clone(),
                    nummer: 0,
                },
                bis: Stelle {
                    objekt: obj,
                    nummer: ende,
                },
                art,
            },
            suche: Default::default(),
        }
    }
    pub fn zeigen(&mut self, ui: &mut Ui, m: &Modell) -> (bool, Option<Ziel>) {
        let mut fertig = false;
        let mut ziel = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(title("Prüfstrecke", 21.));
            if ui.button(crate::sprache::t("Zurück")).clicked() {
                fertig = true;
            }
            if ui.button(crate::sprache::t("A und B tauschen")).clicked() {
                std::mem::swap(&mut self.s.von, &mut self.s.bis);
                self.suche.swap(0, 1);
            }
            if ui.button(crate::sprache::t("B am Bauteil von A")).clicked() {
                self.s.bis.objekt = self.s.von.objekt.clone();
                self.s.bis.nummer = 0;
                self.suche[1].clear();
            }
        });
        ui.label(txt(
            "Wähle die beiden Bezugspunkte. Die Strecke bleibt mit den Bauteilen verknüpft.",
        ));
        let objekte = Objekt::alle(m);
        if ui.available_width() >= 755. {
            ui.columns(2, |ui| {
                punkt(
                    &mut ui[0],
                    m,
                    "A",
                    &mut self.s.von,
                    &objekte,
                    &mut self.suche[0],
                );
                punkt(
                    &mut ui[1],
                    m,
                    "B",
                    &mut self.s.bis,
                    &objekte,
                    &mut self.suche[1],
                );
            });
        } else {
            punkt(ui, m, "A", &mut self.s.von, &objekte, &mut self.suche[0]);
            punkt(ui, m, "B", &mut self.s.bis, &objekte, &mut self.suche[1]);
        }
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            for art in [Art::Grundriss, Art::Hoehe, Art::Raum, Art::X, Art::Y] {
                ui.selectable_value(&mut self.s.art, art, art.name());
            }
        });
        let (wert, _) = self.s.ergebnis(m);
        if self.s.von == self.s.bis {
            ui.label(txt("Zwei unterschiedliche Punkte wählen.").color(WARNUNG));
        } else if self.suche.iter().any(|q| !q.trim().is_empty()) {
            ui.label(txt("Treffer für A oder B auswählen oder Suche leeren."));
        } else if wert.is_none() {
            ui.label(txt("Für diese Richtung fehlen Koordinaten. Fehlende Höhe, Dicke oder Brüstung vorher belegen.").color(WARNUNG));
        } else {
            ui.label(bold(
                crate::sprache::satz!("Modell · {}  {} m", self.s.art.name(), mass(wert)),
                16.,
            ));
            if ui
                .add(aktionstaste(crate::sprache::t(
                    "Mit eigener Messung vergleichen",
                )))
                .clicked()
            {
                ziel = Some(Ziel::Strecke(Box::new(self.s.clone())));
                fertig = true;
            }
        }
        if self.s.art.vorzeichen() {
            ui.label(txt("Ein negatives Maß bedeutet, dass B in der gewählten Richtung vor oder unter A liegt."));
        }
        zeichnen(ui, m, &self.s);
        (fertig, ziel)
    }
}
fn punkt(
    ui: &mut Ui,
    m: &Modell,
    id: &str,
    p: &mut Stelle,
    objekte: &[(Objekt, String)],
    q: &mut String,
) {
    ui.push_id(id, |ui| {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(bold(id, 16.));
                ui.add(
                    TextEdit::singleline(q)
                        .desired_width(ui.available_width() - 42.)
                        .hint_text(crate::sprache::t("Bauteil oder Geschoss suchen")),
                );
                if ui
                    .small_button("×")
                    .on_hover_text(crate::sprache::t("Suche löschen"))
                    .clicked()
                {
                    q.clear();
                }
            });
            let frage = q.trim().to_lowercase();
            let auswahl = objekte
                .iter()
                .filter(|(_, name)| frage.is_empty() || name.to_lowercase().contains(&frage))
                .collect::<Vec<_>>();
            let name = objekte
                .iter()
                .find(|(k, _)| *k == p.objekt)
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| crate::sprache::t("Bauteil wählen").into());
            let w = ui.available_width();
            ComboBox::from_id_salt("objekt")
                .width(w)
                .truncate()
                .selected_text(&name)
                .show_ui(ui, |ui| {
                    ui.set_width((w - 18.).max(60.));
                    if auswahl.is_empty() {
                        ui.label(crate::sprache::t("Keine Treffer. Suche ändern."));
                    }
                    for (o, n) in &auswahl {
                        if ui.selectable_label(p.objekt == *o, n).clicked() {
                            p.objekt = o.clone();
                            p.nummer = 0;
                            q.clear();
                        }
                    }
                })
                .response
                .on_hover_text(&name);
            if !frage.is_empty() {
                ui.label(txt(crate::sprache::satz!(
                    "{} Treffer · Bauteil aus der Liste wählen",
                    auswahl.len()
                )));
                if auswahl.len() == 1 && ui.button(&auswahl[0].1).clicked() {
                    p.objekt = auswahl[0].0.clone();
                    p.nummer = 0;
                    q.clear();
                }
            }
            let Some(b) = p.objekt.punkte(m) else {
                ui.label(txt("Der Bezug ist nicht verfügbar.").color(RED));
                return;
            };
            let t = |i: usize| {
                b.punkte.get(i).map_or_else(
                    || "Punkt wählen".into(),
                    |x| format!("P{} · {}", i + 1, x.name),
                )
            };
            ComboBox::from_id_salt("punkt")
                .width(w)
                .truncate()
                .selected_text(t(p.nummer))
                .show_ui(ui, |ui| {
                    for (i, punkt) in b.punkte.iter().enumerate() {
                        ui.selectable_value(&mut p.nummer, i, t(i))
                            .on_hover_text(punkt.text());
                    }
                });
            if let Some(k) = b.punkte.get(p.nummer) {
                ui.label(txt(k.text()));
            }
        });
    });
}

pub fn anzeigen(ui: &mut Ui, m: &Modell, s: &Strecke) {
    for (name, p) in [("A", &s.von), ("B", &s.bis)] {
        if let Some((id, p, quelle)) = p.punkt(m) {
            ui.label(txt(format!("{name} · {id} · {}  ·  {}", p.name, p.text())))
                .on_hover_text(quelle);
        } else {
            ui.label(
                txt(crate::sprache::satz!(
                    "{name} · Bezug fehlt. Die Prüfstrecke neu anlegen."
                ))
                .color(RED),
            );
        }
    }
    ui.collapsing(crate::sprache::t("Prüfstrecke anzeigen"), |ui| {
        zeichnen(ui, m, s)
    });
}
fn zeichnen(ui: &mut Ui, m: &Modell, s: &Strecke) {
    let Some([a, b]) = s.paar(m) else {
        return;
    };
    let (a, b) = (a.1.xyz, b.1.xyz);
    let horiz = Art::Grundriss.wert(a, b);
    let dx = Art::X.wert(a, b);
    let dy = Art::Y.wert(a, b);
    let dz = Art::Hoehe.wert(a, b);
    let schnitt = matches!(s.art, Art::Hoehe | Art::Raum);
    let delta = if schnitt {
        if let (Some(l), Some(z)) = (horiz, dz) {
            [l, z]
        } else if let Some(z) = dz {
            [0., z]
        } else {
            return;
        }
    } else if let (Some(x), Some(y)) = (dx, dy) {
        [x, y]
    } else {
        return;
    };
    ui.label(txt(if schnitt {
        if horiz.is_some() {
            "Schnitt durch A und B"
        } else {
            "Nur die Höhen sind bekannt"
        }
    } else {
        crate::sprache::t("Lage der Punkte · Y nach oben")
    }));
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 155.), Sense::hover());
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 6., PAPER);
    let f = ((r.width() - 82.).max(20.) as f64 / delta[0].abs().max(0.001))
        .min((r.height() - 54.) as f64 / delta[1].abs().max(0.001));
    let v = vec2((delta[0] * f) as f32, -(delta[1] * f) as f32);
    let [a, b] = [r.center() - v * 0.5, r.center() + v * 0.5];
    let h = pos2(b.x, a.y);
    let grau = Stroke::new(1_f32, SUB);
    let an = Stroke::new(2.5_f32, TEAL);
    p.line_segment([a, h], if s.art == Art::X { an } else { grau });
    p.line_segment(
        [h, b],
        if matches!(s.art, Art::Y | Art::Hoehe) {
            an
        } else {
            grau
        },
    );
    if matches!(s.art, Art::Grundriss | Art::Raum) {
        p.line_segment([a, b], an);
    }
    for (q, id, k) in [(a, "A", -1.), (b, "B", 1.)] {
        p.circle_filled(q, 5., TEAL);
        p.text(
            q + vec2(if delta[0] >= 0. { k * 15. } else { -k * 15. }, 0.),
            Align2::CENTER_CENTER,
            id,
            sem(14.),
            INK,
        );
    }
    let text = if schnitt {
        format!("Horizontal {} m · ΔZ {} m", mass(horiz), mass(dz))
    } else {
        format!("ΔX {} m · ΔY {} m", mass(dx), mass(dy))
    };
    ui.label(txt(text));
}
