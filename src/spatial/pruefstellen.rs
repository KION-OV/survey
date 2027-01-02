//! Dieselben Abweichungen für die Ortsliste, den Messlauf und den Agenten.
//! Eine auffällige Beobachtung bleibt in der Rechnung, bis die Person sie überprüft.
use super::*;
use crate::{
    design::WARNUNG,
    sprache::{satz, t},
};

pub(super) struct Hinweis<'a> {
    gruppe: usize,
    nummer: usize,
    wert: &'a Value,
    pub(super) strecke: bool,
    grenze: f64,
    meter: Option<f64>,
    pixel: Option<f64>,
}

pub(super) fn liste(fit: &Fit, grenze: f64) -> Vec<Hinweis<'_>> {
    let mut list = Vec::new();
    if !grenze.is_finite() || grenze <= 0. {
        return list;
    }
    for (gruppe, g) in fit.registration.iter().enumerate() {
        for (strecke, feld) in [(false, "errors"), (true, "distances")] {
            for (nummer, wert) in g[feld].as_array().into_iter().flatten().enumerate() {
                let meter = wert[if strecke { "deltaM" } else { "residual" }].as_f64();
                let pixel = wert["triangulation"]["maxPx"].as_f64();
                if meter.is_some_and(|x| x.abs() > grenze) || pixel.is_some_and(|x| x > 3.) {
                    list.push(Hinweis {
                        gruppe,
                        nummer,
                        wert,
                        strecke,
                        grenze,
                        meter,
                        pixel,
                    });
                }
            }
        }
    }
    list.sort_by(|a, b| b.anteil().total_cmp(&a.anteil()));
    list
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Zeile {
    Punkt(usize),
    Strecke(usize),
}

impl Hinweis<'_> {
    fn anteil(&self) -> f64 {
        (self.meter.unwrap_or(0.).abs() / self.grenze).max(self.pixel.unwrap_or(0.) / 3.)
    }
    pub(super) fn ziel(&self) -> String {
        let prefix = format!("G{} · ", self.gruppe + 1);
        let id = self.wert["label"].as_str().map(str::trim).unwrap_or("");
        let text = format!("{prefix}{id}");
        if !id.is_empty() && auftrag::kennung(&text) {
            let mobile = &self.wert["mobile"];
            if self.strecke {
                if let (Some(a), Some(b)) = (mobile["a"].as_str(), mobile["b"].as_str()) {
                    let voll = format!("{text} · {a} – {b}");
                    if !a.is_empty() && !b.is_empty() && auftrag::kennung(&voll) {
                        return voll;
                    }
                }
            }
            text
        } else {
            format!(
                "{}{}#{}",
                prefix,
                if self.strecke { "L" } else { "P" },
                self.nummer + 1
            )
        }
    }
    fn rolle(&self) -> &'static str {
        if self.strecke {
            "Kontrollstrecke"
        } else if self.wert["check"] == true {
            "Kontrollpunkt"
        } else {
            "Passpunkt"
        }
    }
    fn schritt(&self) -> &'static str {
        if self.strecke {
            "Beide Endpunkte im Original prüfen und die Strecke unabhängig nachmessen."
        } else if self.pixel.is_some_and(|v| v > 3.) {
            "Die Bildmarken an derselben Ecke vergleichen. Bei Verdeckung seitlich versetzt neu aufnehmen."
        } else if self.wert["check"] == true {
            "Punkt vor Ort identifizieren und unabhängig nachmessen. Die Kontrolle vom Einpassen getrennt halten."
        } else {
            "Punktzuordnung, Einheit und Zielkoordinaten der Einpassung prüfen."
        }
    }
    fn werttext(&self) -> String {
        let mut zeile = vec![t(self.rolle()).to_owned(), self.ziel()];
        if let Some(x) = self.meter {
            zeile.push(if self.strecke {
                satz!(
                    "Δ {:+.1} mm · Grenze ±{:.1} mm",
                    1000. * x,
                    self.grenze * 1000.
                )
            } else {
                satz!(
                    "{:.1} mm · Grenze {:.1} mm",
                    1000. * x.abs(),
                    self.grenze * 1000.
                )
            });
        }
        if let Some(px) = self.pixel {
            zeile.push(satz!("Bildabweichung {:.2} / 3 px", px));
        }
        zeile.join(" · ")
    }
    pub(super) fn text(&self) -> String {
        format!("{}\n{}", self.werttext(), t(self.schritt()))
    }
    fn zuordnung(&self, s: &Survey) -> Option<Zeile> {
        if self.strecke {
            let l: messung::Distance = serde_json::from_value(self.wert.clone()).ok()?;
            if l.group != self.gruppe {
                return None;
            }
            let mut treffer = s.distances.iter().enumerate().filter(|(_, r)| **r == l);
            let (j, _) = treffer.next()?;
            treffer.next().is_none().then_some(Zeile::Strecke(j))
        } else {
            let p: RefPoint = serde_json::from_value(self.wert.clone()).ok()?;
            if p.group != self.gruppe {
                return None;
            }
            let mut treffer = s.refs.iter().enumerate().filter(|(_, r)| **r == p);
            let (j, _) = treffer.next()?;
            treffer.next().is_none().then_some(Zeile::Punkt(j))
        }
    }
    fn original(&self, s: &Survey, zeile: Zeile, ende: usize) -> Option<Value> {
        if !s.consent || self.zuordnung(s) != Some(zeile) {
            return None;
        }
        let g = s.capture.groups.get(self.gruppe)?;
        let index = match zeile {
            Zeile::Punkt(j) => {
                if let Some(ix) = s.refs[j].index {
                    ix
                } else {
                    let view = self.wert["triangulation"]["worstView"].as_str()?;
                    return bildpunkt::marke_laden(s, j, view);
                }
            }
            Zeile::Strecke(j) => *s.distances[j].indices.get(ende)?,
        };
        (index < g.size).then(|| {
            json!({"action":"observe","paths":s.paths,
            "files":s.capture.files,"group":g,"point":index})
        })
    }
}

