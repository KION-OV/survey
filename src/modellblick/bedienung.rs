//! Sprachwahl für die drei Modellansichten. Die Kamera, die Schnittlage,
//! die Messung und ihre Gültigkeitsprüfung liegen weiterhin in Ansicht3D.
use super::*;
use std::collections::BTreeSet;
use std::sync::{Arc, Weak};

pub(super) fn leiste(ui: &mut Ui, a: &mut Ansicht) -> Result<(), String> {
    match crate::sprache::aktiv() {
        crate::sprache::Sprache::De => {
            a.kurzleiste(ui, Sprache::De)?;
        }
        crate::sprache::Sprache::It => {
            a.kurzleiste(ui, Sprache::It)?;
        }
        crate::sprache::Sprache::En => englisch(ui, a)?,
    }
    Ok(())
}

// Die eingebundene Version 0.2.6 kennt nur De und It. Keine lokale Änderung
// am geprüften Paket und kein zweiter Kamera- oder Messzustand.
fn englisch(ui: &mut Ui, a: &mut Ansicht) -> Result<(), String> {
    let mut aus = a
        .ebenen()
        .filter(|(_, an)| !*an)
        .map(|(k, _)| k.to_owned())
        .collect::<BTreeSet<_>>();
    let n = a.ebenen().count();
    let titel = if aus.is_empty() {
        "Layers".to_owned()
    } else {
        format!("Layers · {}/{}", n - aus.len(), n)
    };
    ui.menu_button(titel, |ui| {
        if ui.button("Show all").clicked() {
            aus.clear();
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(280.)
            .show(ui, |ui| {
                for (name, _) in a.ebenen() {
                    let mut an = !aus.contains(name);
                    if ui.checkbox(&mut an, crate::sprache::t(name)).changed() {
                        if an {
                            aus.remove(name);
                        } else {
                            aus.insert(name.to_owned());
                        }
                    }
                }
            });
    });
    a.filtern(aus)?;
    let gruppe = a.viewer.gruppe.clone();
    ui.menu_button("View", |ui| {
        if ui.button(crate::sprache::t("Fit")).clicked() {
            a.viewer.einpassen();
        }
        for (titel, yaw, pitch) in [
            ("Iso", -0.68, 0.54),
            ("XY", 0., std::f32::consts::FRAC_PI_2),
            ("XZ", 0., 0.),
            ("YZ", -std::f32::consts::FRAC_PI_2, 0.),
        ] {
            if ui.button(titel).clicked() {
                a.viewer.blick.yaw = yaw;
                a.viewer.blick.pitch = pitch;
            }
        }
        if let Some(id) = gruppe.as_deref() {
            if ui.button("Fit selection").clicked() {
                a.fokus(id);
            }
            let mut glas = a.viewer.glas.as_deref() == Some(id);
            if ui.checkbox(&mut glas, "Transparent selection").changed() {
                a.viewer.glas = glas.then(|| id.to_owned());
            }
        }
        if a.viewer.glas.is_some() && ui.button("Clear transparency").clicked() {
            a.viewer.glas = None;
        }
        let mut blick = a.viewer.blick;
        let moeglich = blick.breitseite(&a.sichtbar().szene(), gruppe.as_deref());
        if ui
            .add_enabled(moeglich, egui::Button::new("Front view"))
            .on_disabled_hover_text("Select a wall or beam with a clear direction.")
            .clicked()
        {
            a.viewer.blick = blick;
            if let Some(id) = gruppe.as_deref() {
                a.fokus(id);
            } else {
                a.viewer.einpassen();
            }
        }
        if ansicht3d::gpu::config(ui.ctx()).is_some() {
            ui.checkbox(&mut a.viewer.cpu, "CPU");
        }
    });
    ui.menu_button(
        if a.viewer.schnitt.is_some() {
            "Section on"
        } else {
            "Section"
        },
        |ui| {
            if ui
                .selectable_label(a.viewer.schnitt.is_none(), "Off")
                .clicked()
            {
                a.viewer.schnitt = None;
            }
            for (i, key) in ["X", "Y", "Z"].into_iter().enumerate() {
                if ui
                    .selectable_label(a.viewer.schnitt.is_some_and(|(j, _, _)| i == j), key)
                    .clicked()
                {
                    a.viewer.schnitt = Some((i, a.sichtbar().szene().mitte[i], false));
                }
            }
            if let Some((_, h, rev)) = &mut a.viewer.schnitt {
                ui.add(egui::DragValue::new(h).speed(0.01).suffix(" m"));
                ui.checkbox(rev, "Reverse");
            }
        },
    );
    ui.toggle_value(&mut a.viewer.messen, "Measure")
        .on_hover_text(
        "Select two points. Select a third point to start a new measurement. Switch off to clear.",
    );
    if let Some([_, _, _, l]) = a.viewer.messung() {
        ui.label(format!("{l:.4} m"));
    }
    Ok(())
}

/// Für PLAN, Messlauf und Zeichnung dieselbe SURVEY-Bedienung. Die Grundlage
/// prüft jede Bildausgabe gegen Projekt, Modell, Revision und Quellprüfwert.
#[derive(Default)]
pub(crate) struct Planfenster {
    quelle: Weak<Paket>,
    ebene: Option<usize>,
    nur_geschoss: bool,
    fenster: Fenster<String>,
}
impl Planfenster {
    pub fn verwerfen(&mut self) {
        *self = Self::default();
    }
    #[cfg(test)]
    pub fn ansicht(&self) -> Option<&Ansicht> {
        self.fenster
            .bild
            .as_ref()?
            .as_ref()
            .ok()
            .map(|b| &b.ansicht)
    }
    fn aufbauen(
        &mut self,
        g: &ansicht3d::plan::Gebaeude,
        ebene: Option<usize>,
    ) -> Result<(), String> {
        if self.ebene == ebene && self.fenster.bild.is_some() {
            return Ok(());
        }
        let alt = self.fenster.bild.take().and_then(Result::ok);
        self.ebene = ebene;
        let paket = match ebene {
            None => Arc::clone(&g.paket),
            Some(ix) => Arc::new(Paket {
                schema: g.paket.schema.clone(),
                staende: g.paket.staende.clone(),
                objekte: g
                    .paket
                    .objekte
                    .iter()
                    .filter(|o| g.geschosse.get(&o.kennung.id) == Some(&ix))
                    .cloned()
                    .collect(),
            }),
        };
        if paket.objekte.is_empty() {
            return Ok(());
        }
        let mut ansicht = Ansicht::geteilt(paket, &g.paket.staende)?;
        if let Some(alt) = alt {
            ansicht.viewer.blick.yaw = alt.ansicht.viewer.blick.yaw;
            ansicht.viewer.blick.pitch = alt.ansicht.viewer.blick.pitch;
            ansicht.viewer.cpu = alt.ansicht.viewer.cpu;
            let ausgeblendet = alt
                .ansicht
                .ebenen()
                .filter(|(k, an)| !*an && ansicht.ebenen().any(|(s, _)| s == *k))
                .map(|(s, _)| s.to_owned())
                .collect();
            ansicht.filtern(ausgeblendet)?;
        }
        let ziele = ansicht
            .paket()
            .objekte
            .iter()
            .map(|o| (o.kennung.id.clone(), o.kennung.id.clone()))
            .collect();
        self.fenster.erwartet = g.paket.staende.clone();
        self.fenster.bild = Some(Ok(Bild {
            ansicht,
            ziele,
            hinweise: g.hinweise.clone(),
            markierung: None,
            wahl: None,
        }));
        Ok(())
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        daten: &ansicht3d::plan::Grundlage,
        stand: (&str, &str, &str, &str),
        ebene: usize,
        wahl: Option<&str>,
        hoehe: f32,
    ) -> Result<ansicht3d::plan::Wahl, String> {
        use ansicht3d::plan::Wahl as Ergebnis;
        let g = match daten.abgleichen(stand.0, stand.1, stand.2, stand.3) {
            Ok(g) => g,
            Err(e) => {
                self.verwerfen();
                return Err(e);
            }
        };
        let quelle = Arc::downgrade(&g.paket);
        if !self.quelle.ptr_eq(&quelle) {
            self.verwerfen();
            self.quelle = quelle;
        }
        self.aufbauen(g, self.nur_geschoss.then_some(ebene))?;
        let vorher = self.nur_geschoss;
        let nur = &mut self.nur_geschoss;
        let davor = |ui: &mut Ui| {
            ui.menu_button(
                if *nur {
                    crate::sprache::t("Aktives Geschoss")
                } else {
                    crate::sprache::t("Gesamtmodell")
                },
                |ui| {
                    for (wert, label) in
                        [(false, "Gesamtes Modell"), (true, "Nur aktives Geschoss")]
                    {
                        if ui
                            .selectable_value(nur, wert, crate::sprache::t(label))
                            .clicked()
                        {
                            ui.close_menu();
                        }
                    }
                },
            );
        };
        if self.fenster.bild.is_none() {
            ui.horizontal_wrapped(davor);
            ui.label(crate::sprache::t(
                "Dieses Geschoss enthält keine sichtbaren 3D-Objekte.",
            ));
            return Ok(Ergebnis::Unveraendert);
        }
        let ergebnis = self
            .fenster
            .anzeigen(ui, wahl.map(str::to_owned), hoehe, davor)?;
        if vorher != *nur {
            ui.ctx().request_repaint();
            return Ok(Ergebnis::Unveraendert);
        }
        match ergebnis {
            Wahl::Unveraendert => Ok(Ergebnis::Unveraendert),
            Wahl::Leer => Ok(Ergebnis::Leer),
            Wahl::Objekt(token) => {
                let ebene = *g
                    .geschosse
                    .get(&token)
                    .ok_or("Das Ziel ist im geöffneten Stand nicht mehr enthalten.")?;
                // Manche Hüllflächen haben keinen Eintrag in der 2D-Zeichnung.
                if let Some(Ok(b)) = &mut self.fenster.bild {
                    b.wahl = None;
                }
                Ok(Ergebnis::Objekt { token, ebene })
            }
        }
    }
}
