use super::*;
use crate::atelier::balkon::Verband;
#[derive(Default)]
pub(super) struct Editor {
    auswahl: String,
    mass: String,
    offset: String,
    aussen: bool,
    beleg: String,
    fehler: String,
}
fn laenge(q: &str) -> Option<f64> {
    q.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.)
}
fn balken(ui: &mut Ui, bisher: f64, nachher: f64) {
    if nachher > 100. || nachher <= 0. {
        return;
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.), Sense::hover());
    let p = ui.painter();
    let x = r.left() + 58.;
    let faktor = (r.width() - 137.).max(12.) / bisher.max(nachher) as f32;
    for (i, t, s, farbe) in [(0., "Bisher", bisher, SUB), (1., "Neu", nachher, TEAL)] {
        let y = r.top() + i * 25. + 16.;
        p.text(pos2(r.left(), y), Align2::LEFT_CENTER, t, sem(12.), farbe);
        p.rect_filled(
            Rect::from_min_size(pos2(x, y - 4.), vec2(s as f32 * faktor, 8.)),
            1.,
            farbe,
        );
        p.text(
            pos2(r.right(), y),
            Align2::RIGHT_CENTER,
            format!("{s:.3} m"),
            sem(12.),
            farbe,
        );
    }
    p.line_segment(
        [pos2(x, r.top() + 4.), pos2(x, r.bottom() - 8.)],
        Stroke::new(1.5_f32, SUB),
    );
}
impl Editor {
    pub fn zeigen(&mut self, ui: &mut Ui, m: &mut Modell, k: usize, edit: bool) {
        let Some(w) = m.waende.get(k) else { return };
        if m.einheit != "m" || (m.flaechen.is_empty() && m.ausbau.is_none()) {
            return;
        }
        let id = w.id.clone();
        let zuletzt = m.letzte_ausladung(&id);
        let verband = m.balkon(w);
        if verband.is_none() && zuletzt.is_none() {
            return;
        }
        let key = format!("{} · {} · {}", m.id, id, m.ausladungen.len());
        if key != self.auswahl {
            *self = Self {
                auswahl: key,
                ..Self::default()
            }
        }
        let titel = verband.as_ref().map_or_else(
            || "Balkonzuordnung prüfen".to_string(),
            |v| format!("Balkontiefe · {:.3} m", v.daten.bisher_m),
        );
        let mut neu = None;
        CollapsingHeader::new(titel)
            .id_salt(("balkontiefe", &id))
            .show(ui, |ui| {
                if let Some(ix) = zuletzt {
                    let p = &m.ausladungen[ix];
                    ui.label(
                        bold(
                            if p.manuell {
                                crate::sprache::t("Manuelle Eingabe")
                            } else {
                                crate::sprache::t("Bildannahme · nachmessen")
                            },
                            13.,
                        )
                        .color(TEAL),
                    );
                    ui.label(txt(&p.auftrag.beleg));
                    if edit
                        && ui
                            .button(crate::sprache::t("Letzte Tiefenkorrektur zurücknehmen"))
                            .clicked()
                    {
                        match m.ausladung_zurueck(&id) {
                            Ok(alt) => neu = Some(alt),
                            Err(e) => self.fehler = e,
                        }
                    }
                }
                if let Some(v) = verband {
                    self.reihe(ui, m, v, edit, &mut neu);
                } else {
                    ui.label(txt("Zuordnung zu den früheren Platten prüfen.").color(WARNUNG));
                }
                if !self.fehler.is_empty() {
                    ui.label(txt(&self.fehler).color(RED));
                }
            });
        if let Some(stand) = neu {
            *m = stand;
            *self = Self::default();
        }
    }
    fn reihe(
        &mut self,
        ui: &mut Ui,
        m: &Modell,
        gruppe: Verband,
        edit: bool,
        neu: &mut Option<Modell>,
    ) {
        let mut a = gruppe.daten;
        ui.label(txt(crate::sprache::satz!(
            "Ab Wandachse · {}",
            gruppe.waende.join(", ")
        )));
        ui.label(txt("Die ganze Reihe ändert sich gemeinsam. Anschlüsse, Vorderkanten und sichtbare Aufbauten prüfen."));
        for &i in &a.flaechen {
            ui.label(txt(crate::sprache::satz!(
                "Platte {i} · {}",
                m.flaechen[i].name
            )));
        }
        for &i in &a.details {
            let d = &m.ausbau.as_ref().unwrap().details[i];
            ui.label(txt(crate::sprache::satz!("Detail {i} · {}", d.name)));
        }
        if !edit {
            return;
        }
        ui.checkbox(
            &mut self.aussen,
            crate::sprache::t("Ab Außenfläche gemessen"),
        );
        let zeile = |ui: &mut Ui, t: &str, v: &mut String| {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(t));
                ui.add(
                    TextEdit::singleline(v)
                        .char_limit(16)
                        .desired_width(76.)
                        .hint_text("m"),
                );
            });
        };
        zeile(ui, crate::sprache::t("Neue Tiefe in m"), &mut self.mass);
        if self.aussen {
            zeile(
                ui,
                crate::sprache::t("Achse bis Außenfläche in m"),
                &mut self.offset,
            );
            ui.label(txt(
                "Nur den belegten Achsabstand verwenden. Eine dargestellte Wandtiefe ist kein Maß.",
            ));
        }
        let offset = if self.aussen {
            laenge(&self.offset)
        } else {
            Some(0.)
        };
        let tiefe = laenge(&self.mass)
            .filter(|v| *v > 0.)
            .zip(offset)
            .map(|(x, y)| x + y);
        if let Some(t) = tiefe {
            balken(ui, a.bisher_m, t);
        }
        ui.add(
            TextEdit::multiline(&mut self.beleg)
                .desired_rows(2)
                .hint_text(crate::sprache::t("Beleg und Maßbezug")),
        );
        if ui
            .add_enabled(
                tiefe.is_some() && !self.beleg.trim().is_empty(),
                Button::new(crate::sprache::t("Balkonreihe anpassen")),
            )
            .clicked()
        {
            a.tiefe_m = tiefe.unwrap();
            a.beleg = if self.aussen {
                format!(
                    "Ab Außenfläche {} m, Achsabstand {} m · {}",
                    self.mass, self.offset, self.beleg
                )
            } else {
                self.beleg.clone()
            };
            match m.balkon_vorschlag(&a, true) {
                Ok(g) => *neu = Some(g),
                Err(e) => self.fehler = e,
            }
        }
        if ui
            .small_button(crate::sprache::t("Eingabe abbrechen"))
            .clicked()
        {
            *self = Self::default();
        }
    }
}
