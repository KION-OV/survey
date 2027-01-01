//! Ansichtszustand gehört zum Fenster, nie zum gespeicherten Projekt.
use super::*;
use egui::Ui;
use std::sync::Weak;

#[derive(Default)]
/// Zustand genau einer PLAN-Ansicht mit eigener Auswahl und Geschossfilterung.
pub struct Fenster {
    quelle: Weak<Gebaeude>,
    ansicht: Option<Ansicht>,
    nur_geschoss: Option<usize>,
    bezug: Option<String>,
    auswahl: Option<String>,
}
/// Ein Klick auf eine leere Fläche hebt die Auswahl auf. Ein Bauteil ohne
/// Treffer im Fachbaum behält seinen eigenen Objektbezug in der 3D-Ansicht.
pub enum Wahl {
    /// Auswahl beibehalten.
    Unveraendert,
    /// Auswahl aufheben.
    Leer,
    /// Auswahl in den Fachbestand übertragen.
    Objekt {
        /// Ursprüngliche Objektkennung.
        token: String,
        /// Zugehöriger Geschossindex.
        ebene: usize,
    },
}
impl Fenster {
    /// Zuletzt aufgebaute Ansicht, sofern vorhanden.
    pub fn ansicht(&self) -> Option<&Ansicht> {
        self.ansicht.as_ref()
    }
    /// Löscht Quellbezug, Ansicht, Filter und Auswahl.
    pub fn verwerfen(&mut self) {
        *self = Self::default()
    }
    fn wechseln(&mut self, quelle: &Arc<Gebaeude>, geschoss: Option<usize>) -> R<()> {
        let neu = !Weak::ptr_eq(&self.quelle, &Arc::downgrade(quelle));
        if !neu && self.nur_geschoss == geschoss && self.ansicht.is_some() {
            return Ok(());
        }
        let alt = if neu { None } else { self.ansicht.take() };
        self.verwerfen();
        self.quelle = Arc::downgrade(quelle);
        self.nur_geschoss = geschoss;
        let paket = if let Some(ix) = geschoss {
            Arc::new(Paket {
                schema: quelle.paket.schema.clone(),
                staende: quelle.paket.staende.clone(),
                objekte: quelle
                    .paket
                    .objekte
                    .iter()
                    .filter(|o| quelle.geschosse.get(&o.kennung.id) == Some(&ix))
                    .cloned()
                    .collect(),
            })
        } else {
            Arc::clone(&quelle.paket)
        };
        if paket.objekte.is_empty() {
            return Ok(());
        }
        let mut ansicht = Ansicht::geteilt(paket, &quelle.paket.staende)?;
        if let Some(v) = alt {
            ansicht.viewer.blick.yaw = v.viewer.blick.yaw;
            ansicht.viewer.blick.pitch = v.viewer.blick.pitch;
            ansicht.viewer.cpu = v.viewer.cpu;
            ansicht.filtern(
                v.ebenen()
                    .filter(|(k, an)| !*an && ansicht.ebenen().any(|(s, _)| s == *k))
                    .map(|(k, _)| k.to_string())
                    .collect(),
            )?;
        }
        self.ansicht = Some(ansicht);
        Ok(())
    }
    fn pruefen(&mut self, daten: &Grundlage, stand: (&str, &str, &str, &str)) -> R<Arc<Gebaeude>> {
        if let Err(e) = daten.abgleichen(stand.0, stand.1, stand.2, stand.3) {
            self.verwerfen();
            return Err(e);
        }
        match &daten.0 {
            Some(Ok(g)) => Ok(g.clone()),
            _ => Err("Kein gültiger Modellstand.".into()),
        }
    }
    /// Der Host gibt den unabhängig geprüften Projekt-, Modell-, Revisions- und
    /// Inhaltsbezug sowie die momentan im Fachbaum gewählte Kennung mit.
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        daten: &Grundlage,
        stand: (&str, &str, &str, &str),
        ebene: usize,
        wahl: Option<&str>,
        hoehe: f32,
    ) -> R<Wahl> {
        let g = self.pruefen(daten, stand)?;
        if !Weak::ptr_eq(&self.quelle, &Arc::downgrade(&g)) {
            self.verwerfen()
        }
        let mut nur = self.nur_geschoss.is_some();
        let anfang = ui.cursor().min.y;
        self.wechseln(&g, nur.then_some(ebene))?;
        let vorher = nur;
        if wahl != self.bezug.as_deref() {
            self.bezug = wahl.map(str::to_owned);
            self.auswahl = self.bezug.clone();
        }
        let id = self.auswahl.as_deref();
        ui.horizontal_wrapped(|ui| -> R<()> {
            ui.menu_button(
                if nur {
                    "Aktives Geschoss"
                } else {
                    "Gesamtmodell"
                },
                |ui| {
                    for (wert, beschreibung) in
                        [(false, "Gesamtes Modell"), (true, "Nur aktives Geschoss")]
                    {
                        if ui.selectable_value(&mut nur, wert, beschreibung).clicked() {
                            ui.close_menu();
                        }
                    }
                },
            );
            if let Some(a) = self.ansicht.as_mut() {
                a.abgleichen(&g.paket.staende)?;
                let k = id
                    .and_then(|id| a.sichtbar().obj.iter().find(|k| k.id == id))
                    .cloned();
                a.viewer.gruppe = k.as_ref().map(|k| k.gruppe.clone());
                a.kurzleiste(ui, Sprache::De)?;
                if let Some(k) = k {
                    if ui.available_width() > 120. {
                        ui.add(egui::Label::new(egui::RichText::new(&k.titel).strong()).truncate())
                            .on_hover_text(k.titel);
                    }
                }
            }
            if !g.hinweise.is_empty() {
                ui.menu_button(format!("Hinweise · {}", g.hinweise.len()), |ui| {
                    ui.set_max_width(360.);
                    egui::ScrollArea::vertical()
                        .max_height(240.)
                        .show(ui, |ui| {
                            for text in g.hinweise.iter().take(100) {
                                ui.label(text);
                            }
                            if g.hinweise.len() > 100 {
                                ui.label("Weitere Hinweise liegen vor.");
                            }
                        });
                });
            }
            Ok(())
        })
        .inner?;
        if vorher != nur {
            self.wechseln(&g, nur.then_some(ebene))?;
        }
        let Some(a) = self.ansicht.as_mut() else {
            ui.label("Dieses Geschoss enthält keine sichtbaren 3D-Objekte.");
            return Ok(Wahl::Unveraendert);
        };
        a.abgleichen(&g.paket.staende)?;
        a.viewer.gruppe = self
            .auswahl
            .as_deref()
            .and_then(|id| a.sichtbar().obj.iter().find(|k| k.id == id))
            .map(|k| k.gruppe.clone());
        if self.auswahl.is_some() && a.viewer.gruppe.is_none() && !a.sichtbar().obj.is_empty() {
            ui.small("Die Auswahl ist in dieser Ansicht nicht sichtbar.");
        }
        let hoehe = hoehe - (ui.cursor().min.y - anfang);
        if a.sichtbar().obj.is_empty() {
            ui.label("Wähle mindestens eine Ebene.");
            return Ok(Wahl::Unveraendert);
        }
        let bild = egui::vec2(ui.available_width().max(1.), hoehe.clamp(160., 1600.));
        let aktion = a.bild(ui, &g.paket.staende, bild)?;
        if let Some(hit) = aktion.treffer {
            let k = a.aufloesen(&hit, &g.paket.staende)?;
            let index = g
                .geschosse
                .get(&k.id)
                .copied()
                .ok_or("Das Ziel ist im geöffneten Stand nicht mehr enthalten.")?;
            // Für zusätzliche Hüllflächen kennt die 2D-Liste keinen Eintrag.
            // Das Leeren der Host-Auswahl darf dann den Treffer nicht löschen.
            self.bezug = None;
            self.auswahl = Some(k.id.clone());
            return Ok(Wahl::Objekt {
                token: k.id.clone(),
                ebene: index,
            });
        }
        if aktion.geklickt {
            self.auswahl = None;
            self.bezug = None;
            return Ok(Wahl::Leer);
        }
        Ok(Wahl::Unveraendert)
    }
}
