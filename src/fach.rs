//! Aufnahmesichtung und Arbeitsauftrag für Scan-to-BIM.
//! Die Erstsichtung zählt Dateitypen. Erst nach Einwilligung werden Inhalte verarbeitet.
use crate::{anzeige::*, design::*, plan::Plan};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::path::Path;
const TYPEN: [&str; 3] = ["Fotos", "Videos", "Laserscans"];
pub(crate) fn quelle(p: &Path) -> Option<usize> {
    match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "heic" | "heif" | "png" | "tif" | "tiff" | "webp" | "dng" => Some(0),
        "mp4" | "mov" | "m4v" | "mkv" | "avi" | "webm" => Some(1),
        "e57" | "las" | "laz" | "xyz" | "pts" | "ply" | "ptx" | "pcd" => Some(2),
        _ => None,
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Fach {
    #[serde(default)]
    pub(crate) pilot: crate::pilot::Pilot,
    #[serde(default)]
    pub(crate) survey: crate::spatial::Survey,
    anzahl: [usize; 3],
    pub(crate) aktiv: [bool; 3],
    pub(crate) lokal: bool,
    weitere: usize,
    kontrolle: i32,
    modell: i32,
    toleranz: i32,
    auftrag: bool,
}
impl Default for Fach {
    fn default() -> Self {
        Self {
            pilot: Default::default(),
            survey: Default::default(),
            anzahl: [126, 2, 3],
            aktiv: [true; 3],
            lokal: false,
            weitere: 0,
            kontrolle: 4200,
            modell: 4218,
            toleranz: 10,
            auftrag: false,
        }
    }
}
impl Fach {
    fn spatial(&self) -> bool {
        self.lokal && !self.survey.detail
    }
    pub fn bereit(&self) -> bool {
        if self.spatial() {
            self.survey.ready()
        } else {
            self.pilot.geometry().is_ok()
        }
    }
    pub fn gueltig(&self) -> bool {
        self.anzahl.iter().all(|n| *n <= 1000000)
            && self.weitere <= 1000000
            && (0..=100).contains(&self.toleranz)
            && ((self.lokal && self.kontrolle == 0 && self.modell == 0)
                || (1..=200000).contains(&self.kontrolle) && (1..=200000).contains(&self.modell))
            && (0..3).all(|i| !self.aktiv[i] || self.anzahl[i] > 0)
            && (!self.auftrag || !self.quellen().is_empty())
    }
    pub fn sichten<'a>(&mut self, paths: impl Iterator<Item = &'a Path>) {
        let mut n = [0; 3];
        let mut rest = 0;
        let mut files = Vec::new();
        for p in paths.take(4096) {
            if p.is_dir() {
                if let Ok(entries) = p.read_dir() {
                    files.extend(
                        entries
                            .flatten()
                            .map(|e| e.path())
                            .filter(|p| p.is_file() && quelle(p).is_some())
                            .take(4096),
                    );
                }
            } else {
                files.push(p.to_owned())
            }
        }
        files.sort();
        files.dedup();
        self.survey.reset_selection();
        self.pilot = crate::pilot::Pilot {
            paths: files,
            ..Default::default()
        };
        for p in &self.pilot.paths {
            if let Some(i) = quelle(p) {
                n[i] += 1;
            } else {
                rest += 1;
            }
        }
        self.anzahl = n;
        self.weitere = rest;
        self.aktiv = n.map(|n| n > 0);
        self.lokal = true;
        self.kontrolle = 0;
        self.modell = 0;
        self.toleranz = 0;
        self.auftrag = false;
    }
    fn quellen(&self) -> String {
        (0..3)
            .filter(|i| self.aktiv[*i] && self.anzahl[*i] > 0)
            .map(|i| TYPEN[i])
            .collect::<Vec<_>>()
            .join(", ")
    }
    fn differenz(&self) -> i32 {
        (self.kontrolle - self.modell).abs()
    }
    pub fn vorschlag(&self) -> Self {
        if self.spatial() && self.survey.ready() {
            let mut next = self.clone();
            next.survey.apply();
            return next;
        }
        let mut pilot = self.pilot.clone();
        pilot.accepted = pilot.geometry().is_ok();
        Self {
            pilot,
            auftrag: !self.quellen().is_empty(),
            ..self.clone()
        }
    }
    fn schritte(&self) -> Vec<&'static str> {
        let mut s = vec![];
        if self.aktiv[1] {
            s.push("Scharfe Einzelbilder aus dem Rundgang auswählen.")
        }
        if self.aktiv[0] || self.aktiv[1] {
            s.push("Kamerapositionen bestimmen und Bildverband aufbauen.")
        }
        if self.aktiv[2] {
            s.push("Scanpositionen registrieren und Überlappungen prüfen.")
        }
        if !s.is_empty() {
            s.push("Quellen an Kontrollpunkten in den PLAN-Bezug bringen.");
            s.push("Wandflächen und Öffnungen als bearbeitbare Bauteile vorschlagen.");
            s.push("Unabhängige Kontrollmaße prüfen. Nur bestätigte Bauteile übergeben.");
        }
        s
    }
    pub fn empfehlung(&self) -> String {
        if self.spatial() && self.survey.counts() != (0, 0) {
            return self.survey.advice();
        }
        if self.pilot.report.is_some() {
            return self.pilot.advice();
        }
        let q = self.quellen();
        if q.is_empty() {
            return "Bitte mindestens eine Aufnahmeart auswählen. Bis dahin bleibt der Prüfplan leer.".into();
        }
        if self.lokal {
            return crate::sprache::satz!("Erkannt über Dateiendungen · {q}. Ich plane die Verarbeitung. Maßstab, Registrierung und Qualität sind vor der Bauteilbildung zu prüfen.");
        }
        let text = if self.differenz() > self.toleranz {
            "Die Abweichung ist größer als die Vorgabe. W-07 bleibt zur Nachmessung offen."
        } else {
            "Das Kontrollmaß liegt im gewählten Bereich. Anschlüsse trotzdem vor Ort abgleichen."
        };
        let text = crate::sprache::t(text);
        crate::sprache::satz!("{q} in den Prüfplan aufnehmen. {text}")
    }
    pub fn fakten(&self) -> Vec<(&'static str, String)> {
        if self.spatial() {
            let (groups, items) = self.survey.counts();
            return vec![
                ("Verbände und Stationen", groups.to_string()),
                ("Bauteile", items.to_string()),
            ];
        }
        if self.pilot.report.is_some() {
            return vec![
                ("Bezug", "Wandebene · lokal".into()),
                (
                    "Breite",
                    if self.pilot.width > 0. {
                        format!("{:.3} m", self.pilot.width)
                    } else {
                        "Relativ".into()
                    },
                ),
                (
                    "Dicke",
                    if self.pilot.depth > 0. {
                        format!("{:.3} m", self.pilot.depth)
                    } else {
                        "Offen".into()
                    },
                ),
            ];
        }
        if self.lokal {
            vec![
                ("Zuordnung", "Dateiendungen".into()),
                ("Unbekannt", self.weitere.to_string()),
                ("Messung", "Offen".into()),
                (
                    "Prüfplan",
                    if self.auftrag {
                        "Entwurf".into()
                    } else {
                        "Offen".into()
                    },
                ),
            ]
        } else {
            vec![
                ("Kontrollmaß", format!("{} mm", self.kontrolle)),
                ("Kandidat", format!("{} mm", self.modell)),
                ("Abweichung", format!("{} mm", self.differenz())),
                ("Toleranz", format!("{} mm", self.toleranz)),
            ]
        }
    }
    pub fn ergaenzen(&mut self, paths: &[std::path::PathBuf]) {
        let mut pilot = self.pilot.clone();
        pilot.invalidate();
        pilot.consent = false;
        self.sichten(pilot.paths.iter().chain(paths.iter()).map(|p| p.as_path()));
        pilot.paths = std::mem::take(&mut self.pilot.paths);
        self.pilot = pilot;
    }
    pub fn hat_quellen(&self) -> bool {
        !self.pilot.paths.is_empty() || self.survey.counts() != (0, 0)
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        plan: &Plan,
        bilder: &mut crate::spatial::Messbilder,
        mobil: &mut crate::spatial::Aufnahme,
    ) {
        let alt = self.clone();
        let hat_quellen = self.hat_quellen();
        ui.horizontal_wrapped(|ui|{
            let dateien=if hat_quellen{"Dateien neu wählen …"}else{"Dateien auswählen …"};
            if ui.add(Button::new(bold(dateien,13.).color(WHITE)).fill(INK).min_size(vec2(0.,32.))).on_hover_text(crate::sprache::t("Fotos, Videos oder Laserscans auswählen. Ersetzt die Quellenliste und offene Passpunkte.")).clicked(){
                if let Some(paths)=rfd::FileDialog::new().set_title(crate::sprache::t("Aufnahmen für Scan-to-BIM")).add_filter(crate::sprache::t("Fotos, Videos und Laserscans"),&["jpg","jpeg","heic","heif","png","tif","tiff","webp","dng","mp4","mov","m4v","mkv","avi","webm","e57","las","laz","xyz","pts","ply","ptx","pcd"]).pick_files(){
                    self.sichten(paths.iter().map(|p|p.as_path()));
                }
            }
            if ui.selectable_label(mobil.offen,if mobil.datei_gewaehlt(){crate::sprache::t("Mobiles Aufmaß •")}else{crate::sprache::t("Mobiles Aufmaß")}).on_hover_text(crate::sprache::t("Geschützte .kaufnahme lokal prüfen und Räume zuordnen")).clicked(){
                mobil.offen=!mobil.offen||mobil.beschaeftigt();
            }
            if self.lokal&&hat_quellen&&ui.button(crate::sprache::t("Nachaufnahme ergänzen …")).on_hover_text(crate::sprache::t("Neue Quellen ergänzen und die Einpassung erneut prüfen")).clicked(){
                if let Some(paths)=rfd::FileDialog::new().pick_files(){self.ergaenzen(&paths);}
            }
            if !self.lokal&&ui.button(crate::sprache::t("Feldaufmaß eingeben")).clicked(){self.sichten(std::iter::empty());}
            if self.lokal&&plan.bezug.beispiel&&ui.button(crate::sprache::t("Beispieldaten verwenden")).clicked(){*self=Self::default();}
        });
        if !hat_quellen && self.lokal {
            ui.label(txt("Fotos, Videos, Laserscans oder einen Ordner hier ablegen. Ein mobiles Raumprojekt öffnest du mit „Mobiles Aufmaß“."));
        } else if self.lokal {
            ui.label(txt("Eine neue Auswahl ersetzt Quellen und offene Passpunkte. Übernommene Bauteile bleiben erhalten."));
        }
        crate::spatial::Survey::mobile(ui, plan, self, mobil);
        if !self.lokal || self.anzahl.iter().any(|&v| v > 0) || self.weitere > 0 {
            ui.horizontal_wrapped(|ui| {
                for (i, t) in TYPEN.iter().enumerate() {
                    ui.add_enabled(
                        self.anzahl[i] > 0,
                        Checkbox::new(
                            &mut self.aktiv[i],
                            format!("{} · {}", crate::sprache::t(t), self.anzahl[i]),
                        ),
                    );
                }
                if self.weitere > 0 {
                    ui.label(txt(crate::sprache::satz!(
                        "{} weitere Dateien",
                        self.weitere
                    )));
                }
                if self.lokal {
                    ui.label(txt("Nach Dateiendung · Inhalt noch separat prüfen"));
                }
            });
        }
        if !self.lokal {
            let _ = motiv(
                ui,
                include_bytes!("../assets/survey.png"),
                "survey",
                (flaechenhoehe(ui) - 42.).max(216.),
            );
            ui.label(txt(
                "Beispielvisualisierung · Die Maße unten sind eine separate Testreihe für W-07.",
            ));
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::sprache::t("Kontrolle"));
                ui.add(
                    DragValue::new(&mut self.kontrolle)
                        .range(1..=200000)
                        .suffix(" mm"),
                );
                ui.label(crate::sprache::t("Kandidat"));
                ui.add(
                    DragValue::new(&mut self.modell)
                        .range(1..=200000)
                        .suffix(" mm"),
                );
                ui.label("±");
                ui.add(
                    DragValue::new(&mut self.toleranz)
                        .range(0..=100)
                        .suffix(" mm"),
                );
            });
            if self.differenz() > self.toleranz {
                ui.colored_label(
                    WARNUNG,
                    crate::sprache::t("W-07 vor einer Übernahme nachmessen."),
                );
            }
        } else {
            if self.aktiv != alt.aktiv {
                self.pilot.invalidate();
            }
        }
        if self.lokal {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(
                    &mut self.survey.detail,
                    false,
                    crate::sprache::t("Räumliches Aufmaß"),
                );
                ui.selectable_value(
                    &mut self.survey.detail,
                    true,
                    crate::sprache::t("Einzelne Wandansicht"),
                );
            });
            if self.survey.detail {
                if !plan.bezug.beispiel && plan.path.is_some() {
                    self.survey.plan_verlauf(ui, plan);
                }
                self.pilot.show(ui, plan, self.aktiv);
            } else {
                self.survey.show(ui, plan, &self.pilot, self.aktiv, bilder);
            }
        }
        if *self != alt {
            self.auftrag = false;
        }
        if self.auftrag {
            band(ui, "Prüfplan für Scan-to-BIM");
            for (i, t) in self.schritte().iter().enumerate() {
                ui.label(format!("{}    {t}", i + 1));
            }
        }
    }
}
pub fn pruefe(p: &Plan) -> String {
    crate::sprache::satz!("PLAN liefert {} Geschosse und {} Wandreferenzen. Für die Registrierung den Ursprung, die Einheiten und unabhängige Kontrollpunkte festlegen.",p.ebenen.len(),p.anzahl("Wand"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn einzelquellen_und_kombination() {
        let mut f = Fach::default();
        assert_eq!(f.differenz(), 18);
        for (i, name) in ["Foto.JPG", "Film.mov", "scan.e57"].iter().enumerate() {
            f.sichten(std::iter::once(Path::new(name)));
            assert_eq!(f.anzahl[i], 1);
            assert!(!f.schritte().is_empty());
            assert!(f.vorschlag().gueltig());
        }
        f.sichten(["a.heic", "b.mp4", "c.laz", "x.xml"].iter().map(Path::new));
        assert_eq!(f.anzahl, [1, 1, 1]);
        assert_eq!(f.weitere, 1);
        assert_eq!(f.schritte().len(), 6);
        f.aktiv = [false; 3];
        assert!(!f.vorschlag().auftrag);
        assert!(f.schritte().is_empty());
    }
}
