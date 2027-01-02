//! Die Tabelle zeigt dieselben Werte und denselben Prüfstand wie das Messbuch.
//! Der gemerkte Vergleich bleibt flüchtig und hat keine Freigabewirkung.
use super::{navigation::Objekt, zweitfenster::Fenster, *};
use crate::atelier::messbuch::Status;
use std::collections::BTreeSet;

fn zahlwert(n: Option<f64>) -> String {
    n.map_or_else(|| "offen".into(), |x| zahl(x, 3))
}
fn diff(alt: Option<&Objekt>, z: &Objekt) -> String {
    let Some(alt) = alt else { return "Neu".into() };
    let mut differenzen = Vec::new();
    for (name, a, b) in [
        ("L/B", alt.breite, z.breite),
        ("H", alt.hoehe, z.hoehe),
        ("D", alt.dicke, z.dicke),
        ("BRH", alt.bruestung, z.bruestung),
        ("ab A", alt.station, z.station),
    ] {
        if a != b {
            differenzen.push(match (a, b) {
                (Some(a), Some(b)) => {
                    let delta = b - a;
                    if delta.abs() < 0.0005 {
                        format!("{name} {} < 0,001", if delta > 0. { "↑" } else { "↓" })
                    } else {
                        format!("{name} {delta:+.3}").replace('.', crate::sprache::dezimal())
                    }
                }
                (_, None) => format!("{name} offen"),
                _ => format!("{name} ergänzt"),
            });
        }
    }
    if z.art != alt.art || z.ebene != alt.ebene || z.wand != alt.wand {
        differenzen.push("Zuordnung".into())
    }
    if z.stand != alt.stand {
        differenzen.push("Prüfstand".into())
    }
    if differenzen.is_empty() {
        "–".into()
    } else {
        differenzen.join(", ")
    }
}