pub(super) fn zeigen(ui: &mut Ui, root: Id, s: &Survey) -> Option<Value> {
    let list = liste(&s.fit, s.limit);
    if list.is_empty() {
        return None;
    }
    let id = root.with("abweichungen");
    let mut seite = ui
        .data(|d| d.get_temp::<usize>(id))
        .unwrap_or_default()
        .min((list.len() - 1) / 4);
    let mut start = None;
    ui.horizontal_wrapped(|ui| {
        if list.len() == 1 {
            ui.strong(t("Ein Wert liegt außerhalb der Grenze."));
        } else {
            ui.strong(satz!(
                "{} Abweichungen · größte Grenzüberschreitung zuerst",
                list.len()
            ));
        }
        if list.len() > 4 {
            if ui
                .add_enabled(seite > 0, Button::new(t("Zurück")))
                .clicked()
            {
                seite = seite.saturating_sub(1);
            }
            ui.label(format!("{}/{}", seite + 1, list.len().div_ceil(4)));
            if ui
                .add_enabled(4 * (seite + 1) < list.len(), Button::new(t("Weiter")))
                .clicked()
            {
                seite += 1;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, seite));
    for (i, h) in list.iter().enumerate().skip(seite * 4).take(4) {
        ui.push_id(("abweichung", i), |ui| {
            ui.colored_label(WARNUNG, h.werttext());
            ui.label(t(h.schritt()));
            let Some(z) = h.zuordnung(s) else { return };
            ui.horizontal_wrapped(|ui| {
                if ui.button(t("Zum Eintrag")).clicked() {
                    bildhinweis::schliessen(ui);
                    ui.data_mut(|d| {
                        d.insert_temp(root.with("group"), h.gruppe);
                        d.insert_temp(root.with("pruefzeile"), z);
                    });
                }
                let buttons: &[_] = if h.strecke {
                    &["Original A", "Original B"]
                } else if h.wert["marks"].as_array().is_some_and(|m| !m.is_empty()) {
                    &["Größte Bildabweichung ansehen"]
                } else {
                    &["Original ansehen"]
                };
                for (n, title) in buttons.iter().enumerate() {
                    if ui.add_enabled(s.consent, Button::new(t(title))).clicked() {
                        if let Some(job) = h.original(s, z, n) {
                            ui.data_mut(|d| d.insert_temp(root.with("group"), h.gruppe));
                            start = Some(job);
                        } else {
                            ui.data_mut(|d| {
                                d.insert_temp(
                                    root.with("message"),
                                    String::from("Originalzuordnung prüfen."),
                                )
                            });
                        }
                    }
                }
            });
        });
    }
    start
}
pub(super) fn sprung(ui: &Ui, root: Id, strecke: bool, zeile: usize, reihe: &Response) {
    let id = root.with("pruefzeile");
    let ziel = if strecke {
        Zeile::Strecke(zeile)
    } else {
        Zeile::Punkt(zeile)
    };
    if ui.data(|d| d.get_temp::<Zeile>(id)) == Some(ziel) {
        ui.data_mut(|d| d.remove::<Zeile>(id));
        reihe.scroll_to_me(Some(Align::Center));
        ui.painter().rect_stroke(
            reihe.rect.expand(2.),
            3.,
            (1.5, WARNUNG),
            StrokeKind::Outside,
        );
    }
}

#[test]
fn kontrollpunkt_und_strecke_oeffnen_genau_ihre_originale() {
    let (gruppe, bilder, mut bericht) = bildpunkt::testgruppe();
    let pt = &mut bericht["errors"][0];
    pt["triangulation"]["worstView"] = json!("2.jpg");
    pt["triangulation"]["maxPx"] = json!(1.2);
    pt["triangulation"]["errorsPx"] = json!([0., 0., 1.2]);
    pt["residual"] = json!(0.08);
    let linie = json!({"label":"K-2","indices":[1,12],"group":0,"deltaM":-0.05,"measured":4.05});
    bericht["distances"] = json!([linie]);
    let mut s = Survey {
        consent: true,
        limit: 0.012,
        refs: vec![serde_json::from_value(bericht["errors"][0].clone()).unwrap()],
        distances: vec![serde_json::from_value(linie).unwrap()],
        capture: Capture {
            groups: vec![serde_json::from_value(gruppe).unwrap()],
            files: bilder,
        },
        fit: Fit {
            registration: vec![bericht],
            ..Default::default()
        },
        ..Default::default()
    };
    let stand = sha(&s);
    let zeilen = liste(&s.fit, s.limit);
    assert_eq!(zeilen.len(), 2);
    assert_eq!(zeilen[0].ziel(), "G1 · T23");
    assert_eq!(zeilen[1].ziel(), "G1 · K-2");
    let z = zeilen[0].zuordnung(&s).unwrap();
    let bild = zeilen[0].original(&s, z, 0).unwrap();
    assert_eq!(bild["marking"]["view"], "2.jpg");
    assert_eq!(bild["file"]["sha"], s.capture.files[2]["sha"]);
    let l = zeilen[1].zuordnung(&s).unwrap();
    for (n, index) in [(0, 1), (1, 12)] {
        assert_eq!(zeilen[1].original(&s, l, n).unwrap()["point"], index);
    }
    assert!(zeilen[1].original(&s, z, 0).is_none());
    assert_eq!(stand, sha(&s));
    s.consent = false;
    assert!(zeilen[0].original(&s, z, 0).is_none());
    s.consent = true;
    s.capture.files[2]["sha"] = json!("fremd");
    assert!(zeilen[0].original(&s, z, 0).is_none());
    s.refs[0].check = false;
    assert!(zeilen[0].zuordnung(&s).is_none());
    s.distances[0].indices.swap(0, 1);
    assert!(zeilen[1].zuordnung(&s).is_none());
    assert!(liste(&s.fit, 0.08).is_empty());
    let mut b = s.fit.clone();
    b.registration[0]["errors"][0]["triangulation"]["maxPx"] = json!(3.01);
    assert_eq!(liste(&b, 0.08).len(), 1);
    assert!(!b.passed);
}
