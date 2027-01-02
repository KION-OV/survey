//! Getrennte Prüfung der Flächen, für die noch kein Öffnungsausschnitt
//! belegbar ist. Kein Eingriff in die Wand oder Sonnenberechnung.
use super::*;
use crate::atelier::{
    raum::{fensterstand::LUECKE, schatten},
    sichtluecken::{Status, Vorschlag},
};

pub(super) fn liste(ui: &mut Ui, m: &Modell, b: &mut Blatt, suche: &str) -> bool {
    if m.sichtluecken.is_empty() {
        return false;
    }
    let aktiv = b.loch.is_none() && b.objekt(m).is_some_and(|w| m.luecke(&w.id).is_some());
    let mut auswahl = aktiv;
    let n = m.sichtauftraege();
    let mut gefunden = false;
    let titel = RichText::new(crate::sprache::satz!("■ {n} Wände zur Nachaufnahme"))
        .strong()
        .color(LUECKE);
    CollapsingHeader::new(titel)
        .id_salt("sichtluecken")
        .default_open(false)
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt("sichtliste")
                .max_height(122.)
                .show(ui, |ui| {
                    for v in &m.sichtluecken {
                        let s = v.status(m);
                        let ort = m.waende.iter().enumerate().find(|(_, w)| w.id == v.wand);
                        let lage = ort.map_or_else(String::new, |(_, w)| {
                            format!("{} {}", w.staffel, m.ebenen[w.ebene].name)
                        });
                        let bilder = v
                            .bilder
                            .iter()
                            .map(|n| format!(" #{n}"))
                            .collect::<String>();
                        let name = format!("{} · {}", v.wand, s.text());
                        if !suche.is_empty()
                            && !format!("{name}{bilder} {lage} {} {}", v.blick, v.beleg)
                                .to_lowercase()
                                .contains(suche)
                        {
                            continue;
                        }
                        let farbe = match s {
                            Status::Geklaert => TEAL,
                            Status::Geaendert | Status::Fehlt => RED,
                            _ => LUECKE,
                        };
                        let Some((i, w)) = ort else {
                            ui.label(txt(&name).color(farbe)).on_hover_text(&v.beleg);
                            continue;
                        };
                        if ui
                            .selectable_label(
                                b.wand == Some(i) && b.loch.is_none(),
                                RichText::new(&name).color(farbe),
                            )
                            .on_hover_text(format!("{lage}{bilder}\n{}", v.blick))
                            .clicked()
                        {
                            b.wahl(Some(i), None);
                            b.ebene = w.ebene;
                            if let Some(n) = m
                                .platten(w.ebene)
                                .ok()
                                .and_then(|p| schatten::aussenseite(w, 0., w.laenge(), &p))
                            {
                                b.drehung = n[0].atan2(n[1]) as f32;
                                b.blick = 0.07;
                                b.fit();
                            }
                            auswahl = true;
                        }
                        gefunden = true;
                    }
                });
            if !gefunden {
                ui.label(txt("Keine passende Wand im Modell."));
            }
        });
    auswahl
}