fn zeile(
    ui: &mut Ui,
    spalten: &[(&str, f32)],
    inhalt: Option<&[String]>,
    aktiv: bool,
    gerade: bool,
) -> Response {
    let breite = spalten.iter().map(|(_, b)| *b).sum::<f32>();
    let (r, a) = ui.allocate_exact_size(
        vec2(breite, 24.),
        if inhalt.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let p = ui.painter();
    p.rect_filled(
        r,
        0,
        if aktiv {
            SOFT
        } else if a.hovered() && inhalt.is_some() {
            Color32::from_rgb(234, 244, 249)
        } else if inhalt.is_none() || gerade {
            PAPER
        } else {
            WHITE
        },
    );
    if aktiv {
        p.rect_filled(Rect::from_min_size(r.min, vec2(3., r.height())), 0, TEAL);
    }
    if a.has_focus() {
        p.rect_stroke(r, 3, Stroke::new(1.25_f32, TEAL), StrokeKind::Inside);
    }
    let mut x = r.left();
    let mut hilfe = None;
    for (k, (name, w)) in spalten.iter().enumerate() {
        let text = inhalt.map_or_else(|| crate::sprache::t(name), |werte| werte[k].as_str());
        let text = if !matches!(*name, "Geschoss" | "Objekt" | "Wand") {
            crate::sprache::t(text)
        } else {
            text
        };
        let nummer = matches!(
            *name,
            "L / B" | "Höhe" | "Dicke" | "Brüstung" | "Ab A" | "A [m²]"
        );
        let farbe = if aktiv {
            TEAL
        } else if inhalt.is_none() || text == "–" {
            SUB
        } else if text == crate::sprache::t("offen") {
            WARNUNG
        } else {
            INK
        };
        let font = if inhalt.is_none() || k == 0 {
            sem(12.)
        } else {
            FontId::proportional(12.5)
        };
        let g = p.layout_no_wrap(text.into(), font, farbe);
        let feld = Rect::from_min_size(pos2(x + 6., r.top()), vec2(w - 12., r.height()));
        if inhalt.is_none() && a.hover_pos().is_some_and(|p| feld.contains(p)) {
            hilfe = match *name {
                "A [m²]" => Some("Öffnungsfläche · Breite × Höhe in der Zeichnung".into()),
                "L / B" => Some("Länge der Wandachse oder Breite der Öffnung".into()),
                "Ab A" => Some("Abstand zwischen Wandanfang A und erster Laibung".into()),
                _ => None,
            };
        }
        let start = if nummer {
            feld.right() - g.size().x
        } else {
            feld.left()
        };
        let too_long = g.size().x > feld.width();
        let clip = if too_long {
            Rect::from_min_max(feld.min, feld.max - vec2(12., 0.))
        } else {
            feld
        };
        p.with_clip_rect(clip).galley(
            pos2(start.max(feld.left()), r.center().y - g.size().y * 0.5),
            g,
            farbe,
        );
        if too_long {
            p.text(
                feld.right_center(),
                Align2::RIGHT_CENTER,
                "…",
                sem(12.),
                farbe,
            );
            if a.hover_pos().is_some_and(|p| feld.contains(p)) {
                hilfe = Some(format!("{name} · {text}"));
            }
        }
        x += w;
    }
    let a = if let Some(row) = inhalt {
        #[cfg(test)]
        ui.ctx().data_mut(|d| {
            d.insert_temp(Id::new(("Tabelle", &row[0])), r.intersect(ui.clip_rect()))
        });
        access(a, &row.join(" · "), Some(aktiv))
    } else {
        a
    };
    if let Some(t) = hilfe {
        a.on_hover_text(t)
    } else {
        a
    }
}

impl App {
    pub(super) fn tabellenbereich(&mut self, c: &Context, daten: &[Objekt]) {
        if !self.ordnung.tabelle {
            return;
        }
        if self.zweitfenster(c, Fenster::Tabelle, |app, ui| app.tabelle(ui, daten)) {
            return;
        }
        let hoehe = c.available_rect().height();
        let max = (hoehe * 0.54).max(108.);
        let panel = if self.ordnung.tabelle_oben {
            TopBottomPanel::top("modellwerte")
        } else {
            TopBottomPanel::bottom("modellwerte")
        };
        let r = panel
            .resizable(true)
            .default_height(self.ordnung.tabellenhoehe.clamp(106., max))
            .height_range(106.0..=max)
            .frame(weiss(6))
            .show(c, |ui| self.tabelle(ui, daten));
        self.ordnung.tabellenhoehe = r.response.rect.height();
    }
    fn tabelle(&mut self, ui: &mut Ui, daten: &[Objekt]) {
        kompakt(ui);
        ui.spacing_mut().item_spacing = vec2(4., 2.);
        ui.spacing_mut().button_padding = vec2(6., 3.);
        let platz = ui.available_width();
        let basis = self.stand.modell.is_none();
        let einheit = if self.sichtbar().einheit == "m" {
            "m"
        } else {
            "rel."
        };
        let k = self.platz.blatt.ebene;
        let id = self.markierung();
        ui.add_space(3.);
        ui.horizontal(|ui| {
            let nav = &mut self.platz.nav;
            if platz > 365. {
                ui.label(bold(crate::sprache::satz!("Modellwerte · {einheit}"), 13.));
            }
            let filter_an =
                !nav.klasse.is_empty() || nav.nur_ebene || nav.nur_offene || !nav.filter.is_empty();
            ui.menu_button(
                if filter_an {
                    crate::sprache::t("Filter •")
                } else {
                    crate::sprache::t("Alle")
                },
                |ui| {
                    ui.set_min_width(180.);
                    ui.add(
                        TextEdit::singleline(&mut nav.filter)
                            .hint_text(crate::sprache::t("Name oder Kennung"))
                            .desired_width(175.),
                    );
                    ui.checkbox(
                        &mut nav.nur_ebene,
                        crate::sprache::t("Nur aktives Geschoss"),
                    );
                    ui.checkbox(
                        &mut nav.alle_spalten,
                        crate::sprache::t("Alle Spalten anzeigen"),
                    )
                    .on_hover_text(crate::sprache::t("Bei wenig Platz seitlich scrollen"));
                    if !basis {
                        ui.checkbox(
                            &mut nav.nur_offene,
                            crate::sprache::t("Nur offene Prüfungen"),
                        );
                    }
                    ui.separator();
                    ui.selectable_value(
                        &mut nav.klasse,
                        String::new(),
                        crate::sprache::t("Alle Bauteile"),
                    );
                    let arten: BTreeSet<_> = daten.iter().map(|x| &x.art).collect();
                    for art in arten {
                        ui.selectable_value(&mut nav.klasse, art.clone(), art);
                    }
                    if ui
                        .button(crate::sprache::t("Filter zurücksetzen"))
                        .clicked()
                    {
                        nav.klasse.clear();
                        nav.filter.clear();
                        nav.nur_ebene = false;
                        nav.nur_offene = false;
                        nav.sprung_tabelle = true;
                        ui.close_menu();
                    }
                },
            );
            if nav.vergleich.is_none() {
                if ui
                    .button(crate::sprache::t("Stand merken"))
                    .on_hover_text(crate::sprache::t(
                        "Maße und Prüfstand für diese Sitzung zum Vergleich merken",
                    ))
                    .clicked()
                {
                    nav.vergleich =
                        Some(daten.iter().map(|z| (z.schluessel(), z.clone())).collect());
                }
            } else if ui.button(crate::sprache::t("Vergleich aus")).clicked() {
                nav.vergleich = None;
            }
            if platz > 580. {
                let r = ui.add(
                    TextEdit::singleline(&mut nav.filter)
                        .id_salt("modellwertsuche")
                        .hint_text(crate::sprache::t("Bauteil filtern"))
                        .desired_width(127.),
                );
                if r.changed() {
                    nav.sprung_tabelle = true;
                }
                if !nav.filter.is_empty()
                    && ui
                        .small_button("×")
                        .on_hover_text(crate::sprache::t("Filter leeren"))
                        .clicked()
                {
                    nav.filter.clear();
                    nav.sprung_tabelle = true;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .small_button("×")
                    .on_hover_text(crate::sprache::t("Tabelle schließen · Strg+Alt+T"))
                    .clicked()
                {
                    self.ordnung.tabelle = false;
                }
                self.andocktaste(ui, Fenster::Tabelle);
                if ui.available_width() > 111. {
                    ui.label(txt(if basis {
                        crate::sprache::t("PLAN · nur lesen")
                    } else if einheit == "m" {
                        crate::sprache::t("Maße in m")
                    } else {
                        crate::sprache::t("Maßstab offen")
                    }));
                }
            });
        });
        let nav = &mut self.platz.nav;
        let q = nav.filter.trim().to_lowercase();
        let mut zeilen: Vec<_> = daten
            .iter()
            .filter(|z| {
                (nav.klasse.is_empty() || nav.klasse == z.art)
                    && (!nav.nur_ebene || k == z.geschoss)
                    && (!nav.nur_offene || basis || z.stand.is_some_and(|s| s != Status::Geprueft))
                    && z.passt(&q)
            })
            .collect();
        if zeilen.is_empty() {
            ui.label(txt(if daten.is_empty() {
                crate::sprache::t(
                    "Noch keine Bauteile. Zeichne eine Wand oder öffne eine Aufnahme.",
                )
            } else {
                crate::sprache::t("Kein Treffer. Öffne den Filter und prüfe die Auswahl.")
            }));
            return;
        }
        zeilen.sort_by(|a, b| {
            a.geschoss
                .cmp(&b.geschoss)
                .then(a.art.cmp(&b.art))
                .then_with(|| a.sortierung().cmp(&b.sortierung()))
        });
        let pos = zeilen.iter().position(|z| z.ausgewaehlt(id.as_ref()));
        let mut wahl = None;
        let mut pruefen = false;
        if ui.input(|i| i.pointer.any_pressed()) && !ui.rect_contains_pointer(ui.max_rect()) {
            nav.tabelle_fokus = false;
        }
        if (nav.tabelle_fokus || self.ordnung.frei[0])
            && ui.is_enabled()
            && !ui.ctx().wants_keyboard_input()
            && !self.suche.offen
            && self.einrichtung.is_none()
            && self.bestaetigung.is_none()
            && self.pfad.is_none()
            && self.auftrag.is_none()
            && !ui.memory(|m| m.any_popup_open())
        {
            let taste = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
            if taste(Key::ArrowDown) {
                wahl = Some(zeilen[pos.map_or(0, |i| (i + 1).min(zeilen.len() - 1))].schluessel());
            }
            if taste(Key::ArrowUp) {
                wahl = Some(zeilen[pos.unwrap_or(0).saturating_sub(1)].schluessel());
            }
            if let Some(i) = pos {
                if taste(Key::Enter) {
                    wahl = Some(zeilen[i].schluessel());
                    pruefen = true;
                }
            }
        }
        let mut spalten = vec![("Objekt", 72.), ("Geschoss", 73.), ("Bauteil", 77.)];
        if nav.vergleich.is_some() {
            spalten.push(("Änderung", 126.));
        }
        spalten.extend([
            ("L / B", 62.),
            ("Höhe", 57.),
            ("Dicke", 56.),
            ("Brüstung", 73.),
            ("Wand", 56.),
            ("Ab A", 60.),
        ]);
        if einheit == "m" {
            spalten.push(("A [m²]", 65.));
        }
        spalten.push(("Prüfstand", 125.));
        for (name, breite) in &mut spalten {
            let w = ui
                .painter()
                .layout_no_wrap(crate::sprache::t(name).to_owned(), sem(12.), SUB)
                .size()
                .x
                + 14.;
            *breite = f32::max(*breite, w);
        }
        // Im kleinen Fenster bleiben Auswahl und Prüfstand immer zusammen.
        // Der Filter kann alle Spalten in voller Breite einblenden.
        let mut indizes = (0..spalten.len()).collect::<Vec<_>>();
        let volle_breite = spalten.len();
        if !nav.alle_spalten {
            for name in [
                "A [m²]",
                "Dicke",
                "Ab A",
                "Wand",
                "Geschoss",
                "Brüstung",
                "Höhe",
                "L / B",
                "Bauteil",
            ] {
                if spalten.iter().map(|(_, b)| *b).sum::<f32>() + 14. <= platz {
                    break;
                }
                if let Some(ix) = spalten.iter().position(|(t, _)| *t == name) {
                    spalten.remove(ix);
                    indizes.remove(ix);
                }
            }
        }
        let rest = (platz - spalten.iter().map(|(_, b)| *b).sum::<f32>() - 14.).max(0.)
            / spalten.len() as f32;
        for (_, breite) in &mut spalten {
            *breite += rest;
        }
        ui.spacing_mut().item_spacing.y = 0.;
        let mut scroller = ScrollArea::vertical()
            .id_salt("tabellenzeilen")
            .auto_shrink([false, false]);
        if std::mem::take(&mut nav.sprung_tabelle) {
            if let Some(ix) = pos {
                let h = (ui.available_height() - 34.).max(24.);
                scroller = scroller.vertical_scroll_offset(
                    (ix as f32 * 24. + 12. - h / 2.)
                        .clamp(0., (zeilen.len() as f32 * 24. - h).max(0.)),
                );
            }
        }
        ScrollArea::horizontal()
            .id_salt(("tabellenspalten", nav.alle_spalten))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                zeile(ui, &spalten, None, false, false);
                scroller.show_rows(ui, 24., zeilen.len(), |ui, range| {
                    for i in range {
                        let z = zeilen[i];
                        let mut werte = vec![z.id.clone(), z.ebene.clone(), z.art.clone()];
                        if let Some(v) = &nav.vergleich {
                            werte.push(diff(v.get(&z.schluessel()), z));
                        }
                        let passt = |wert| {
                            if z.wand.is_none() {
                                "–".into()
                            } else {
                                zahlwert(wert)
                            }
                        };
                        werte.extend([
                            if z.teil.is_some() && z.breite.is_none() {
                                "–".into()
                            } else {
                                zahlwert(z.breite)
                            },
                            if z.teil.is_some() {
                                "–".into()
                            } else {
                                zahlwert(z.hoehe)
                            },
                            if z.wand.is_some()
                                || (z.teil.is_some()
                                    && !matches!(z.art.as_str(), "Platte" | "Dach"))
                            {
                                "–".into()
                            } else {
                                zahlwert(z.dicke)
                            },
                            passt(z.bruestung),
                            z.wand.clone().unwrap_or_else(|| "–".into()),
                            passt(z.station),
                        ]);
                        if einheit == "m" {
                            werte.push(passt(z.oeffnungsflaeche()));
                        }
                        werte.push(
                            z.stand
                                .map_or(if basis { "PLAN" } else { "–" }, |s| s.text())
                                .into(),
                        );
                        if spalten.len() != volle_breite {
                            werte = indizes
                                .iter()
                                .map(|&ix| std::mem::take(&mut werte[ix]))
                                .collect();
                        }
                        let r = zeile(ui, &spalten, Some(&werte), pos == Some(i), i % 2 == 1);
                        if r.clicked() {
                            nav.tabelle_fokus = true;
                            wahl = Some(z.schluessel());
                            pruefen = r.double_clicked();
                        }
                    }
                });
            });
        if let Some(id) = wahl {
            if self.markieren(&id) && pruefen {
                if basis
                    || matches!(id,super::navigation::Schluessel::Teil(t) if t.messziel().is_none())
                {
                    self.platz.panel = Panel::Eigenschaften
                } else {
                    self.markierung_pruefen()
                }
            }
        }
    }
}
