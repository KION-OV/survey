//! Geführte Zweipunktablesung. Nur das registrierte Original ist anklickbar.
use super::*;
use crate::atelier::messbuch::{bildmass::Bildmass, Index, Ziel};

#[derive(Default)]
pub(super) struct Ablesung {
    ziel: Option<(Ziel, usize)>,
    punkte: [Option<Punkt>; 2],
    aktiv: usize,
    fehler: String,
}

impl Vergleich {
    pub(in crate::app) fn ablesen(&mut self, z: Ziel, feld: usize, punkte: Option<[Punkt; 2]>) {
        self.messen = false;
        self.durchlicht = false;
        self.kamera = Default::default();
        self.ablesung = Some(Ablesung {
            ziel: Some((z, feld)),
            punkte: punkte.map(|q| q.map(Some)).unwrap_or_default(),
            ..Default::default()
        });
    }
}

fn auswahl(m: &Modell, b: &Blatt, fassade: bool) -> Vec<(Ziel, usize)> {
    let Some(w) = b.objekt(m) else { return vec![] };
    if let Some(o) = b.loch.and_then(|k| w.oeffnungen.get(k)) {
        let z = Ziel::Oeffnung(w.id.clone(), o.id.clone());
        let mut v = vec![(z.clone(), 2), (z.clone(), 0)];
        if fassade {
            v.extend([(z.clone(), 1), (z, 3)]);
        }
        v
    } else {
        let z = Ziel::Wand(w.id.clone());
        vec![
            (z.clone(), 0),
            if fassade {
                (z, 1)
            } else {
                (Ziel::Dicke(w.id.clone()), 0)
            },
        ]
    }
}

fn hinweis(z: &Ziel, k: usize) -> &'static str {
    match (z, k) {
        (Ziel::Oeffnung(..), 0) => "Vom Wandanfang A zur ersten Laibung messen.",
        (Ziel::Oeffnung(..), 1) => "Vom fertigen Fußboden bis zur Unterkante der Öffnung messen.",
        (Ziel::Oeffnung(..), 2) => "Beide Laibungen auf gleicher Höhe markieren.",
        (Ziel::Oeffnung(..), 3) => "Von der Unterkante bis zum Sturz auf derselben Seite messen.",
        (Ziel::Dicke(_), _) => "Im Grundriss quer von Wandfläche zu Wandfläche messen.",
        (Ziel::Wand(_), 0) => "Die beiden Achsenden A und B markieren.",
        _ => "Vom Wandfuß bis zum Abschluss der Wand messen.",
    }
}

