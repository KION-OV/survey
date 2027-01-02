//! Leere Eingabefelder bleiben leer. Auch die Kote 0 muss ausdrücklich
//! eingetragen oder an einem vorhandenen Modellpunkt gewählt werden.
use super::*;
use crate::atelier::abgleich::{Eingabe, Marke, Messstrecke};

#[derive(Default, Clone, Debug, PartialEq)]
struct Zeile {
    kontrolle: bool,
    kennung: String,
    beleg: String,
    xyz: [[String; 3]; 2],
}

#[derive(Default, Clone, Debug, PartialEq)]
pub(crate) struct Formular {
    geschosse: [String; 2],
    punkte: Vec<Zeile>,
    hoehen: [String; 2],
    hoehenbeleg: String,
    grenze_mm: String,
    radius_m: f64,
    von: String,
    bis: String,
    laenge_m: String,
    streckenbeleg: String,
}

fn zahl(s: &str, name: &str) -> Result<f64, String> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("{name} · Bitte eine Zahl eintragen."))
}

fn eingabe(ui: &mut Ui, wert: &mut String, titel: &str, breite: f32) {
    ui.add(
        TextEdit::singleline(wert)
            .hint_text(titel)
            .desired_width(breite)
            .char_limit(1024),
    )
    .on_hover_text(titel);
}

fn bezeichnung(i: usize) -> &'static str {
    if i == 0 {
        "Links"
    } else {
        "Rechts"
    }
}

fn auswahl(ui: &mut Ui, m: &Modell, geschoss: &str, xyz: &mut [String; 3]) {
    ui.menu_button(crate::sprache::t("Ecke …"), |ui| {
        ui.set_width(265.);
        let Some(k) = m.ebenen.iter().position(|e| e.name == geschoss) else {
            ui.label(crate::sprache::t("Erst ein Geschoss wählen."));
            return;
        };
        ui.label(txt(
            "Modellkoordinaten einsetzen. Den Punkt vor Ort gesondert belegen.",
        ));
        let mut einsetzen = |ui: &mut Ui, p: Punkt, z: Option<f64>| {
            *xyz = [
                p[0].to_string(),
                p[1].to_string(),
                z.map(|x| x.to_string()).unwrap_or_default(),
            ];
            ui.close_menu();
        };
        ScrollArea::vertical().max_height(240.).show(ui, |ui| {
            let e = &m.ebenen[k];
            if !e.kontur.is_empty() {
                ui.label(bold("Geschosskontur", 13.));
                ui.horizontal_wrapped(|ui| {
                    for (n, &p) in e.kontur.iter().enumerate() {
                        if ui
                            .small_button((n + 1).to_string())
                            .on_hover_text(format!("X {:.4} · Y {:.4}", p[0], p[1]))
                            .clicked()
                        {
                            einsetzen(ui, p, e.z);
                        }
                    }
                });
            }
            ui.label(bold("Wandachsen am Fuß", 13.));
            for w in m.waende.iter().filter(|w| w.ebene == k) {
                ui.horizontal_wrapped(|ui| {
                    for (name, p) in [("A", w.a), ("B", w.b)] {
                        if ui
                            .small_button(name)
                            .on_hover_text(format!("X {:.4} · Y {:.4}", p[0], p[1]))
                            .clicked()
                        {
                            einsetzen(ui, p, m.wandfuss(w));
                        }
                    }
                    ui.label(txt(&w.id));
                });
            }
        });
    });
}

impl Formular {
    pub fn neu(a: &Modell, b: &Modell, ebenen: [usize; 2]) -> Self {
        Self {
            geschosse: [0, 1].map(|i| {
                [a, b][i]
                    .ebenen
                    .get(ebenen[i])
                    .map_or_else(String::new, |e| e.name.clone())
            }),
            punkte: (0..4)
                .map(|i| Zeile {
                    kontrolle: i == 3,
                    ..Default::default()
                })
                .collect(),
            radius_m: 1.,
            ..Default::default()
        }
    }

    pub fn laden(e: &Eingabe) -> Self {
        let mut f = Self {
            geschosse: e.geschosse.clone(),
            punkte: e
                .punkte
                .iter()
                .map(|p| Zeile {
                    kontrolle: p.kontrolle,
                    kennung: p.kennung.clone(),
                    beleg: p.beleg.clone(),
                    xyz: [p.links, p.rechts].map(|v| v.map(|x| x.to_string())),
                })
                .collect(),
            hoehen: e.hoehen.map(|x| x.to_string()),
            hoehenbeleg: e.hoehenbeleg.clone(),
            grenze_mm: (e.grenze_m * 1000.).to_string(),
            radius_m: e.radius_m,
            ..Default::default()
        };
        if let Some(s) = &e.strecke {
            f.von = s.von.clone();
            f.bis = s.bis.clone();
            f.laenge_m = s.laenge_m.to_string();
            f.streckenbeleg = s.beleg.clone();
        }
        f
    }

