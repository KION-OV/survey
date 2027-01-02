use super::*;
use crate::atelier::ausbau::{rgb, Detail, Gruppe, Ort3, SCHUTZARTEN};

fn farbe(ui: &mut Ui, name: &str, s: &mut String) {
    ui.label(txt(name));
    ui.horizontal(|ui| {
        let mut c = rgb(s).unwrap_or([205, 205, 205]);
        if ui.color_edit_button_srgb(&mut c).changed() {
            *s = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
        }
        if s.is_empty() {
            ui.label(txt("Standard"));
        } else {
            ui.label(txt(s.as_str()));
            if ui
                .small_button("×")
                .on_hover_text(crate::sprache::t("Standardfarbe"))
                .clicked()
            {
                s.clear();
            }
        }
    });
    ui.end_row();
}
fn vektor(ui: &mut Ui, v: &mut Ort3) {
    ui.horizontal(|ui| {
        for k in v {
            ui.add(DragValue::new(k).speed(0.005).max_decimals(4));
        }
    });
}
fn liste(ui: &mut Ui, p: &mut Vec<Ort3>) {
    let mut raus = None;
    for (i, p) in p.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                vektor(ui, p);
                if ui.small_button("×").clicked() {
                    raus = Some(i);
                }
            });
        });
    }
    if let Some(i) = raus {
        p.remove(i);
    }
    if ui.button(crate::sprache::t("+ Koordinate")).clicked() {
        p.push(*p.last().unwrap_or(&[0.; 3]));
    }
}
fn zeige_detail(
    ui: &mut Ui,
    d: &mut Detail,
    namen: &[String],
    staffeln: &[(String, f64)],
    bilder: usize,
) {
    namefeld(ui, crate::sprache::t("Name"), &mut d.name);
    ui.checkbox(&mut d.verdeckt, crate::sprache::t("Ausblenden"));
    ui.checkbox(&mut d.dach, crate::sprache::t("Mit dem Dach ausblenden"));
    if !staffeln.is_empty() {
        ui.label(txt("Höhenbezug · Versatz zu Z"));
        ComboBox::from_id_salt("detail_staffel")
            .width(ui.available_width())
            .selected_text(if d.staffel.is_empty() {
                crate::sprache::t("Hauptteil · ±0 m")
            } else {
                &d.staffel
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut d.staffel,
                    String::new(),
                    crate::sprache::t("Hauptteil · ±0 m"),
                );
                for (n, z) in staffeln {
                    ui.selectable_value(&mut d.staffel, n.clone(), format!("{n} · {z:+.3} m"));
                }
            });
        if let Some((_, z)) = staffeln.iter().find(|(n, _)| n == &d.staffel) {
            ui.label(txt(crate::sprache::satz!(
                "Zum eingegebenen Z kommt einmal {z:+.3} m."
            )));
        }
        if !d.kopien_staffeln.is_empty() {
            ui.label(txt(
                "Einzelzuordnungen haben Vorrang. Unter Höhenstaffel prüfen.",
            ));
        }
    }
    let mut mobil = d.sonnenschutz.is_some();
    if ui
        .add_enabled(
            !d.dach || mobil,
            Checkbox::new(&mut mobil, "Beweglicher Sonnenschutz"),
        )
        .changed()
    {
        d.sonnenschutz = mobil.then(Default::default);
    }
    if let Some(z) = &mut d.sonnenschutz {
        ComboBox::from_id_salt("schutzart")
            .selected_text(if z.art.is_empty() {
                crate::sprache::t("Art auswählen")
            } else {
                &z.art
            })
            .show_ui(ui, |ui| {
                for name in SCHUTZARTEN {
                    ui.selectable_value(&mut z.art, name.into(), name);
                }
            });
        ui.label(txt("Befund für dieses Teil und alle Wiederholungen"));
        ui.add(
            TextEdit::multiline(&mut z.beleg)
                .desired_rows(2)
                .desired_width(ui.available_width()),
        );
        if bilder > 0 {
            ui.collapsing(
                crate::sprache::satz!(
                    "Bildbelege · {}",
                    z.bilder
                        .iter()
                        .map(|n| format!("#{n}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for n in 1..=bilder {
                            let an = z.bilder.contains(&n);
                            if ui.selectable_label(an, format!("#{n}")).clicked() {
                                if an {
                                    z.bilder.retain(|i| *i != n)
                                } else {
                                    z.bilder.push(n);
                                    z.bilder.sort_unstable();
                                }
                            }
                        }
                    });
                },
            );
        }
    }
    ComboBox::from_id_salt("typ")
        .selected_text(if d.art.is_empty() {
            crate::sprache::t("Typ wählen")
        } else {
            &d.art
        })
        .show_ui(ui, |ui| {
            for typ in [
                "Quader",
                "Platte",
                "Fläche",
                "Stab",
                "Rohr",
                "Brüstung",
                "Geländer",
                "Glasgeländer",
                "Holzgeländer",
                "Handlauf",
            ] {
                ui.selectable_value(&mut d.art, typ.into(), typ);
            }
        });
    ComboBox::from_id_salt("ebenenliste")
        .selected_text(
            d.ebene
                .and_then(|k| namen.get(k))
                .map_or("Gesamtmodell", String::as_str),
        )
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut d.ebene, None, crate::sprache::t("Gesamtmodell"));
            for (k, name) in namen.iter().enumerate() {
                ui.selectable_value(&mut d.ebene, Some(k), name);
            }
        });
    Grid::new("masse").show(ui, |ui| {
        farbe(ui, "Farbe", &mut d.farbe);
        if !matches!(d.art.as_str(), "Quader" | "Fläche") {
            zahlfeld(ui, "Höhe", &mut d.hoehe);
            if d.art != "Platte" {
                zahlfeld(ui, "Breite", &mut d.breite);
            }
            if d.art.ends_with("geländer") || d.art == "Geländer" {
                zahlfeld(ui, "Stababstand", &mut d.abstand);
            }
        }
    });
    ui.label(txt("Koordinaten · X / Y / Z"));
    ui.push_id("punkte", |ui| liste(ui, &mut d.punkte));
    ui.collapsing(
        crate::sprache::satz!("Wiederholen · {} Versätze", d.versatz.len()),
        |ui| liste(ui, &mut d.versatz),
    );
    ui.label(txt("Beleg und Annahmen"));
    ui.add(TextEdit::multiline(&mut d.quelle).desired_width(ui.available_width()));
}
fn wandansicht(ui: &mut Ui, a: &mut crate::atelier::ausbau::Ausbau, einheit: &str) {
    // Ein eigener Grundwert in der vorhandenen Stilfolge. Ausnahmen pro
    // Feld und Geschoss bleiben erhalten. Niemals eine Messung nachtragen.
    let index = a.gruppen.iter().rposition(|g| g.ids == ["Wand"]);
    let alt = index.and_then(|k| a.gruppen[k].tiefe);
    let mut neu = alt;
    Grid::new("wandansicht").show(ui, |ui| {
        feld(ui, &format!("Wandsichttiefe ({einheit})"), &mut neu);
    });
    let fehler = ui.id().with("ansicht_unzulaessig");
    if neu != alt {
        let ok = neu.is_none_or(|v| (0.001..=10.).contains(&v));
        ui.data_mut(|d| d.insert_temp(fehler, !ok));
        if ok {
            if let Some(i) = index {
                a.gruppen[i].tiefe = neu;
            } else if neu.is_some() {
                a.gruppen.insert(
                    0,
                    Gruppe {
                        ids: vec!["Wand".to_owned()],
                        tiefe: neu,
                        quelle: "Manuell gesetzte Darstellungstiefe. Wanddicke offen.".into(),
                        ..Default::default()
                    },
                );
            }
        }
    }
    if ui.data(|d| d.get_temp::<bool>(fehler).unwrap_or_default()) {
        ui.label(txt("Wert zwischen 0,001 und 10 eingeben oder das Feld leeren.").color(WARNUNG));
    }
    ui.label(txt(
        "Nur für die Ansicht. Gemessene Dicken und nachfolgende Sondergruppen haben Vorrang.",
    ));
}
fn zeige_gruppe(ui: &mut Ui, g: &mut Gruppe) {
    ui.label(txt(g.ids.join(", ")));
    Grid::new("farbe").show(ui, |ui| {
        farbe(ui, "Grundfarbe", &mut g.farbe);
        farbe(ui, "Rahmen", &mut g.rahmen);
        farbe(ui, "Läden", &mut g.laeden);
        feld(ui, "Sichttiefe", &mut g.tiefe);
    });
    ComboBox::from_id_salt("gruppe")
        .selected_text(if g.art.is_empty() {
            crate::sprache::t("Ursprünglicher Typ")
        } else {
            &g.art
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(
                &mut g.art,
                String::new(),
                crate::sprache::t("Ursprünglicher Typ"),
            );
            for t in ["Fenster", "Tür", "Tor", "Glas", "Lamellen", "Offen", "Putz"] {
                ui.selectable_value(&mut g.art, t.into(), t);
            }
        });
    let mut n = g.felder.unwrap_or_default();
    if ui
        .add(Slider::new(&mut n, 0..=16).text("Felder · 0 automatisch"))
        .changed()
    {
        g.felder = (n != 0).then_some(n);
    }
    for (s, opt) in [("Oberlicht", &mut g.oberlicht), ("Fasche", &mut g.band)] {
        ui.horizontal(|ui| {
            ui.label(txt(s));
            for (k, text) in [(None, "Auto"), (Some(true), "Ja"), (Some(false), "Nein")] {
                ui.selectable_value(opt, k, text);
            }
        });
    }
    ui.label(txt(g.quelle.as_str()));
}