impl Ablesung {
    pub fn zeile(
        &mut self,
        ui: &mut Ui,
        m: &mut Modell,
        b: &Blatt,
        blatt: &Bildbezug,
        weiter: &mut Option<Ziel>,
    ) -> bool {
        let liste = auswahl(m, b, blatt.fassade.is_some());
        if self.ziel.as_ref().is_some_and(|wahl| !liste.contains(wahl)) {
            *self = Self::default();
        }
        let mut schliessen = false;
        ui.horizontal_wrapped(|ui| {
            if liste.is_empty() {
                ui.label(txt("Eine Wand oder Öffnung im Modell auswählen.").color(WARNUNG));
            } else {
                ui.menu_button(
                    self.ziel
                        .as_ref()
                        .map(|(z, k)| {
                            format!("{} · {}", z.objekt().unwrap_or_default(), z.namen()[*k])
                        })
                        .unwrap_or_else(|| "Maß auswählen".into()),
                    |ui| {
                        for (z, k) in liste {
                            if ui.button(z.namen()[k]).clicked() {
                                *self = Self {
                                    ziel: Some((z, k)),
                                    ..Default::default()
                                };
                                ui.close_menu();
                            }
                        }
                    },
                );
                for (i, titel) in ["Punkt 1", "Punkt 2"].iter().enumerate() {
                    if ui.selectable_label(self.aktiv == i, *titel).clicked() {
                        self.aktiv = i;
                    }
                }
                if ui.small_button(crate::sprache::t("Neu setzen")).clicked() {
                    self.punkte = [None; 2];
                    self.aktiv = 0;
                    self.fehler.clear();
                }
            }
            if ui.button(crate::sprache::t("Beenden")).clicked() {
                schliessen = true;
            }
        });
        let Some((ziel, k)) = self.ziel.clone() else {
            return schliessen;
        };
        let ergebnis = match self.punkte {
            [Some(a), Some(c)] => Some(Bildmass::ablesen(m, blatt, ziel.clone(), k, [a, c])),
            _ => None,
        };
        let ablesung = ergebnis.as_ref().and_then(|r| r.as_ref().ok());
        // Das Bild unter den Punkten nicht verkleinern, sobald die zweite
        // Markierung gesetzt ist. Die Aktionszeile ist von Anfang an sichtbar.
        ui.horizontal_wrapped(|ui| match &ergebnis {
            None => {
                ui.label(txt(hinweis(&ziel, k)));
            }
            Some(Err(e)) => {
                ui.label(txt(e).color(WARNUNG));
            }
            Some(Ok(ab)) => {
                let wert = Index::neu(m).ergebnis(&ziel).and_then(|p| p.werte[k]);
                let delta = wert.map_or_else(
                    || "Modellmaß offen".into(),
                    |v| format!("zum Modell {:+.1} mm", (ab.wert - v) * 1000.),
                );
                ui.label(
                    bold(
                        format!("{:.3} m", ab.wert).replace('.', crate::sprache::dezimal()),
                        15.,
                    )
                    .color(TEAL),
                );
                ui.label(txt(crate::sprache::satz!(
                    "{delta} · Querversatz {:.1} mm",
                    1000. * ab.quer
                )
                .replace('.', crate::sprache::dezimal())));
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    ablesung.is_some(),
                    aktionstaste(crate::sprache::t("Im Messbuch vergleichen")),
                )
                .on_disabled_hover_text(crate::sprache::t(
                    "Zuerst zwei Punkte in Maßrichtung markieren.",
                ))
                .clicked()
            {
                if let Some(ab) = ablesung {
                    match ab.clone().eintragen(m) {
                        Ok(()) => {
                            *weiter = Some(ziel.clone());
                            schliessen = true;
                        }
                        Err(e) => self.fehler = e,
                    }
                }
            }
            if ui
                .button(crate::sprache::t("Zum Messbuch"))
                .on_hover_text(crate::sprache::t("Die aktuelle Ablesung nicht eintragen"))
                .clicked()
            {
                *weiter = Some(ziel);
                schliessen = true;
            }
            if ablesung.is_some_and(|ab| ab.ausserhalb) {
                ui.label(
                    txt("Außerhalb der Passpunkte. Den Aufnahmebereich erweitern.").color(WARNUNG),
                );
            } else {
                ui.label(txt("Bildannahme · Die Zeichnung bleibt unverändert."));
            }
        });
        if !self.fehler.is_empty() {
            ui.label(txt(&self.fehler).color(WARNUNG));
        }
        schliessen
    }
    pub fn punkt(&mut self, q: Punkt) {
        if self.ziel.is_none() {
            return;
        }
        self.punkte[self.aktiv] = Some(q);
        self.aktiv = 1 - self.aktiv;
        self.fehler.clear();
    }
    pub fn anzeigen(&self, p: &Painter, at: &impl Fn(Punkt) -> Pos2, maus: Option<Pos2>) {
        let e = self.punkte.map(|q| q.map(at));
        if let [Some(a), Some(b)] = e {
            p.line_segment([a, b], (4., WHITE));
            p.line_segment([a, b], (2., TEAL));
        } else if let (Some(a), Some(b)) = (e.into_iter().flatten().next(), maus) {
            p.line_segment([a, b], (1.5, TEAL));
        }
        for (i, q) in e.into_iter().enumerate() {
            if let Some(q) = q {
                let col = if self.aktiv == i { WARNUNG } else { TEAL };
                p.circle(q, 5., WHITE, (2., col));
                p.circle_filled(q, 1.5, col);
                let l = q + vec2(0., -18.);
                p.circle_filled(l, 9., col);
                p.text(
                    l,
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    sem(12.),
                    WHITE,
                );
            }
        }
    }
}