    pub fn lesen(&self, relativ: bool) -> Result<Eingabe, String> {
        let mut punkte = Vec::new();
        for (i, p) in self.punkte.iter().enumerate() {
            if p.kennung.trim().is_empty() || p.beleg.trim().is_empty() {
                return Err(format!(
                    "Paar {} · Punktkennung und Beleg fehlen oder sind unvollständig.",
                    i + 1
                ));
            }
            let ort = |k: usize| {
                let v = |c: usize| {
                    zahl(
                        &p.xyz[k][c],
                        &format!(
                            "{} · {} · {}",
                            p.kennung,
                            bezeichnung(k),
                            ["X", "Y", "Z"][c]
                        ),
                    )
                };
                Ok::<_, String>([v(0)?, v(1)?, v(2)?])
            };
            punkte.push(Marke {
                kontrolle: p.kontrolle,
                kennung: p.kennung.trim().into(),
                beleg: p.beleg.trim().into(),
                links: ort(0)?,
                rechts: ort(1)?,
            });
        }
        Ok(Eingabe {
            geschosse: self.geschosse.clone(),
            punkte,
            hoehen: [
                zahl(&self.hoehen[0], "Kote links")?,
                zahl(&self.hoehen[1], "Kote rechts")?,
            ],
            hoehenbeleg: self.hoehenbeleg.trim().into(),
            strecke: if relativ {
                Some(Messstrecke {
                    von: self.von.trim().into(),
                    bis: self.bis.trim().into(),
                    laenge_m: zahl(&self.laenge_m, "Länge der Referenzstrecke")?,
                    beleg: self.streckenbeleg.trim().into(),
                })
            } else {
                None
            },
            grenze_m: zahl(&self.grenze_mm, "Prüfgrenze")? / 1000.,
            radius_m: self.radius_m,
        })
    }