pub(super) enum Aktion {
    Keine,
    Bild(usize),
    Frage(String),
}
#[derive(Default)]
pub(super) struct Editor {
    wand: String,
    beleg: String,
    blick: String,
    bilder: String,
    begruendung: String,
    fehler: String,
}
impl Editor {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        m: &mut Modell,
        k: usize,
        edit: bool,
        b: &mut Blatt,
    ) -> Aktion {
        let Some(w) = m.waende.get(k) else {
            return Aktion::Keine;
        };
        let id = w.id.clone();
        if self.wand != id {
            *self = Self {
                wand: id.clone(),
                ..Self::default()
            };
        }
        let mut aktion = Aktion::Keine;
        let mut speichern = None;
        if let Some(v) = m.luecke(&id) {
            let status = v.status(m);
            let geklaert = status == Status::Geklaert;
            let name = format!("{} · {} · {}", id, m.ebenen[w.ebene].name, status.text());
            ui.label(bold(&name, 14.).color(if geklaert { TEAL } else { LUECKE }));
            if status == Status::Geaendert {
                ui.label(
                    txt("Geometrie oder Geschossbezug geändert. Zuordnung erneut prüfen.")
                        .color(RED),
                );
            }
            ui.label(txt(&v.beleg));
            ui.horizontal_wrapped(|ui| {
                for &n in &v.bilder {
                    if ui.link(crate::sprache::satz!("Original #{n}")).clicked() {
                        aktion = Aktion::Bild(n)
                    }
                }
            });
            ui.label(bold("Benötigter Blick", 13.));
            ui.label(txt(&v.blick));
            if !geklaert {
                ui.label(txt("Für diesen Bereich gibt es keine zusätzliche Fensterfläche in der Sonnenstudie."));
                if edit && ui.button(crate::sprache::t("Prüfung mit dem KI-Agenten vorbereiten")).on_hover_text(crate::sprache::t("Ergänzt deine Frage im Agenten. Wähle die passenden Aufnahmen und prüfe den Auftrag vor dem Senden.")).clicked(){
                    aktion=Aktion::Frage(format!("Prüfe an Wand {id} die Sichtlücke anhand der angehängten Originale. Berücksichtige den in SURVEY gespeicherten Befund und die benötigte Blickrichtung. Ergänze nur die tatsächlich belegten fehlenden Fenster und Austritte. Prüfe untere Anschlüsse und Brüstungen. Bei Verdeckung offen lassen."));
                }
            }
            if !v.verlauf.is_empty() {
                ui.collapsing(crate::sprache::t("Prüfvermerke"), |ui| {
                    for e in v.verlauf.iter().rev() {
                        ui.label(txt(format!(
                            "{} · {}",
                            if e.geklaert { "Geklärt" } else { "Offen" },
                            e.begruendung
                        )));
                    }
                });
            }
            if edit {
                ui.collapsing(crate::sprache::t("Vermerk zur Nachaufnahme"), |ui| {
                    ui.add(
                        TextEdit::multiline(&mut self.begruendung)
                            .desired_rows(2)
                            .hint_text(crate::sprache::t(
                                "Was zeigt die Nachaufnahme? Quelle und Entscheidung angeben.",
                            )),
                    );
                    let ok = !self.begruendung.trim().is_empty();
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                ok,
                                Button::new(if geklaert {
                                    crate::sprache::t("Wieder öffnen")
                                } else {
                                    crate::sprache::t("Geklärt")
                                }),
                            )
                            .clicked()
                        {
                            speichern = Some(!geklaert)
                        }
                        if !geklaert
                            && ui
                                .add_enabled(ok, Button::new(crate::sprache::t("Offen halten")))
                                .clicked()
                        {
                            speichern = Some(false)
                        }
                    });
                    ui.label(txt("Der Vermerk ändert keine Maße und gibt nichts frei."));
                });
            }
            ui.separator();
        } else if edit {
            ui.collapsing(
                crate::sprache::satz!("Nachaufnahme an {id} vormerken"),
                |ui| {
                    ui.add(
                        TextEdit::multiline(&mut self.beleg)
                            .desired_rows(2)
                            .hint_text(crate::sprache::t("Was ist zu sehen, was ist verdeckt?")),
                    );
                    ui.add(
                        TextEdit::multiline(&mut self.blick)
                            .desired_rows(2)
                            .hint_text(crate::sprache::t("Standort und benötigte Blickrichtung")),
                    );
                    ui.add(
                        TextEdit::singleline(&mut self.bilder)
                            .hint_text(crate::sprache::t("Bildnummern optional, z. B. 1, 3")),
                    );
                    if ui
                        .add_enabled(
                            !self.beleg.trim().is_empty() && !self.blick.trim().is_empty(),
                            Button::new(crate::sprache::t("Vormerken")),
                        )
                        .clicked()
                    {
                        let result = crate::atelier::agentenlauf::belegnummern(&self.bilder)
                            .and_then(|bilder| {
                                m.nachaufnahme(
                                    vec![Vorschlag {
                                        waende: vec![id.clone()],
                                        bilder,
                                        beleg: self.beleg.clone(),
                                        blick: self.blick.clone(),
                                    }],
                                    true,
                                )
                            });
                        match result {
                            Ok(()) => *self = Self::default(),
                            Err(e) => self.fehler = e,
                        }
                    }
                },
            );
        }
        if let Some(ja) = speichern {
            match m.sichtvermerk(&id, ja, &self.begruendung) {
                Ok(()) => *self = Self::default(),
                Err(e) => self.fehler = e,
            }
        }
        if !self.fehler.is_empty() {
            ui.label(txt(&self.fehler).color(RED));
        }
        if b.prueffarben()
            && m.luecke(&id).is_some()
            && ui
                .small_button(crate::sprache::t("Alle Fenster zeigen"))
                .clicked()
        {
            b.wahl(None, None);
        }
        aktion
    }
}