pub(super) fn inhalt(ui: &mut Ui, m: &mut Modell, b: &mut Blatt) {
    let staffeln = m
        .staffeln
        .iter()
        .map(|s| (s.name.clone(), m.dz(&s.name)))
        .collect::<Vec<_>>();
    let bilder = crate::atelier::bildbezug::bildfolge(&m.quellen).len();
    if m.ausbau.is_none()
        && ui
            .button(crate::sprache::t("+ Darstellungsdetails"))
            .clicked()
    {
        m.ausbau = Some(Default::default());
    }
    let Some(a) = &mut m.ausbau else {
        return;
    };
    let namen = m.ebenen.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    ui.collapsing(crate::sprache::t("Farben und Gebäudehülle"), |ui| {
        ui.label(txt(
            "Darstellungsannahmen bleiben getrennt von übernommenen Maßen.",
        ));
        wandansicht(ui, a, &m.einheit);
        ui.label(txt(&a.befund));
        Grid::new("stil").striped(true).show(ui, |ui| {
            for (s, f) in [
                ("Wand", &mut a.putz),
                ("Dach", &mut a.dach),
                ("Sockel", &mut a.sockel),
                ("Rahmen", &mut a.rahmen),
                ("Türen", &mut a.holz),
                ("Verglasung", &mut a.glas),
                ("Metall", &mut a.metall),
                ("Platten", &mut a.decke),
                ("Gelände", &mut a.boden),
            ] {
                farbe(ui, s, f);
            }
            feld(ui, "Gelände Z", &mut a.horizont);
        });
        if ui
            .button(crate::sprache::t("Aktuellen Blick merken"))
            .clicked()
        {
            a.blick = Some([
                b.drehung.to_degrees().rem_euclid(360.) as f64,
                b.blick.to_degrees() as f64,
            ]);
        }
        for (k, g) in a.gruppen.iter_mut().enumerate() {
            ui.push_id(k, |ui| {
                ui.collapsing(
                    crate::sprache::satz!(
                        "Gruppe {} · {}",
                        k + 1,
                        g.ids.first().map_or("", String::as_str)
                    ),
                    |ui| zeige_gruppe(ui, g),
                );
            });
        }
    });
    ui.label(bold(
        crate::sprache::satz!("Details in 3D · {}", a.details.len()),
        13.,
    ));
    ComboBox::from_id_salt("bauteile")
        .width(ui.available_width())
        .selected_text(
            b.detail
                .and_then(|k| a.details.get(k))
                .map_or("Detail auswählen", |d| d.name.as_str()),
        )
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut b.detail, None, crate::sprache::t("Keine Auswahl"));
            for (k, d) in a.details.iter().enumerate() {
                ui.selectable_value(&mut b.detail, Some(k), &d.name);
            }
        });
    if let Some(k) = b.detail.filter(|k| *k < a.details.len()) {
        ui.push_id(("erweitert", k), |ui| {
            zeige_detail(ui, &mut a.details[k], &namen, &staffeln, bilder);
            let id = ui.id().with("delta");
            let mut delta = ui.data_mut(|d| d.get_temp::<Ort3>(id)).unwrap_or_default();
            ui.label(txt("Gesamtversatz · X / Y / Z"));
            vektor(ui, &mut delta);
            ui.horizontal(|ui| {
                if ui.button(crate::sprache::t("Verschieben")).clicked() {
                    a.details[k].verschiebe(delta);
                    delta = [0.; 3];
                }
                if ui.button(crate::sprache::t("Kopieren")).clicked() {
                    let mut neu = a.details[k].clone();
                    neu.verschiebe(delta);
                    neu.name.push_str(" · Kopie");
                    a.details.push(neu);
                    b.detail = Some(a.details.len() - 1);
                    delta = [0.; 3];
                }
                if ui.button(crate::sprache::t("Löschen")).clicked() {
                    a.details.remove(k);
                    b.detail = None;
                }
            });
            ui.data_mut(|d| d.insert_temp(id, delta));
        });
    }
    ui.collapsing(crate::sprache::t("+ Neues Detail"), |ui| {
        let id = ui.id().with("neu");
        let mut d = ui
            .data_mut(|d| d.get_temp::<Detail>(id))
            .unwrap_or_default();
        zeige_detail(ui, &mut d, &namen, &staffeln, bilder);
        ui.data_mut(|v| v.insert_temp(id, d.clone()));
        if ui.button(crate::sprache::t("Einsetzen")).clicked() {
            b.detail = Some(a.details.len());
            a.details.push(d);
        }
    });
}