    pub fn zeigen(&mut self, ui: &mut Ui, a: &Modell, b: &Modell) {
        ui.label(bold("Geschosse und Höhenbezug", 15.));
        ui.label(txt("Wähle die zu vergleichenden Geschosse. Trage die lokale Z-Kote derselben belegten Höhenmarke in beiden Modellen ein."));
        ui.columns(2, |cols| {
            for (i,m) in [a,b].into_iter().enumerate() {
                let ui = &mut cols[i];
                let geschoss = &mut self.geschosse[i];
                ui.label(txt(format!("{} · {} · {}",bezeichnung(i),m.name,m.einheit)));
                ComboBox::from_id_salt(("abgleich_ebene",i))
                    .width((ui.available_width()-12.).max(60.))
                    .selected_text(geschoss.as_str()).show_ui(ui, |ui| {
                        for e in &m.ebenen {
                            ui.selectable_value(geschoss,e.name.clone(),&e.name);
                        }
                    });
                let z = m.ebenen.iter().find(|e| e.name == *geschoss).and_then(|e| e.z);
                ui.horizontal_wrapped(|ui| {
                    eingabe(ui,&mut self.hoehen[i],"Kote Z",90.);
                    if let Some(v) = z {
                        if ui.small_button(crate::sprache::satz!("Etage {v:+.3}")).on_hover_text(crate::sprache::t("Geschosskote als Zahlenwert einsetzen. Gemeinsame Höhe separat belegen.")).clicked() {
                            self.hoehen[i] = v.to_string();
                        }
                    }
                });
            }
        });
        eingabe(
            ui,
            &mut self.hoehenbeleg,
            "Beleg der Höhenmarke und Bezug der Koten",
            f32::INFINITY,
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(txt("Prüfgrenze"));
            eingabe(ui, &mut self.grenze_mm, "mm", 72.);
            ui.label(txt("mm · Suchradius"));
            ui.add(
                DragValue::new(&mut self.radius_m)
                    .speed(0.01)
                    .range(0.02..=5.)
                    .suffix(" m"),
            );
        });
        ui.separator();
        ui.label(bold("Punktpaare in Modellkoordinaten", 15.));
        ui.label(txt("Drei oder mehr im Grundriss verteilte Passpunkte und mindestens eine getrennte Kontrolle. Z zeigt nach oben. Jede Zeile benennt denselben Ort links und rechts."));
        let mut entfernen = None;
        for (i, p) in self.punkte.iter_mut().enumerate() {
            ui.push_id(("passpaar", i), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold((i + 1).to_string(), 13.));
                    eingabe(ui, &mut p.kennung, "Kennung", 90.);
                    ui.checkbox(&mut p.kontrolle, crate::sprache::t("Kontrolle"));
                    if ui.small_button(crate::sprache::t("Entfernen")).clicked() {
                        entfernen = Some(i);
                    }
                });
                ui.columns(2, |cols| {
                    for (k, m) in [a, b].into_iter().enumerate() {
                        let ui = &mut cols[k];
                        ui.push_id(k, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(txt(format!("{} · {}", bezeichnung(k), m.einheit)));
                                auswahl(ui, m, &self.geschosse[k], &mut p.xyz[k]);
                            });
                            let w = ((ui.available_width() - 42.) / 3.).clamp(48., 156.);
                            ui.horizontal_wrapped(|ui| {
                                for (wert, achse) in p.xyz[k].iter_mut().zip(["X", "Y", "Z"]) {
                                    ui.vertical(|ui| {
                                        ui.set_max_width(w + 8.);
                                        ui.label(txt(achse));
                                        eingabe(ui, wert, achse, w);
                                    });
                                }
                            });
                        });
                    }
                });
                eingabe(
                    ui,
                    &mut p.beleg,
                    if p.kontrolle {
                        "Eigener Kontrollbeleg"
                    } else {
                        "Nachweis des Punkts in beiden Aufmaßen"
                    },
                    f32::INFINITY,
                );
                ui.separator();
            });
        }
        if let Some(i) = entfernen {
            self.punkte.remove(i);
        }
        ui.horizontal_wrapped(|ui| {
            for (kontrolle, label) in [(false, "Passpunkt ergänzen"), (true, "Kontrolle ergänzen")]
            {
                if ui
                    .add_enabled(self.punkte.len() < 128, Button::new(label))
                    .clicked()
                {
                    self.punkte.push(Zeile {
                        kontrolle,
                        ..Default::default()
                    });
                }
            }
        });
        if a.einheit == "relativ" || b.einheit == "relativ" {
            ui.separator();
            ui.label(bold("Maßstab aus gemessener Strecke", 15.));
            ui.label(txt("Zwei Passpunkte und ihre räumliche Entfernung in Metern wählen. Die Skalierung gilt nur für die relative Seite im Vergleich."));
            ui.horizontal_wrapped(|ui| {
                for (id, s) in [("Von", &mut self.von), ("Bis", &mut self.bis)] {
                    ui.label(txt(id));
                    ComboBox::from_id_salt(("strecke", id))
                        .width(95.)
                        .selected_text(s.as_str())
                        .show_ui(ui, |ui| {
                            for p in self
                                .punkte
                                .iter()
                                .filter(|p| !p.kontrolle && !p.kennung.trim().is_empty())
                            {
                                ui.selectable_value(s, p.kennung.clone(), &p.kennung);
                            }
                        });
                }
                eingabe(ui, &mut self.laenge_m, "Länge in m", 100.);
            });
            eingabe(
                ui,
                &mut self.streckenbeleg,
                "Beleg der gemessenen Strecke",
                f32::INFINITY,
            );
        } else {
            ui.label(txt("Beide Modelle sind metrisch. Der Maßstab bleibt 1."));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formular_unterscheidet_null_leer_und_dezimalkomma() {
        let m = Modell::neu();
        let mut f = Formular::neu(&m, &m, [0, 0]);
        assert!(f.lesen(false).is_err());
        f.hoehen = ["0".into(), "-2,75".into()];
        f.hoehenbeleg = "Höhenmarke".into();
        f.grenze_mm = "12,5".into();
        for (i, p) in f.punkte.iter_mut().enumerate() {
            p.kennung = format!("P{i}");
            p.beleg = format!("Blatt {i}");
            let x = (i % 2).to_string();
            let y = (i / 2).to_string();
            p.xyz = [[x.clone(), y.clone(), "0".into()], [x, y, "-2,75".into()]];
        }
        let e = f.lesen(false).unwrap();
        assert_eq!(e.grenze_m, 0.0125);
        assert_eq!(e.rechnen(["m", "m"]).unwrap().versatz, [0., 0., 2.75]);
        assert_eq!(Formular::laden(&e).lesen(false).unwrap(), e);
        f.punkte[3].xyz[0][2].clear();
        assert!(f.lesen(false).is_err());
    }
}
