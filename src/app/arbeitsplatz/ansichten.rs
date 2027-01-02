//! Grundriss, Wandansicht und Körpermodell teilen die fachliche Auswahl.
//! Grundriss und Schnitt besitzen unabhängige Ausschnitte und Griffe.
use super::{navigation::Objekt, zweitfenster::Fenster, *};

fn trennen(ui: &mut Ui, r: Rect, senkrecht: bool, anteil: &mut f32) -> (Rect, Rect) {
    let (a, b) = if senkrecht {
        (r.left(), r.right())
    } else {
        (r.top(), r.bottom())
    };
    let platz = (b - a).max(1.);
    let rand = ((if senkrecht { 174. } else { 124. }) / platz).min(0.47);
    let stelle = |wert: f32| a + platz * wert.clamp(rand, 1. - rand);
    let spalt = |x: f32| {
        if senkrecht {
            Rect::from_min_max(pos2(x - 4., r.top()), pos2(x + 4., r.bottom()))
        } else {
            Rect::from_min_max(pos2(r.left(), x - 4.), pos2(r.right(), x + 4.))
        }
    };
    let hit = ui
        .interact(
            spalt(stelle(*anteil)),
            ui.id().with(("Trennung", senkrecht)),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(if senkrecht {
            CursorIcon::ResizeHorizontal
        } else {
            CursorIcon::ResizeVertical
        });
    if hit.double_clicked() {
        *anteil = 0.5
    } else if let Some(q) = hit.interact_pointer_pos().filter(|_| hit.dragged()) {
        *anteil = (((if senkrecht { q.x } else { q.y }) - a) / platz).clamp(rand, 1. - rand);
    }
    let f = spalt(stelle(*anteil));
    let p = ui.painter();
    p.rect_filled(f, 0, EDGE);
    p.rect_filled(
        Rect::from_center_size(
            f.center(),
            if senkrecht {
                vec2(3., 35.)
            } else {
                vec2(35., 3.)
            },
        ),
        2,
        if hit.hovered() || hit.dragged() {
            TEAL
        } else {
            SUB
        },
    );
    let (mut links, mut rechts) = (r, r);
    if senkrecht {
        links.max.x = f.left();
        rechts.min.x = f.right();
    } else {
        links.max.y = f.top();
        rechts.min.y = f.bottom();
    }
    (links, rechts)
}

impl App {
    pub(super) fn planzeichnung(&self) -> bool {
        self.stand.modell.is_none()
            && !self.platz.nav.wandansicht
            && !self.platz.karte.offen
            && self.platz.blatt.sicht == Sicht::Grundriss
            && !self.platz.belege.aktiv
    }
    fn planbild(&mut self, ui: &mut Ui, raum: bool) {
        let vorher = self.ansicht.raum;
        self.ansicht.raum = raum;
        self.ansicht.zeichnen(ui, &mut self.plan, &mut self.wahl);
        self.ansicht.raum = vorher;
        self.planwahl_ins_blatt();
    }
    fn hauptbild(&mut self, ui: &mut Ui, m: &mut Modell, edit: bool) {
        if self.ansicht.raum || self.ansicht.liste || self.planzeichnung() {
            self.planbild(ui, self.ansicht.raum);
            return;
        }
        let b = &mut self.platz.blatt;
        if b.sicht == Sicht::Raum
            && !b.fachansicht
            && !b.teilen
            && !self.platz.belege.aktiv
            && self.stand.modell.is_some()
            && m.einheit == "m"
        {
            crate::atelier::raum::gemeinsam::Aufmass::zeigen(ui, b, m);
        } else {
            self.platz
                .belege
                .flaeche(ui, b, m, edit, self.dateiname.as_deref());
        }
        self.blattwahl_in_plan();
    }
    fn schnittbild(&mut self, ui: &mut Ui, m: &mut Modell, edit: bool) {
        let b = &self.platz.blatt;
        let s = &mut self.platz.schnitt;
        if s.sicht != Sicht::Schnitt {
            s.ansicht(Sicht::Schnitt);
        }
        if s.ebene != b.ebene {
            s.ebene(b.ebene);
        }
        if (s.wand, s.loch) != (b.wand, b.loch) {
            if s.wand != b.wand {
                s.fit();
            }
            s.wahl(b.wand, b.loch);
        }
        s.fang = b.fang;
        s.raster = b.raster;
        s.ortho = b.ortho;
        s.show(ui, m, edit && b.werkzeug == Werkzeug::Auswahl);
        if (s.wand, s.loch) != (b.wand, b.loch) {
            self.platz.blatt.wahl(s.wand, s.loch);
            self.blattwahl_in_plan();
        }
        if std::mem::take(&mut self.platz.schnitt.eigenschaften) {
            self.platz.panel = Panel::Eigenschaften;
        }
    }
    fn drittbild(&mut self, ui: &mut Ui, m: &mut Modell) {
        if self.stand.modell.is_none() && self.plan.raummodell.vorhanden() {
            self.planbild(ui, true);
        } else if self.stand.modell.is_some() && m.einheit == "m" {
            crate::atelier::raum::gemeinsam::Aufmass::zeigen(ui, &mut self.platz.blatt, m);
        } else {
            ui.label(txt(
                "Für das gemeinsame 3D-Modell fehlt eine metrische Grundlage.",
            ));
            if ui.button(crate::sprache::t("Fachansicht öffnen")).clicked() {
                self.ansicht_waehlen(Sicht::Raum);
            }
        }
    }
    pub(super) fn modellflaeche(&mut self, ui: &mut Ui, m: &mut Modell, edit: bool) {
        if self.platz.karte.offen {
            ScrollArea::vertical()
                .id_salt("kartendienst")
                .show(ui, |ui| {
                    self.platz.karte.zeigen(ui, m, &mut self.platz.blatt, edit);
                });
            return;
        }
        let teilen = self.platz.blatt.teilen;
        let drei = self.ordnung.drei && self.platz.blatt.sicht == Sicht::Grundriss;
        if !(teilen || drei) || self.platz.belege.aktiv || self.ansicht.liste || self.ansicht.raum {
            self.hauptbild(ui, m, edit);
            return;
        }
        let flaeche = ui.available_rect_before_wrap();
        if flaeche.width() < 340. || drei && (flaeche.width() < 464. || flaeche.height() < 255.) {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt("Für geteilte Ansichten mehr Platz schaffen."));
                if self.platz.panel != Panel::Zu
                    && ui
                        .small_button(crate::sprache::t("Seitenleiste schließen"))
                        .clicked()
                {
                    self.platz.panel = Panel::Zu;
                }
                if self.ordnung.tabelle
                    && ui
                        .small_button(crate::sprache::t("Tabelle schließen"))
                        .clicked()
                {
                    self.ordnung.tabelle = false;
                }
                if ui
                    .small_button(crate::sprache::t("Einzelansicht"))
                    .clicked()
                {
                    self.ansicht_waehlen(Sicht::Grundriss);
                }
            });
            let war_geteilt = std::mem::take(&mut self.platz.blatt.teilen);
            self.hauptbild(ui, m, edit);
            self.platz.blatt.teilen = war_geteilt;
            return;
        }
        let (mut haupt, mut neben) = trennen(ui, flaeche, true, &mut self.ordnung.trennung_x);
        if self.ordnung.zusatz_links {
            std::mem::swap(&mut haupt, &mut neben);
        }
        let mut schnitt = neben;
        if drei {
            (haupt, schnitt) = trennen(ui, haupt, false, &mut self.ordnung.trennung_y);
        }
        if self.ordnung.getauscht {
            std::mem::swap(&mut haupt, &mut schnitt);
        }
        let mut gross = None;
        let mut fenster = vec![(Sicht::Grundriss, haupt), (Sicht::Schnitt, schnitt)];
        if drei {
            fenster.push((Sicht::Raum, neben));
        }
        let mut schliessen = false;
        for (sicht, rect) in fenster {
            let mut teil = ui.new_child(
                UiBuilder::new()
                    .id_salt(("Ausschnitt", sicht as u8))
                    .max_rect(rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            teil.set_clip_rect(rect.intersect(ui.clip_rect()));
            teil.spacing_mut().item_spacing = vec2(5., 0.);
            let ui = &mut teil;
            ui.painter().rect_filled(
                Rect::from_min_size(rect.min, vec2(rect.width(), 30.)),
                0,
                WHITE,
            );
            ui.horizontal(|ui| {
                ui.set_height(30.);
                ui.add_space(4.);
                ui.label(
                    bold(
                        match sicht {
                            Sicht::Grundriss => crate::sprache::t("Grundriss"),
                            Sicht::Schnitt => crate::sprache::t("Schnitt"),
                            _ => "3D",
                        },
                        13.,
                    )
                    .color(if sicht == Sicht::Grundriss { TEAL } else { INK }),
                );
                if ui
                    .small_button(crate::sprache::t("Fit"))
                    .on_hover_text(crate::sprache::t("Ansicht einpassen"))
                    .clicked()
                {
                    match sicht {
                        Sicht::Grundriss => {
                            self.platz.blatt.fit();
                            self.ansicht.zoom = 1.;
                            self.ansicht.verschiebung = Vec2::ZERO;
                        }
                        Sicht::Schnitt => self.platz.schnitt.fit(),
                        _ => {
                            self.platz.blatt.gemeinsam.einpassen();
                            self.ansicht.fenster.verwerfen();
                        }
                    }
                }
                if ui
                    .small_button(if rect.width() > 217. {
                        crate::sprache::t("Maximieren")
                    } else {
                        "↗"
                    })
                    .on_hover_text(crate::sprache::t("Als Einzelansicht öffnen"))
                    .clicked()
                {
                    gross = Some(sicht);
                }
                if sicht != Sicht::Grundriss
                    && ui.available_width() > 24.
                    && ui
                        .small_button("×")
                        .on_hover_text(crate::sprache::t("Teilung schließen"))
                        .clicked()
                {
                    schliessen = true;
                }
            });
            let rest = ui.available_rect_before_wrap();
            ui.set_clip_rect(ui.clip_rect().intersect(rest));
            match sicht {
                Sicht::Grundriss => {
                    self.platz.blatt.teilen = false;
                    self.hauptbild(ui, m, edit);
                    self.platz.blatt.teilen = teilen;
                }
                Sicht::Schnitt => self.schnittbild(ui, m, edit),
                _ => self.drittbild(ui, m),
            }
        }
        if schliessen {
            self.ansicht_waehlen(Sicht::Grundriss);
        }
        if let Some(s) = gross {
            self.ansicht_waehlen(s);
        }
    }
    pub(super) fn plan_eigenschaften(&mut self, ui: &mut Ui, daten: &[Objekt]) {
        let Some(z) = daten.iter().find(|z| Some(&z.id) == self.wahl.as_ref()) else {
            ui.label(title(&self.plan.name, 17.));
            ui.label(txt("PLAN-Grundlage · nur lesen"));
            ui.label(crate::sprache::t(
                "Ein Bauteil im Grundriss, im Projektbaum oder in der Tabelle wählen.",
            ));
            if ui.button(crate::sprache::t("Tabelle öffnen")).clicked() {
                self.ordnung.tabelle = true;
            }
            return;
        };

        ui.label(txt(crate::sprache::satz!("{} · PLAN · nur lesen", z.ebene)));
        gruppe(ui, "ABMESSUNGEN");
        if z.art != "Decke" {
            wert(
                ui,
                if z.wand.is_some() { "Breite" } else { "Länge" },
                z.breite,
                "m",
            );
        }
        wert(ui, "Höhe", z.hoehe, "m");
        if z.wand.is_some() {
            wert(ui, "Brüstung", z.bruestung, "m");
        } else {
            wert(ui, "Dicke", z.dicke, "m");
        }
        if let Some(host) = &z.wand {
            gruppe(ui, "LAGE");
            wert(ui, "Abstand ab A", z.station, "m");
            if ui.link(crate::sprache::satz!("Wand {host}")).clicked() {
                self.objekt_zeigen(host);
            }
        }
        ui.separator();
        ui.label(txt(crate::sprache::satz!(
            "Modellstand · {}",
            self.plan.bezug.revision
        )));
        if z.art == "Fenster"
            && self
                .stand
                .fach
                .survey
                .plan_nachmessung(ui, &self.plan, &z.id, &mut self.mobil)
        {
            self.weg(Seite::Arbeit);
        }
        if ui.button(crate::sprache::t("Aufnahmen zuordnen")).clicked() {
            self.weg(Seite::Arbeit);
        }
        if ui.button(crate::sprache::t("Übergabe prüfen")).clicked() {
            self.weg(Seite::Uebergabe);
        }
    }
    pub(super) fn detailbereich(&mut self, c: &Context, daten: &[Objekt]) {
        if !self.ordnung.detail {
            return;
        }
        if self.zweitfenster(c, Fenster::Detail, |app, ui| {
            ui.horizontal(|ui| {
                ui.label(bold("Detail", 14.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    app.andocktaste(ui, Fenster::Detail)
                });
            });
            ui.separator();
            ScrollArea::vertical()
                .id_salt("detailzweites")
                .show(ui, |ui| app.detailinhalt(ui, daten));
        }) {
            return;
        }
        let max = (c.available_rect().width() - 324.).clamp(209., 426.);
        let groesse = SidePanel::right("detail")
            .default_width(self.ordnung.detailbreite.clamp(209., max))
            .width_range(209.0..=max)
            .frame(weiss(10))
            .show(c, |ui| {
                kompakt(ui);
                ui.add_space(10.);
                ui.horizontal(|ui| {
                    ui.label(bold("Detail", 14.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .small_button("×")
                            .on_hover_text(crate::sprache::t("Detail schließen"))
                            .clicked()
                        {
                            self.ordnung.detail = false;
                        }
                        self.andocktaste(ui, Fenster::Detail);
                    });
                });
                ScrollArea::vertical()
                    .id_salt("detail-scroll")
                    .show(ui, |ui| self.detailinhalt(ui, daten));
            });
        if max > 245. {
            self.ordnung.detailbreite = groesse.response.rect.width();
        }
    }
    fn detailinhalt(&mut self, ui: &mut Ui, daten: &[Objekt]) {
        let Some(z) = daten.iter().find(|z| self.aktives_element(z)) else {
            ui.label(txt(
                "Bauteil im Modell, im Baum oder in der Tabelle wählen.",
            ));
            return;
        };
        ui.label(bold(z.titel(), 15.));
        ui.label(txt(&z.ebene));
        let m = self.sichtbar();
        if let Some(t) = z.teil {
            super::bestand::beschreibung(ui, m, t);
        } else {
            let einheit = if m.einheit == "m" { "m" } else { "rel." };
            if let Some(w) = self.platz.blatt.objekt(m) {
                if let Some(ix) = wanddetail(ui, m.wandhoehe(w), w, &z.id) {
                    let id = w.oeffnungen[ix].id.clone();
                    self.objekt_zeigen(&id);
                    return;
                }
            }
            wert(
                ui,
                if z.wand.is_some() { "Breite" } else { "Länge" },
                z.breite,
                einheit,
            );
            wert(ui, "Höhe", z.hoehe, einheit);
            if z.wand.is_some() {
                wert(ui, "Brüstung", z.bruestung, einheit);
                wert(
                    ui,
                    "Sturz",
                    z.bruestung.zip(z.hoehe).map(|(a, b)| a + b),
                    einheit,
                );
                wert(ui, "Ab A", z.station, einheit);
                let ab_b = self.platz.blatt.objekt(m).and_then(|w| {
                    w.oeffnungen
                        .iter()
                        .find(|o| o.id == z.id)?
                        .masskette(w.laenge())
                });
                wert(ui, "Ab B", ab_b.map(|[_, _, b]| b), einheit);
                if einheit == "m" {
                    wert(ui, "Öffnungsfläche", z.oeffnungsflaeche(), "m²");
                }
            } else {
                wert(ui, "Dicke", z.dicke, einheit);
            }
        }
        if let Some(stand) = z.stand {
            ui.separator();
            ui.label(bold(stand.text(), 13.).color(super::super::pruefung::farbe(stand)));
            ui.label(txt(stand.schritt()));
            if self.platz.agent.vorschau(self.modell()).is_none()
                && ui.button(crate::sprache::t("Im Messbuch prüfen")).clicked()
            {
                self.markierung_pruefen();
            }
        } else if self.stand.modell.is_none() {
            ui.label(txt("PLAN · nur lesen"));
        }
    }
}

