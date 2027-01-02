//! Texte bleiben bis zur Bestätigung im Eingabefeld. Insbesondere darf
//! ein noch leeres Feld weder null setzen noch einen Altwert übernehmen.
use super::*;

fn option(ui: &mut Ui, m: &Modell, ziel: Ziel, start: &mut Option<Ziel>) {
    let mass = ziel.wert(m).map_or_else(
        || crate::sprache::t("offen").into(),
        |w| {
            let v = match w {
                Wert::Ort([x, y]) => format!("{x:.3} / {y:.3}"),
                Wert::Zahl(v) => format!("{v:.3}"),
            };
            format!(
                "{} {}",
                v.replace('.', crate::sprache::dezimal()),
                ziel.einheit(m)
            )
        },
    );
    let text = format!("{} · {mass}", ziel.beschriftung(m));
    if ui.button(text).on_hover_text(ziel.hinweis(m)).clicked() {
        *start = Some(ziel);
        ui.close_menu();
    }
}

impl Griffe {
    pub(super) fn menue(&self, ui: &mut Ui, b: &Blatt, m: &Modell) -> Option<Ziel> {
        if self.blatt.width() < 128. || m.ebenen.get(b.ebene).is_none() {
            return None;
        }
        // Das Menü bleibt auch im niedrigen Dreifachfenster über der Zeichnung.
        let klein = self.blatt.height() < 130.;
        let hoehe = if klein { 26. } else { 28. };
        let rechts = self.blatt.right_top() + vec2(-8., if klein { 2. } else { 7. });
        // Bei kurzen Maßketten können die beiden Richtungsmarken genau
        // unter dem englischen Menütitel liegen. Zuerst den Titel kürzen,
        // erst danach auf eine freie Ecke derselben Zeichnung ausweichen.
        let feld = |titel: &str| {
            let breite = ui
                .painter()
                .layout_no_wrap(titel.into(), TextStyle::Button.resolve(ui.style()), INK)
                .size()
                .x
                + 2. * ui.spacing().button_padding.x
                + 5.;
            Rect::from_min_max(
                rechts - vec2(breite, 0.),
                rechts + vec2(0., hoehe + if klein { 0. } else { 3. }),
            )
        };
        let mut titel = crate::sprache::t("Maße …");
        let mut r = feld(titel);
        if r.intersects(self.masskette) {
            titel = crate::sprache::t("Maße…");
            r = feld(titel);
            if r.intersects(self.masskette) {
                let links = vec2(self.blatt.left() + 8. - r.left(), 0.);
                let unten = vec2(0., self.blatt.bottom() - 3. - r.bottom());
                if let Some(frei) = [links, unten, links + unten]
                    .into_iter()
                    .map(|versatz| r.translate(versatz))
                    .find(|f| {
                        !f.intersects(self.masskette)
                            && self.ziele.iter().all(|z| !f.expand(10.).contains(z.ort))
                    })
                {
                    r = frei;
                }
            }
        }
        let mut leiste = ui.new_child(
            UiBuilder::new()
                .id_salt("masswahl")
                .max_rect(r)
                .layout(Layout::right_to_left(Align::Center)),
        );
        leiste.spacing_mut().interact_size.y = hoehe;
        let mut start = None;
        leiste
            .menu_button(titel, |ui| {
                ui.set_max_width(315.);
                ui.spacing_mut().interact_size.y = 29.;
                ScrollArea::vertical()
                    .max_height((ui.ctx().screen_rect().height() - 230.).clamp(140., 445.))
                    .show(ui, |ui| {
                        ui.label(bold("Maß eingeben", 14.));
                        ui.label(txt("Auch direkt am Griff durch Klicken oder Ziehen"));
                        if let Some((k, w)) = b.wand.and_then(|k| Some((k, m.waende.get(k)?))) {
                            ui.separator();
                            if w.fixiert {
                                ui.label(
                                    txt(crate::sprache::satz!(
                                        "{} und die Öffnungen sind fixiert.",
                                        w.id
                                    ))
                                    .color(WARNUNG),
                                );
                            } else if let Some(j) = b.loch.filter(|&j| j < w.oeffnungen.len()) {
                                for rand in [
                                    Kante::Anfang,
                                    Kante::Ende,
                                    Kante::Breite,
                                    Kante::Station,
                                    Kante::StationB,
                                    Kante::Unterkante,
                                    Kante::Sturz,
                                    Kante::Hoehe,
                                ] {
                                    option(ui, m, Ziel::Oeffnung(k, j, rand), &mut start);
                                }
                            } else {
                                if m.wandfuge(w).is_none() {
                                    option(ui, m, Ziel::Wandhoehe(k), &mut start);
                                }
                                for ziel in
                                    [Ziel::Ecke(k, false), Ziel::Ecke(k, true), Ziel::Laenge(k)]
                                {
                                    option(ui, m, ziel, &mut start);
                                }
                            }
                            if !w.oeffnungen.is_empty() {
                                ui.label(txt(
                                    "Eine Öffnung im Schnitt oder in den Eigenschaften auswählen.",
                                ));
                            }
                        }
                        ui.separator();
                        option(ui, m, Ziel::Fuss(b.ebene), &mut start);
                        option(ui, m, Ziel::Licht(b.ebene), &mut start);
                        if Self::daecher_sichtbar(b, m) {
                            for (i, d) in m.daecher.iter().enumerate() {
                                if b.hoehenfilter(m).is_some_and(|t| t != d.staffel) {
                                    continue;
                                }
                                ui.separator();
                                option(ui, m, Ziel::Traufe(i), &mut start);
                                if d.art != "Flach" {
                                    option(ui, m, Ziel::First(i), &mut start);
                                    option(ui, m, Ziel::Neigung(i), &mut start);
                                }
                            }
                        }
                    });
            })
            .response
            .on_hover_text(crate::sprache::t(
                "Maße exakt eingeben und im Modell prüfen",
            ));
        start
    }
}

