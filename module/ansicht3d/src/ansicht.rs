//! Vollständige Ansicht mit Ebenenauswahl und geprüftem fachlichem Rückweg.
//! SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Der Host prüft die Leserechte und liefert die tatsächlich geöffneten Stände.
/// Die Geometrie bleibt bis zum nächsten Modellwechsel unverändert. Eine
/// Filteränderung wechselt nur die sichtbare Geometrie.
pub struct Ansicht {
    paket: Arc<Paket>,
    modell: Modell,
    ebenen: BTreeSet<String>,
    aus: BTreeSet<String>,
    /// Bedienzustand dieser Ansicht, etwa Kamera, Schnitt und Messung.
    pub viewer: Viewer,
}
impl Ansicht {
    /// Prüft Geometrie und erwartete Stände vor dem Aufbau aller Ebenen.
    pub fn neu(paket: Paket, erwartet: &BTreeMap<String, Stand>) -> Result<Self, String> {
        Self::geteilt(Arc::new(paket), erwartet)
    }
    /// Mehrere Ansichten teilen sich dasselbe unveränderliche Geometriepaket.
    /// Filter, Auswahl, Kamera und Grafikspeicher bleiben pro Fenster getrennt.
    pub fn geteilt(paket: Arc<Paket>, erwartet: &BTreeMap<String, Stand>) -> Result<Self, String> {
        paket.abgleichen(erwartet)?;
        let aus = BTreeSet::new();
        let modell = paket.aufbauen(&aus);
        let ebenen = modell.schichten().into_iter().map(str::to_owned).collect();
        let mut viewer = Viewer::default();
        viewer.aktualisieren(&modell);
        Ok(Self {
            paket,
            modell,
            ebenen,
            aus,
            viewer,
        })
    }
    /// Unveränderte Eingabe einschließlich ausgeblendeter Ebenen.
    pub fn paket(&self) -> &Paket {
        &self.paket
    }
    /// Modell nach Ebenenfilterung, vor dem Kameraschnitt.
    pub fn sichtbar(&self) -> &Modell {
        &self.modell
    }
    /// Ebenennamen in sortierter Reihenfolge mit aktueller Sichtbarkeit.
    pub fn ebenen(&self) -> impl Iterator<Item = (&str, bool)> {
        self.ebenen
            .iter()
            .map(|k| (k.as_str(), !self.aus.contains(k)))
    }
    /// Diese Prüfung vergleicht nur den Stand. Die Strukturprüfung erfolgt
    /// bereits beim Anlegen und das Paket ist danach nicht veränderlich.
    pub fn abgleichen(&self, erwartet: &BTreeMap<String, Stand>) -> Result<(), String> {
        if self.paket.staende != *erwartet {
            return Err(
                "Der Bezug der 3D-Geometrie hat sich geändert. Modell neu aufbauen.".into(),
            );
        }
        Ok(())
    }
    /// Ersetzt die Menge ausgeblendeter Ebenen. Unbekannte Namen sind ein Fehler. Bei Änderung werden Bild und Trefferindex verworfen.
    pub fn filtern(&mut self, aus: BTreeSet<String>) -> Result<bool, String> {
        if !aus.is_subset(&self.ebenen) {
            return Err("Unbekannte Ebene im 3D-Filter.".into());
        }
        if self.aus == aus {
            return Ok(false);
        }
        self.aus = aus;
        self.modell = self.paket.aufbauen(&self.aus);
        self.viewer.aktualisieren(&self.modell);
        Ok(true)
    }
    /// Alle sichtbar dargestellten Objekte desselben Ursprungs, zum Beispiel
    /// ein Fenster, seine Messung und mehrere Varianten. Nie das erste raten.
    pub fn objekte<'a>(&'a self, bezug: &'a Bezug) -> impl Iterator<Item = &'a Kennung> {
        self.modell
            .obj
            .iter()
            .filter(move |k| k.bezuege.contains(bezug))
    }
    /// Zentriert die sichtbare Gruppe. Gibt false zurück, wenn sie fehlt.
    pub fn fokus(&mut self, gruppe: &str) -> bool {
        self.viewer.auf_gruppe(&self.modell, gruppe)
    }
    /// Spätere Aktionen müssen die aktuelle Sicht und die geöffneten Quellen
    /// berücksichtigen, auch wenn ein Objekt weiterhin gleich heißt.
    pub fn aufloesen<'a>(
        &'a self,
        t: &Treffer,
        erwartet: &BTreeMap<String, Stand>,
    ) -> Result<&'a Kennung, String> {
        self.abgleichen(erwartet)?;
        t.pruefen(&self.modell, &self.viewer)
    }
    /// Kompakte Leiste innerhalb einer waagerechten Zeile. Mit dem Host
    /// gemeinsame Auswahl, kein zweiter Kamerazustand.
    pub fn kurzleiste(&mut self, ui: &mut egui::Ui, s: Sprache) -> Result<bool, String> {
        let mut aus = self.aus.clone();
        let name = s.t("Ebenen", "Livelli");
        let titel = if aus.is_empty() {
            name.into()
        } else {
            format!(
                "{name} · {}/{}",
                self.ebenen.len() - aus.len(),
                self.ebenen.len()
            )
        };
        ui.menu_button(titel, |ui| {
            if ui.button(s.t("Alle zeigen", "Mostra tutti")).clicked() {
                aus.clear()
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(280.)
                .show(ui, |ui| {
                    for (ebene, mut an) in self.ebenen() {
                        if ui.checkbox(&mut an, ebene).changed() {
                            if an {
                                aus.remove(ebene);
                            } else {
                                aus.insert(ebene.to_owned());
                            }
                        }
                    }
                });
        });
        let wechsel = self.filtern(aus)?;
        self.viewer.bedienen(ui, &self.modell, s, true);
        Ok(wechsel)
    }
    /// Zeichnet Ebenenschalter und deutsche Werkzeugleiste. Gibt einen Filterwechsel zurück.
    pub fn werkzeuge(&mut self, ui: &mut egui::Ui) -> Result<bool, String> {
        let mut aus = self.aus.clone();
        ui.horizontal_wrapped(|ui| {
            for (name, an) in self.ebenen() {
                if ui.selectable_label(an, name).clicked() {
                    if an {
                        aus.insert(name.into());
                    } else {
                        aus.remove(name);
                    }
                }
            }
            if !aus.is_empty() && ui.small_button("Alle zeigen").clicked() {
                aus.clear();
            }
        });
        let wechsel = self.filtern(aus)?;
        self.viewer.werkzeuge(ui, &self.modell);
        Ok(wechsel)
    }
    /// Zeichnet das Modell ohne zusätzliche Werkzeugleiste.
    pub fn bild(
        &mut self,
        ui: &mut egui::Ui,
        erwartet: &BTreeMap<String, Stand>,
        groesse: egui::Vec2,
    ) -> Result<Aktion, String> {
        self.abgleichen(erwartet)?;
        Ok(self.viewer.zeigen(ui, &self.modell, groesse))
    }
    /// Prüft die Stände und zeichnet Werkzeuge sowie Bild. Die Größe in egui-Punkten gilt allein für das Bild.
    pub fn zeigen(
        &mut self,
        ui: &mut egui::Ui,
        erwartet: &BTreeMap<String, Stand>,
        groesse: egui::Vec2,
    ) -> Result<Aktion, String> {
        self.abgleichen(erwartet)?;
        let wechsel = self.werkzeuge(ui)?;
        let mut a = self.viewer.zeigen(ui, &self.modell, groesse);
        a.sicht_geaendert |= wechsel;
        Ok(a)
    }
}
