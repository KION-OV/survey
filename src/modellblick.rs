//! Gemeinsamer Fensterzustand für Aufmaß und registrierte Messflächen.
//! Nur das Fachmodell wird gespeichert. Ein Treffer gilt genau für das Bild,
//! die sichtbaren Ebenen und den geprüften Eingabestand, aus dem er entstand.
mod bedienung;
use ansicht3d::{Ansicht, Bezug, Kennung, Objekt, Paket, Quelle, Sprache, Stand};
pub(crate) use bedienung::Planfenster;
use eframe::egui::{self, Ui};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const QUELLE: &str = "survey";
type Staende = BTreeMap<String, Stand>;

pub(crate) fn stand(
    projekt: &str,
    modell: &str,
    revision: &str,
    inhalt: &impl Serialize,
) -> Result<Stand, String> {
    let mut sha = Sha256::new();
    serde_json::to_writer(&mut sha, inhalt).map_err(|e| e.to_string())?;
    Ok(Stand {
        projekt: projekt.into(),
        modell: modell.into(),
        revision: revision.into(),
        pruefwert: format!("sha256:{:x}", sha.finalize()),
    })
}

pub(crate) fn objekt(id: String, layer: &str, titel: String) -> Objekt {
    Objekt::neu(Kennung {
        gruppe: id.clone(),
        layer: layer.to_owned(),
        titel,
        bezuege: vec![Bezug {
            stand: QUELLE.into(),
            quelle: Quelle::Fach {
                modul: QUELLE.into(),
                objekt: id.clone(),
            },
        }],
        id,
    })
}

pub(crate) struct Inhalt<T> {
    pub teile: Vec<(Objekt, Option<T>)>,
    pub hinweise: Vec<String>,
    pub winkel: Option<[f32; 2]>,
}

impl<T> Default for Inhalt<T> {
    fn default() -> Self {
        Self {
            teile: vec![],
            hinweise: vec![],
            winkel: None,
        }
    }
}

struct Bild<T> {
    ansicht: Ansicht,
    ziele: BTreeMap<String, T>,
    hinweise: Vec<String>,
    markierung: Option<String>,
    wahl: Option<T>,
}

impl<T> Inhalt<T> {
    pub fn pruefen(self, stand: Stand) -> Result<serde_json::Value, String> {
        let bild = self.bauen(&BTreeMap::from([(QUELLE.into(), stand)]))?;
        let m = bild.ansicht.sichtbar();
        Ok(serde_json::json!({
            "schema":ansicht3d::FORMAT,
            "objects":m.kennungen().len(),
            "triangles":m.szene().flaechen.len(),
            "lines":m.szene().linien.len(),
            "points":m.szene().marken.len(),
            "sources":bild.ansicht.paket().staende,
            "notes":bild.hinweise,
        }))
    }
    fn bauen(self, erwartet: &Staende) -> Result<Bild<T>, String> {
        let mut paket = Paket {
            staende: erwartet.clone(),
            ..Default::default()
        };
        let mut ziele = BTreeMap::new();
        let mut ids = std::collections::BTreeSet::new();
        for (teil, ziel) in self.teile {
            if !ids.insert(teil.kennung.id.clone()) {
                return Err("Mehrdeutige Objektkennung im Aufmaß. Zuordnung prüfen.".into());
            }
            if let Some(z) = ziel {
                ziele.insert(teil.kennung.id.clone(), z);
            }
            paket.objekte.push(teil);
        }
        let mut ansicht = Ansicht::neu(paket, erwartet)?;
        if let Some([a, e]) = self.winkel {
            ansicht.viewer.blick.yaw = a;
            ansicht.viewer.blick.pitch = e;
        }
        Ok(Bild {
            ansicht,
            ziele,
            hinweise: self.hinweise,
            markierung: None,
            wahl: None,
        })
    }
}

/// Eigenschaften, Zoom und Schnitte gehören zum Fenster. Sie werden weder
/// als Messbeleg noch als Freigabe in den Entwurf geschrieben.
pub(crate) struct Fenster<T> {
    erwartet: Staende,
    bild: Option<Result<Bild<T>, String>>,
}
impl<T> Default for Fenster<T> {
    fn default() -> Self {
        Self {
            erwartet: Staende::new(),
            bild: None,
        }
    }
}

pub(crate) enum Wahl<T> {
    Unveraendert,
    Leer,
    Objekt(T),
}

impl<T: Clone + PartialEq> Fenster<T> {
    #[cfg(test)]
    pub fn ansicht_test(&self) -> &Ansicht {
        &self.bild.as_ref().unwrap().as_ref().unwrap().ansicht
    }
    pub fn abbrechen(&mut self) -> bool {
        let Some(a) = self.ansicht() else {
            return false;
        };
        if a.viewer.messen {
            a.viewer.messen = false;
        } else if a.viewer.schnitt.take().is_none() {
            return false;
        }
        true
    }
    fn ansicht(&mut self) -> Option<&mut Ansicht> {
        self.bild.as_mut()?.as_mut().ok().map(|b| &mut b.ansicht)
    }
    pub fn einpassen(&mut self) {
        if let Some(a) = self.ansicht() {
            a.viewer.einpassen();
        }
    }
    pub fn zoom(&mut self, faktor: f32) {
        if let Some(a) = self.ansicht() {
            let b = &mut a.viewer.blick;
            b.zoom = (b.zoom * faktor).clamp(0.1, 120.);
        }
    }