impl Aktion {
    pub(super) fn lesen(&self) -> Result<Wert, String> {
        let einheit = self.ziel.einheit(&self.basis);
        let x = eingabe(&self.feld[0], einheit)?;
        Ok(if matches!(self.ziel, Ziel::Ecke(_, _)) {
            Wert::Ort([x, eingabe(&self.feld[1], einheit)?])
        } else {
            Wert::Zahl(x)
        })
    }

    pub(super) fn dialog(&mut self, c: &Context) -> Ende {
        let id = Id::new(("geometriemass", &self.basis.id, self.ziel));
        let anfang = std::mem::take(&mut self.fokus);
        let mut ende = Ende::Weiter;
        let modal = Modal::new(id)
            .area(Modal::default_area(id).anchor(Align2::LEFT_BOTTOM, vec2(14., -42.)))
            .backdrop_color(Color32::from_black_alpha(20))
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1_f32, EDGE))
                    .corner_radius(14)
                    .inner_margin(14),
            )
            .show(c, |ui| {
                ui.set_width((c.screen_rect().width() - 68.).clamp(185., 300.));
                let ziel = self.ziel;
                let einheit = ziel.einheit(&self.basis).to_owned();
                ui.label(bold(ziel.beschriftung(&self.basis), 15.));
                let vorher = ziel.wert(&self.basis).map_or_else(
                    || crate::sprache::t("offen").into(),
                    |w| format!("{} {einheit}", w.text()),
                );
                ui.label(txt(crate::sprache::satz!("Bisher · {vorher}")));
                let erkl = ziel.hinweis(&self.basis);
                ScrollArea::vertical()
                    .id_salt("auswirkung")
                    .max_height(66.)
                    .show(ui, |ui| {
                        ui.label(txt(erkl));
                    });
                let namen: &[&str] = if matches!(ziel, Ziel::Ecke(_, _)) {
                    &["X", "Y"]
                } else {
                    &["Maß"]
                };
                let mut enter = false;
                for (i, name) in namen.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(crate::sprache::t(name));
                        let mut feld = TextEdit::singleline(&mut self.feld[i])
                            .id(id.with(i))
                            .hint_text(crate::sprache::t("offen"))
                            .desired_width((ui.available_width() - 64.).max(60.))
                            .char_limit(64)
                            .show(ui);
                        if anfang && i == 0 {
                            feld.response.request_focus();
                            let bis = text::CCursor::new(self.feld[i].chars().count());
                            feld.state
                                .cursor
                                .set_char_range(Some(text::CCursorRange::two(
                                    text::CCursor::new(0),
                                    bis,
                                )));
                            feld.state.store(c, feld.response.id);
                        }
                        enter |= !anfang
                            && feld.response.lost_focus()
                            && c.input(|i| i.key_pressed(Key::Enter));
                        if !self.feld[i]
                            .trim_end()
                            .to_lowercase()
                            .ends_with(&einheit.to_lowercase())
                        {
                            ui.label(txt(&einheit));
                        }
                    });
                }
                if !anfang || self.feld[0].trim().is_empty() {
                    self.aktualisieren(self.lesen());
                }
                if let Some(e) = &self.fehler {
                    ui.label(txt(crate::sprache::meldung(e)).color(RED));
                } else if self.vorschau.is_some() {
                    if let Some(wert) = self.letzter_wert {
                        ui.label(
                            txt(crate::sprache::satz!(
                                "Vorschau · {} {einheit}",
                                wert.text()
                            ))
                            .color(TEAL),
                        );
                    }
                    ui.label(txt("Maß am Bau prüfen."));
                } else if einheit == "m" {
                    ui.label(txt("m, cm oder mm · Komma oder Punkt"));
                }
                ui.horizontal_wrapped(|ui| {
                    let bereit = self.vorschau.is_some();
                    let ok = ui.add_enabled(
                        bereit,
                        Button::new(RichText::new(crate::sprache::t("Übernehmen")).color(WHITE))
                            .fill(INK),
                    );
                    if bereit && (ok.clicked() || enter) {
                        ende = Ende::Uebernehmen;
                    } else if enter {
                        ui.memory_mut(|mem| mem.request_focus(id.with(0usize)));
                    }
                    if ui.button(crate::sprache::t("Abbrechen")).clicked() {
                        ende = Ende::Abbruch;
                    }
                });
            });
        if modal.should_close() {
            Ende::Abbruch
        } else {
            ende
        }
    }
}