fn wert(ui: &mut Ui, name: &str, v: Option<f64>, einheit: &str) {
    ui.horizontal(|ui| {
        ui.label(txt(name));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(n) = v {
                ui.label(bold(format!("{} {einheit}", zahl(n, 3)), 13.));
            } else {
                ui.label(bold("offen", 13.).color(WARNUNG));
            }
        });
    });
}

pub(super) fn wanddetail(
    ui: &mut Ui,
    hoehe: Option<f64>,
    w: &crate::atelier::Wand,
    id: &str,
) -> Option<usize> {
    let Some(h) = hoehe.filter(|x| *x > 0.) else {
        ui.label(txt("Ansicht offen · Wandhöhe fehlt").color(WARNUNG));
        return None;
    };
    let l = w.laenge();
    if l <= 0. {
        return None;
    }
    let y = (ui.available_width() * h as f32 / l as f32 + 40.).clamp(76., 153.);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), y), Sense::hover());
    let p = ui.painter_at(r);
    let mass = ((r.width() - 16.) / l as f32).min((r.height() - 37.) / h as f32);
    let wand = Rect::from_center_size(r.center(), vec2(l as f32, h as f32) * mass);
    p.rect(
        wand,
        0,
        Color32::from_rgb(227, 235, 240),
        Stroke::new(1.3_f32, INK),
        StrokeKind::Inside,
    );
    p.text(
        wand.left_bottom() + vec2(0., 2.),
        Align2::LEFT_TOP,
        "A",
        sem(12.),
        SUB,
    );
    p.text(
        wand.right_bottom() + vec2(0., 2.),
        Align2::RIGHT_TOP,
        "B",
        sem(12.),
        SUB,
    );
    let mut auswahl = None;
    for (i, o) in w.oeffnungen.iter().enumerate() {
        let aktiv = o.id == id;
        let links = wand.left() + o.ab as f32 * mass;
        let rechts = links + o.breite as f32 * mass;
        let feld = o.bruestung.zip(o.hoehe).map(|(br, hoehe)| {
            let unten = wand.bottom() - br as f32 * mass;
            Rect::from_min_max(
                pos2(links, unten - hoehe as f32 * mass),
                pos2(rechts, unten),
            )
        });
        let bereich = feld
            .unwrap_or_else(|| {
                Rect::from_min_max(pos2(links, wand.top()), pos2(rechts, wand.bottom()))
            })
            .intersect(r);
        let mut hover = false;
        if bereich.is_positive() {
            let aktion = ui.interact(
                bereich,
                ui.id().with(("wanddetail", &w.id, &o.id)),
                Sense::click(),
            );
            let name = format!("{} {} · in {}", o.art, o.id, w.id);
            hover = aktion.hovered() || aktion.has_focus();
            #[cfg(test)]
            ui.ctx().data_mut(|d| {
                d.insert_temp(
                    Id::new(("Wanddetail", &o.id)),
                    bereich.intersect(ui.clip_rect()),
                )
            });
            if access(aktion, &name, Some(aktiv))
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(if feld.is_some() {
                    name
                } else {
                    crate::sprache::satz!("{name} · Höhe oder Brüstung offen")
                })
                .clicked()
            {
                auswahl = Some(i);
            }
        }
        let col = if aktiv || hover { TEAL } else { SUB };
        if let Some(feld) = feld {
            p.rect(
                feld,
                0,
                if aktiv || hover { SOFT } else { WHITE },
                Stroke::new(if aktiv || hover { 2_f32 } else { 1_f32 }, col),
                StrokeKind::Inside,
            );
        } else {
            p.text(
                pos2((links + rechts) / 2., wand.center().y),
                Align2::CENTER_CENTER,
                "?",
                sem(13.),
                WARNUNG,
            );
        }
        if aktiv {
            p.text(
                pos2((links + rechts) / 2., wand.top() - 2.),
                Align2::CENTER_BOTTOM,
                id,
                sem(12.),
                TEAL,
            );
        }
    }
    auswahl
}
