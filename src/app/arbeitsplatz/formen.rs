//! Auch unvollständige Eingaben bleiben bis „Einsetzen“ als Formular erhalten.
use super::*;
use crate::atelier::{ring_ok, Aufbau, Dach, Flaeche, Punkt, Raum, Treppe};
fn punkte(s: &str) -> Result<Vec<Punkt>, String> {
    let mut pts = Vec::new();
    for line in s.lines().filter(|l| !l.trim().is_empty()) {
        let xy = line
            .split_whitespace()
            .map(|t| t.replace(',', ".").parse::<f64>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "Zahlen mit Leerzeichen trennen.")?;
        if xy.len() != 2 {
            return Err("Je Zeile ein X und ein Y.".into());
        }
        pts.push([xy[0], xy[1]]);
    }
    if !ring_ok(&pts) {
        return Err(
            "Mindestens drei Punkte, ohne Überschneidung. Letzten Punkt nicht wiederholen.".into(),
        );
    }
    Ok(pts)
}
fn umriss(ui: &mut Ui, p: &mut Vec<Punkt>, schliessen: bool) {
    let id = ui.id().with("umriss");
    let mut text = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| {
            p.iter()
                .map(|[a, b]| format!("{a}   {b}"))
                .collect::<Vec<_>>()
                .join("\n")
        });
    ui.label(txt("Eine Zeile pro Eckpunkt · X und Y mit Leerzeichen"));
    if ui
        .add(
            TextEdit::multiline(&mut text)
                .desired_width(ui.available_width())
                .desired_rows(4),
        )
        .changed()
    {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button(crate::sprache::t("Umriss anwenden")).clicked() {
            match punkte(&text) {
                Ok(c) => {
                    *p = c;
                    ui.data_mut(|d| d.remove::<String>(id));
                }
                Err(e) => {
                    ui.label(txt(e).color(RED));
                }
            }
        }
        if ui.button(crate::sprache::t("Zurück")).clicked() {
            ui.data_mut(|d| d.remove::<String>(id));
        }
        if schliessen && !p.is_empty() && ui.button(crate::sprache::t("Umriss lösen")).clicked() {
            p.clear();
            ui.data_mut(|d| d.remove::<String>(id));
        }
    });
}
fn aufbau(ui: &mut Ui, e: &mut Ebene) {
    let id = ui.id().with("aufbau");
    let mut raw = ui
        .data_mut(|d| d.get_temp::<[String; 5]>(id))
        .unwrap_or_else(|| {
            e.aufbau
                .as_ref()
                .map(|a| {
                    [
                        a.roh.to_string(),
                        a.aufbau.to_string(),
                        a.belag.to_string(),
                        a.estrich.to_string(),
                        a.quelle.clone(),
                    ]
                })
                .unwrap_or_default()
        });
    Grid::new("plattenaufbau")
        .spacing(vec2(6., 4.))
        .show(ui, |ui| {
            for (f, l) in raw.iter_mut().zip([
                "Rohplatte",
                "Aufbau gesamt",
                "davon Belag",
                "davon Estrich",
                "Beleg / Annahme",
            ]) {
                ui.label(txt(l));
                ui.add(TextEdit::singleline(f).desired_width(115.));
                ui.end_row();
            }
        });
    ui.data_mut(|d| d.insert_temp(id, raw.clone()));
    if let [Ok(roh), Ok(aufbau), Ok(belag), Ok(estrich)] =
        [0, 1, 2, 3].map(|i| raw[i].trim().replace(',', ".").parse::<f64>())
    {
        ui.label(txt(crate::sprache::satz!(
            "Gesamtdicke {:.3} · Restaufbau {:.3}",
            roh + aufbau,
            aufbau - belag - estrich
        )));
        if ui
            .add_enabled(
                !raw[4].trim().is_empty(),
                Button::new(crate::sprache::t("Aufbau übernehmen")),
            )
            .clicked()
        {
            e.aufbau = Some(Aufbau {
                roh,
                aufbau,
                belag,
                estrich,
                quelle: raw[4].clone(),
            });
            ui.data_mut(|d| d.remove::<[String; 5]>(id));
        }
    }
    if ui
        .button(crate::sprache::t("Eingaben zurücksetzen"))
        .clicked()
    {
        ui.data_mut(|d| d.remove::<[String; 5]>(id));
    }
    if e.aufbau.is_some() && ui.button(crate::sprache::t("Aufbau entfernen")).clicked() {
        e.aufbau = None;
        ui.data_mut(|d| d.remove::<[String; 5]>(id));
    }
}
pub(super) fn ausschnitt(ui: &mut Ui, r: &mut crate::atelier::Dachfenster) {
    ui.label(txt("Ausschnitt · horizontale Projektion"));
    ComboBox::from_id_salt("dachart")
        .selected_text(if r.art.is_empty() {
            crate::sprache::t("Dachfenster")
        } else {
            r.art.as_str()
        })
        .show_ui(ui, |ui| {
            for art in ["Dachfenster", "Gaube", "Aussparung"] {
                ui.selectable_value(&mut r.art, art.into(), art);
            }
        });
    Grid::new("fensterkoordinaten").show(ui, |ui| {
        zahlfeld(ui, "X links", &mut r.a[0]);
        zahlfeld(ui, "Y oben", &mut r.a[1]);
        zahlfeld(ui, "X rechts", &mut r.b[0]);
        zahlfeld(ui, "Y unten", &mut r.b[1]);
    });
    namefeld(ui, crate::sprache::t("Beleg der Öffnung"), &mut r.quelle);
}
pub(super) fn dach(ui: &mut Ui, d: &mut Dach) {
    ui.horizontal_wrapped(|ui| {
        for art in ["Walm", "Sattel X", "Sattel Y", "Flach"] {
            if ui.selectable_value(&mut d.art, art.into(), art).clicked() && art == "Flach" {
                d.prozent = 0.;
            }
        }
    });
    ui.label(txt("Traufrechteck vor Drehung · um die linke obere Ecke"));
    Grid::new("dachwerte")
        .spacing(vec2(12., 5.))
        .show(ui, |ui| {
            zahlfeld(ui, "X links", &mut d.a[0]);
            zahlfeld(ui, "Y oben", &mut d.a[1]);
            zahlfeld(ui, "X rechts", &mut d.b[0]);
            zahlfeld(ui, "Y unten", &mut d.b[1]);
            zahlfeld(ui, "Traufe Z", &mut d.traufe);
            zahlfeld(ui, "Drehung °", &mut d.drehung);
            if d.art != "Flach" {
                zahlfeld(ui, "Neigung %", &mut d.prozent);
            }
            feld(ui, "Dachdicke", &mut d.dicke);
        });
    namefeld(ui, crate::sprache::t("Beleg oder Annahme"), &mut d.quelle);
    let mut del = None;
    for (ix, o) in d.oeffnungen.iter_mut().enumerate() {
        ui.push_id(ix, |ui| {
            ausschnitt(ui, o);
            if ui
                .button(crate::sprache::t("Ausschnitt entfernen"))
                .clicked()
            {
                del = Some(ix);
            }
        });
    }
    if let Some(ix) = del {
        d.oeffnungen.remove(ix);
    }
    formular(
        ui,
        "+ Dachausschnitt",
        Default::default(),
        ausschnitt,
        &mut d.oeffnungen,
    );
}
pub(super) fn teil(ui: &mut Ui, t: &mut crate::atelier::Teilgeschoss) {
    namefeld(ui, crate::sprache::t("Name der Teilebene"), &mut t.name);
    Grid::new("teilung").show(ui, |ui| zahlfeld(ui, "Fußboden Z", &mut t.z));
    umriss(ui, &mut t.kontur, false);
    namefeld(ui, crate::sprache::t("Beleg"), &mut t.quelle);
}
pub(super) fn treppe(ui: &mut Ui, t: &mut Treppe) {
    ui.label(txt(
        "Von unten nach oben. Zwei Punkte gerade, drei mit L-Podest, vier mit U-Podest.",
    ));
    Grid::new("treppe").spacing(vec2(8., 4.)).show(ui, |ui| {
        zahlfeld(ui, "Laufbreite", &mut t.breite);
        zahlfeld(ui, "Lochrand", &mut t.rand);
        ui.label(txt("Steigungen"));
        ui.add(DragValue::new(&mut t.steigungen).range(0..=48));
        ui.end_row();
        ui.label(txt("Überdeckt"));
        ui.add(DragValue::new(&mut t.ueberdeckt).range(0..=46));
        ui.end_row();
        for (i, p) in t.linie.iter_mut().enumerate() {
            zahlfeld(ui, &format!("P{} · X", i + 1), &mut p[0]);
            zahlfeld(ui, &format!("P{} · Y", i + 1), &mut p[1]);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if t.linie.len() < 4 && ui.button(crate::sprache::t("+ Punkt")).clicked() {
            t.linie.push([0., 0.]);
        }
        if !t.linie.is_empty() && ui.button(crate::sprache::t("Letzten lösen")).clicked() {
            t.linie.pop();
        }
    });
    namefeld(ui, crate::sprache::t("Beleg oder Annahme"), &mut t.quelle);
}
pub(super) fn raum(ui: &mut Ui, r: &mut Raum) {
    namefeld(ui, crate::sprache::t("Bezeichnung"), &mut r.name);
    ComboBox::from_id_salt("zuordnung")
        .selected_text(if r.raumtext() {
            crate::sprache::t("Raum")
        } else {
            r.art.as_str()
        })
        .show_ui(ui, |ui| {
            for art in ["Raum", "Außenfläche", "Treppe", "Zone", "Hinweis"] {
                ui.selectable_value(&mut r.art, art.to_owned(), art);
            }
        });
    if !r.raumtext() {
        ui.label(txt("Beschriftung in SURVEY, kein eigener Raum in PLAN."));
    }
    Grid::new("raum").show(ui, |ui| {
        zahlfeld(ui, "Text X", &mut r.mitte[0]);
        zahlfeld(ui, "Text Y", &mut r.mitte[1]);
        feld(ui, "Planfläche", &mut r.flaeche);
    });
    namefeld(ui, crate::sprache::t("Beleg"), &mut r.quelle);
}
pub(super) fn platte(ui: &mut Ui, f: &mut Flaeche) {
    namefeld(ui, crate::sprache::t("Flächenname"), &mut f.name);
    Grid::new("platte").show(ui, |ui| {
        zahlfeld(ui, "Oberkante Z", &mut f.z);
        feld(ui, "Dicke", &mut f.dicke);
    });
    umriss(ui, &mut f.kontur, false);
    namefeld(ui, crate::sprache::t("Beleg oder Annahme"), &mut f.quelle);
}
fn formular<T: Clone + Send + Sync + 'static>(
    ui: &mut Ui,
    label: &str,
    init: T,
    form: fn(&mut Ui, &mut T),
    werte: &mut Vec<T>,
) {
    ui.collapsing(label, |ui| {
        let id = ui.id().with(label);
        let mut v = ui.data_mut(|d| d.get_temp::<T>(id)).unwrap_or(init);
        form(ui, &mut v);
        ui.data_mut(|d| d.insert_temp(id, v.clone()));
        if ui.button(crate::sprache::t("Einsetzen")).clicked() {
            werte.push(v);
        }
        if ui.button(crate::sprache::t("Eingaben leeren")).clicked() {
            ui.data_mut(|d| d.remove::<T>(id));
        }
    });
}
pub(super) fn eingabe(ui: &mut Ui, m: &mut Modell, level: usize, zeig: Option<usize>) {
    ui.collapsing(crate::sprache::t("Raumflächen abgleichen"), |ui| {
        let treffer = crate::atelier::konturen::analyse(m, level);
        if treffer.is_empty() {
            ui.label(txt("Wandstärken und geschlossene Wandzüge prüfen."));
        }
        let flaeche = if m.einheit == "m" { "m²" } else { "rel.²" };
        let unklar = m
            .raeume
            .iter()
            .enumerate()
            .filter(|(i, r)| {
                r.ebene == level
                    && r.raumtext()
                    && !treffer.iter().any(|t| t.stempel.as_slice() == [*i])
            })
            .map(|(_, r)| r.name.as_str())
            .collect::<Vec<_>>();
        if !unklar.is_empty() {
            ui.label(
                txt(crate::sprache::satz!(
                    "Zuordnung offen · {}",
                    unklar.join(", ")
                ))
                .color(WARNUNG),
            );
        }
        for r in treffer {
            let name = if let [k] = r.stempel.as_slice() {
                &m.raeume[*k].name
            } else {
                "Zuordnung offen"
            };
            let basis = if r.innen { "Innenkante" } else { "Achsen" };
            ui.label(bold(format!("{name} · {:.2} {flaeche}", r.flaeche), 13.));
            ui.label(txt(crate::sprache::satz!(
                "{basis} · {} Wände · ({:.2}, {:.2})",
                r.waende.len(),
                r.punkt[0],
                r.punkt[1]
            )));
            if let Some(f) = r.frei.filter(|_| !r.innen) {
                ui.label(txt(crate::sprache::satz!(
                    "Ohne Wandkörper {f:.2} {flaeche}"
                )))
                .on_hover_text(crate::sprache::t(
                    "Modellierte Wände mit durchgehenden Schwellen abgezogen. Keine Normfläche.",
                ));
            }
            if let [k] = r.stempel.as_slice() {
                if let Some(a) = m.raeume[*k].flaeche.filter(|_| m.einheit == "m") {
                    let mut info = format!("Aufdruck {a:.2} m²");
                    if let Some(f) = r.frei.filter(|_| r.teiltexte.is_empty()) {
                        info.push_str(&format!(" · Differenz {:+.2} m²", f - a));
                    }
                    ui.label(txt(info));
                }
            }
            if !r.teiltexte.is_empty() {
                let teile = r
                    .teiltexte
                    .iter()
                    .map(|j| m.raeume[*j].name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                ui.label(
                    txt(crate::sprache::satz!(
                        "Teilflächen gesondert prüfen · {teile}"
                    ))
                    .color(WARNUNG),
                );
            }
        }
    });
    let key = (m.id.clone(), level);
    ui.push_id(key, |ui| {
        let e = &mut m.ebenen[level];
        ui.collapsing(crate::sprache::t("Geschossumriss und Bodenplatte"), |ui| {
            umriss(ui, &mut e.kontur, true);
            ui.separator();
            aufbau(ui, e);
            Grid::new("abschluss").show(ui, |ui| {
                feld(ui, "Abschlussplatte", &mut m.decke);
            });
        });
        ui.collapsing(
            crate::sprache::satz!(
                "Räume · {}",
                m.raeume.iter().filter(|r| r.ebene == level).count()
            ),
            |ui| {
                let mut del = None;
                for (ix, r) in m
                    .raeume
                    .iter_mut()
                    .enumerate()
                    .filter(|(_, r)| r.ebene == level)
                {
                    ui.push_id(ix, |ui| {
                        ui.collapsing(r.name.clone(), |ui| {
                            raum(ui, r);
                            if ui.button(crate::sprache::t("Raumtext entfernen")).clicked() {
                                del = Some(ix);
                            }
                        });
                    });
                }
                if let Some(ix) = del {
                    m.raeume.remove(ix);
                }
                formular(
                    ui,
                    "+ Raumtext",
                    Raum {
                        ebene: level,
                        ..Default::default()
                    },
                    raum,
                    &mut m.raeume,
                );
            },
        );
        if level + 1 < m.ebenen.len() {
            CollapsingHeader::new(crate::sprache::t("Treppen nach oben"))
                .open(zeig.map(|_| true))
                .show(ui, |ui| {
                    let mut del = None;
                    for (ix, t) in m
                        .treppen
                        .iter_mut()
                        .enumerate()
                        .filter(|(_, r)| r.ebene == level)
                    {
                        ui.push_id(ix, |ui| {
                            let kopf = ui.label(
                                bold(
                                    crate::sprache::satz!(
                                        "Treppe {} · {} → {}",
                                        ix + 1,
                                        m.ebenen[level].name,
                                        m.ebenen[level + 1].name
                                    ),
                                    14.,
                                )
                                .color(TEAL),
                            );
                            if Some(ix) == zeig {
                                kopf.scroll_to_me(Some(Align::Min));
                            }
                            treppe(ui, t);
                            if ui.button(crate::sprache::t("Treppe entfernen")).clicked() {
                                del = Some(ix);
                            }
                        });
                    }
                    if let Some(ix) = del {
                        m.treppen.remove(ix);
                    }
                    formular(
                        ui,
                        "+ Treppe",
                        Treppe {
                            ebene: level,
                            ..Default::default()
                        },
                        treppe,
                        &mut m.treppen,
                    );
                });
        }
        ui.collapsing(crate::sprache::t("Teilgeschosse und Versätze"), |ui| {
            let mut del = None;
            let gebunden = m.teilgeschosse.iter().map(|t|
                m.teilbezug(t).map(|s| (s.name.clone(),m.teilhoehe(t)))
            ).collect::<Vec<_>>();
            for (ix, t) in m
                .teilgeschosse
                .iter_mut()
                .enumerate()
                .filter(|(_, r)| r.ebene == level)
            {
                ui.push_id(ix, |ui| {
                    ui.collapsing(t.name.clone(), |ui| {
                        if let Some((name,z))=&gebunden[ix] {
                            ui.label(txt(crate::sprache::satz!("{name} · OK Fußboden {z:+.3} {}",m.einheit)));
                            ui.label(txt("Die Platte folgt der Geschosshöhe und dem Versatz. Für eine eigene Kote die Zuordnung im Höhenversatz lösen."));
                            ui.label(txt(&t.quelle));
                            return;
                        }
                        teil(ui, t);
                        if let Some(v) = m.ebenen[level].z {
                            if (t.z - v).abs() < 0.05 {
                                ui.label(
                                    txt("Unter 5 cm · PLAN übernimmt diese Kote als Arbeitsebene.")
                                        .color(WARNUNG),
                                );
                            }
                        }
                        if ui.button(crate::sprache::t("Teilgeschoss entfernen")).clicked() {
                            del = Some(ix);
                        }
                    });
                });
            }
            if let Some(ix) = del {
                m.teilgeschosse.remove(ix);
            }
            formular(
                ui,
                "+ Teilgeschoss",
                crate::atelier::Teilgeschoss {
                    ebene: level,
                    ..Default::default()
                },
                teil,
                &mut m.teilgeschosse,
            );
        });
        ui.collapsing(crate::sprache::t("Balkone und freie Platten"), |ui| {
            let mut del = None;
            for (ix, r) in m
                .flaechen
                .iter_mut()
                .enumerate()
                .filter(|(_, r)| r.ebene == level)
            {
                ui.push_id(ix, |ui| {
                    ui.collapsing(r.name.clone(), |ui| {
                        platte(ui, r);
                        if ui.button(crate::sprache::t("Platte entfernen")).clicked() {
                            del = Some(ix);
                        }
                    });
                });
            }
            if let Some(ix) = del {
                m.flaechen.remove(ix);
            }
            formular(
                ui,
                "+ Platte",
                Flaeche {
                    ebene: level,
                    ..Default::default()
                },
                platte,
                &mut m.flaechen,
            );
        });
    });
    ui.collapsing(crate::sprache::t("Dachflächen"), |ui| {
        let mut del = None;
        for (ix, d) in m.daecher.iter_mut().enumerate() {
            ui.push_id(ix, |ui| {
                dach(ui, d);
                if ui.button(crate::sprache::t("Dach entfernen")).clicked() {
                    del = Some(ix);
                }
            });
        }
        if let Some(ix) = del {
            m.daecher.remove(ix);
        }
        formular(ui, "+ Dach", Dach::default(), dach, &mut m.daecher);
    });
}