    fn aufbauen(&mut self, stand: Stand, erzeugen: impl FnOnce() -> Result<Inhalt<T>, String>) {
        if self.erwartet.get(QUELLE) == Some(&stand) && self.bild.is_some() {
            return;
        }
        let gleich = self
            .erwartet
            .get(QUELLE)
            .is_some_and(|s| s.projekt == stand.projekt && s.modell == stand.modell);
        let alt = self.bild.take().and_then(Result::ok).filter(|_| gleich);
        self.erwartet = BTreeMap::from([(QUELLE.into(), stand)]);
        self.bild = Some(erzeugen().and_then(|inhalt| {
            let mut bild = inhalt.bauen(&self.erwartet)?;
            if let Some(a) = alt {
                // Keine alte Messstrecke oder Treffer bei einem neuen Datenstand.
                let neu = &mut bild.ansicht;
                neu.viewer.blick = a.ansicht.viewer.blick;
                neu.viewer.cpu = a.ansicht.viewer.cpu;
                let aus = a
                    .ansicht
                    .ebenen()
                    .filter(|(k, an)| !*an && neu.ebenen().any(|(s, _)| s == *k))
                    .map(|(k, _)| k.to_owned())
                    .collect();
                neu.filtern(aus)?;
            }
            Ok(bild)
        }));
    }

    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        stand: Stand,
        erzeugen: impl FnOnce() -> Result<Inhalt<T>, String>,
        wahl: Option<T>,
        hoehe: f32,
        davor: impl FnOnce(&mut Ui),
    ) -> Result<Wahl<T>, String> {
        self.aufbauen(stand, erzeugen);
        self.anzeigen(ui, wahl, hoehe, davor)
    }
    fn anzeigen(
        &mut self,
        ui: &mut Ui,
        wahl: Option<T>,
        hoehe: f32,
        davor: impl FnOnce(&mut Ui),
    ) -> Result<Wahl<T>, String> {
        let beginn = ui.cursor().min.y;
        let bild = self.bild.as_mut().ok_or("Kein Bildstand.")?;
        ui.horizontal_wrapped(|ui| -> Result<(), String> {
            davor(ui);
            let Ok(b) = bild else { return Ok(()) };
            let a = &mut b.ansicht;
            a.abgleichen(&self.erwartet)?;
            if wahl != b.wahl {
                b.markierung = wahl.as_ref().and_then(|z| {
                    b.ziele
                        .iter()
                        .find(|(_, ziel)| *ziel == z)
                        .map(|(id, _)| id.clone())
                });
                b.wahl = wahl;
            }
            a.viewer.gruppe = b.markierung.clone();
            bedienung::leiste(ui, a)?;
            if !b.hinweise.is_empty() {
                ui.menu_button(crate::sprache::t("Hinweise"), |ui| {
                    ui.set_max_width(315.);
                    egui::ScrollArea::vertical()
                        .max_height(240.)
                        .show(ui, |ui| {
                            for h in &b.hinweise {
                                ui.label(h);
                            }
                        });
                });
            }
            if let Some(id) = &b.markierung {
                if let Some(k) = a.sichtbar().kennungen().iter().find(|k| &k.id == id) {
                    if ui.available_width() > 110. {
                        let titel = if let Some((art, id)) = k.titel.split_once(" · ") {
                            format!("{} · {id}", crate::sprache::t(art))
                        } else {
                            k.titel.clone()
                        };
                        ui.add(egui::Label::new(egui::RichText::new(&titel).strong()).truncate())
                            .on_hover_text(titel);
                    }
                } else {
                    ui.small(crate::sprache::t("Auswahl ausgeblendet"));
                }
            }
            Ok(())
        })
        .inner?;
        let b = bild.as_mut().map_err(|e| e.clone())?;
        let a = &mut b.ansicht;
        if a.sichtbar().kennungen().is_empty() {
            ui.label(crate::sprache::t(
                "Unter „Ebenen“ mindestens eine Gruppe einblenden.",
            ));
            return Ok(Wahl::Unveraendert);
        }
        let h = (hoehe - (ui.cursor().min.y - beginn)).clamp(80., 3200.);
        let aktion = a.bild(
            ui,
            &self.erwartet,
            egui::vec2(ui.available_width().max(1.), h),
        )?;
        if a.viewer.messen {
            a.viewer.gruppe = b.markierung.clone();
            return Ok(Wahl::Unveraendert);
        }
        if let Some(hit) = aktion.treffer {
            let k = a.aufloesen(&hit, &self.erwartet)?;
            b.markierung = Some(k.id.clone());
            b.wahl = b.ziele.get(&k.id).cloned();
            return Ok(b.wahl.clone().map_or(Wahl::Leer, Wahl::Objekt));
        }
        if aktion.geklickt {
            b.wahl = None;
            b.markierung = None;
            return Ok(Wahl::Leer);
        }
        Ok(Wahl::Unveraendert)
    }
}
