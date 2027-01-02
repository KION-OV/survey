//! Ansichten oben, Werkzeuge direkt am Modell. In kleinen Fenstern bleiben
//! alle Befehle in den beiden Menüs erreichbar.
use super::*;

fn werkzeugsymbol(ui: &mut Ui, w: Werkzeug, aktiv: bool, erlaubt: bool) -> bool {
    let (r, a) = ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
    let icon = r.center();
    let col = if !erlaubt {
        SUB.gamma_multiply(0.45)
    } else if aktiv {
        TEAL
    } else {
        INK
    };
    if a.hovered() || a.has_focus() || aktiv {
        ui.painter()
            .rect_filled(r, 6, if aktiv { SOFT } else { PAPER });
    }
    let lines: &[(i8, i8, i8, i8)] = match w {
        Werkzeug::Auswahl => &[
            (-7, -8, -4, 7),
            (-7, -8, 8, 0),
            (8, 0, 1, 1),
            (1, 1, 5, 7),
            (5, 7, 3, 8),
            (3, 8, -1, 2),
            (-1, 2, -4, 7),
        ],
        Werkzeug::Wand => &[
            (-8, 8, -8, -7),
            (-8, -7, 8, -7),
            (8, -7, 8, -2),
            (8, -2, -3, -2),
            (-3, -2, -3, 8),
            (-3, 8, -8, 8),
            (-8, 0, -1, -7),
            (-8, 6, -3, 1),
            (0, -2, 5, -7),
        ],
        Werkzeug::Tuer => &[
            (-9, 6, -9, -8),
            (-9, -8, -5, -7),
            (-5, -7, 0, -4),
            (0, -4, 3, 0),
            (3, 0, 4, 6),
            (-10, 6, -6, 6),
            (2, 6, 9, 6),
        ],
        Werkzeug::Fenster => &[
            (-9, -5, -9, 5),
            (9, -5, 9, 5),
            (-9, -3, 9, -3),
            (-9, 3, 9, 3),
            (0, -3, 0, 3),
        ],
        Werkzeug::Mass => &[
            (-10, 0, 10, 0),
            (-7, -5, -7, 6),
            (7, -5, 7, 6),
            (-10, 3, -4, -3),
            (4, 3, 10, -3),
        ],
    };
    for &(x, y, u, v) in lines {
        ui.painter().line_segment(
            [
                icon + vec2(x as f32, y as f32),
                icon + vec2(u as f32, v as f32),
            ],
            Stroke::new(1.5_f32, col),
        );
    }

    let hilfe = if erlaubt {
        format!("{} · {:?}", crate::sprache::t(w.name()), w.key())
    } else {
        "Nur in einem bearbeitbaren Aufmaß verfügbar".into()
    };
    access(a, crate::sprache::t(w.name()), Some(aktiv))
        .on_hover_text(hilfe)
        .clicked()
}

impl App {
    fn werkzeugmenue(&mut self, ui: &mut Ui) {
        let hat_bilder = !self.sichtbar().quellen.is_empty();
        for w in Werkzeug::ALLE {
            if ui
                .selectable_label(
                    w == self.platz.blatt.werkzeug,
                    format!("{}   {:?}", crate::sprache::t(w.name()), w.key()),
                )
                .clicked()
            {
                self.werkzeug(w);
                ui.close_menu();
            }
        }
        ui.separator();
        if self.stand.modell.is_some()
            && self.platz.agent.vorschau(self.modell()).is_none()
            && ui
                .button(crate::sprache::t("Planfoto hinzufügen …"))
                .clicked()
        {
            let before = self.stand.clone();
            if let Some(m) = &mut self.stand.modell {
                match self.platz.belege.blatt(&mut self.platz.blatt, m) {
                    Ok(()) => self.merke(before, "Planfoto hinzufügen"),
                    Err(e) => self.melden(e, true),
                }
            }
            ui.close_menu();
        }
        if ui.button(crate::sprache::t("Einpassen")).clicked() {
            self.platz.blatt.fit();
            ui.close_menu();
        }
        ui.toggle_value(&mut self.platz.blatt.ortho, crate::sprache::t("Orthogonal"));
        ui.toggle_value(&mut self.platz.blatt.fang, crate::sprache::t("Fang"));

        if hat_bilder && ui.button(crate::sprache::t("Original ansehen")).clicked() {
            ui.close_menu();
            self.bildvergleich();
        }
        if ui.button(crate::sprache::t("Fenster prüfen")).clicked() {
            ui.close_menu();
            self.fensterpruefung(true);
        }
        if ui
            .button(crate::sprache::t("Maße und Belege prüfen"))
            .clicked()
        {
            ui.close_menu();
            self.weg(Seite::Pruefung);
        }
        if ui.button(crate::sprache::t("Übergabe an PLAN")).clicked() {
            ui.close_menu();
            self.weg(Seite::Uebergabe);
        }
        if ui
            .button(crate::sprache::t("Aufnahmen und Messläufe"))
            .clicked()
        {
            self.weg(Seite::Arbeit);
            ui.close_menu();
        }
        if self.stand.modell.is_none()
            && ui.button(crate::sprache::t("PLAN-Bauteilliste")).clicked()
        {
            self.ansicht.liste = true;
            ui.close_menu();
        }

        ui.separator();
        self.ansichten_menue(ui);
    }
    fn darstellung(&mut self, ui: &mut Ui, mini: bool) {
        if self.platz.blatt.sicht == Sicht::Hoehen && !self.platz.karte.offen {
            let gruppen = self
                .sichtbar()
                .staffeln
                .iter()
                .map(|s| s.name.clone())
                .collect::<Vec<_>>();
            let b = &mut self.platz.blatt;
            ui.menu_button(
                if mini {
                    crate::sprache::t("Blick")
                } else if b.teil.is_some() {
                    crate::sprache::t("Teilansicht")
                } else {
                    crate::sprache::t("Blickrichtung")
                },
                |ui| {
                    if !gruppen.is_empty() {
                        ui.label(bold("Gebäudeteil anzeigen", 13.));
                        for (wert, titel) in std::iter::once((None, "Gesamtes Gebäude"))
                            .chain(std::iter::once((Some(String::new()), "Hauptteil")))
                            .chain(gruppen.iter().map(|s| (Some(s.clone()), s.as_str())))
                        {
                            if ui.selectable_label(b.teil == wert, titel).clicked() {
                                b.teil = wert;
                                b.wahl(None, None);
                                b.fit();
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                    }
                    for (t, a) in [
                        ("Vorne", 0.),
                        ("Rechts", 90.),
                        ("Hinten", 180.),
                        ("Links", 270.),
                    ] {
                        if ui.button(t).clicked() {
                            b.drehung = f32::to_radians(a);
                            b.fit();
                            ui.close_menu();
                        }
                    }
                    if b.wand.is_some()
                        && ui
                            .button(crate::sprache::t("Flucht der gewählten Wand"))
                            .clicked()
                    {
                        if let Some(w) =
                            b.objekt(self.stand.modell.as_ref().unwrap_or(&self.platz.basis))
                        {
                            b.drehung = -((w.b[1] - w.a[1]).atan2(w.b[0] - w.a[0]) as f32);
                            b.fit();
                            ui.close_menu();
                        }
                    }
                },
            );
        }
        if self.platz.blatt.sicht == Sicht::Raum && !self.platz.karte.offen {
            ui.menu_button(if mini { crate::sprache::t("Ansicht") } else { crate::sprache::t("Darstellung") }, |ui| {
                            let metrisch = self.stand.modell.is_some() && self.sichtbar().einheit=="m";
                            let fach = self.platz.blatt.fachansicht || self.platz.blatt.teilen || self.platz.belege.aktiv;
                            if metrisch {
                                if ui.selectable_label(!fach, crate::sprache::t("3D-Modell · Schnitte und Messen")).clicked() {
                                    self.ansicht_waehlen(Sicht::Raum);
                                    ui.close_menu();
                                }
                                if ui.selectable_label(fach, crate::sprache::t("Fachansicht · Griffe, Kamera und Export")).clicked() {
                                    self.ansicht_waehlen(Sicht::Raum);
                                    self.platz.blatt.fachansicht = true;
                                    ui.close_menu();
                                }
                                ui.separator();
                            }
                            if self.stand.modell.is_some() && ui.selectable_label(self.platz.blatt.prueffarben(),crate::sprache::t("Fensterbefunde")).clicked() {
                                self.fensterpruefung(true);
                                ui.close_menu();
                            }
                            if let Some([a, e]) =
                                self.sichtbar().ausbau.as_ref().and_then(|a| a.blick)
                            {
                                if ui.button(crate::sprache::t("Prüfansicht")).clicked() {
                                    self.ansicht_waehlen(Sicht::Raum);
                                    let b = &mut self.platz.blatt;
                                    b.fachansicht = true;
                                    b.drehung = (a as f32).to_radians();
                                    b.blick = (e as f32).to_radians().clamp(0.03, 1.55);
                                    b.fit();
                                    ui.close_menu();
                                }
                            }
                            if ui.selectable_label(self.platz.blatt.sonne(),crate::sprache::t("Sonne und Schatten …")).clicked(){
                                self.schatten_zeigen(None,false,true);
                                ui.close_menu();
                            }
                            let da=crate::atelier::raum::relief::Umgebung::vorhanden(self.sichtbar());
                            if da || self.platz.blatt.mit_relief(){
                                self.platz.blatt.reliefoptionen(ui,da);
                            }
                            if metrisch && !fach {
                                if ui.button(crate::sprache::t("Perspektive")).clicked() {
                                    self.perspektive_zeigen();
                                    ui.close_menu();
                                }
                                ui.small(crate::sprache::t("PNG und GLB in der Fachansicht speichern."));
                                return;
                            }
                            self.platz.blatt.kameraoptionen(ui);
                            self.platz.blatt.raumoptionen(ui);
                            ui.separator();
                            {
                                if ui.add_enabled(!self.platz.blatt.mit_relief() || self.platz.blatt.sonne(),Button::new(crate::sprache::t("Ansicht als PNG speichern …"))).on_disabled_hover_text(crate::sprache::t("Geodaten dienen nur der Kontrolle. Zuerst Modell ohne Umgebung auswählen.")).clicked() {
                                    self.raumausgabe(false);
                                    ui.close_menu();
                                }
                                if ui
                                    .add_enabled(
                                        self.sichtbar().einheit == "m" && (!self.platz.blatt.mit_relief() || self.platz.blatt.sonne()),
                                        Button::new(if self.platz.blatt.sonne(){crate::sprache::t("Haus und Umgebung als GLB …")}else{crate::sprache::t("3D-Modell als GLB speichern …")}),
                                    )
                                    .on_disabled_hover_text(crate::sprache::t("Metrisches Modell ohne Umgebung auswählen"))
                                    .clicked()
                                {
                                    self.raumausgabe(true);
                                    ui.close_menu();
                                }
                            }
                        });
        }
    }
}

impl App {
    pub(super) fn mehrfachansicht(&mut self, drei: bool) {
        let bereits = if drei {
            self.ordnung.drei
        } else {
            self.platz.blatt.teilen
        };
        self.ansicht_waehlen(Sicht::Grundriss);
        if !bereits {
            if self.platz.belege.aktiv {
                self.platz.belege.zu(&mut self.platz.blatt);
            }
            self.ordnung.drei = drei;
            self.platz.blatt.teilen = !drei;
        }
    }
    fn karte_wechseln(&mut self) {
        if self.sichtbar().ort.is_some() {
            let m = self.sichtbar().clone();
            self.platz.karte.wechseln(&m);
            self.platz.belege.zu(&mut self.platz.blatt);
        } else {
            self.platz.lokal = false;
            self.platz.panel = Panel::Agent;
            self.platz.agent.ort_fokus = true;
            self.melden(
                crate::sprache::t(
                    "Adresse eingeben und unter „Karten und Höhen“ die öffentlichen Daten abrufen.",
                ),
                false,
            );
        }
    }
    fn ansichten_menue(&mut self, ui: &mut Ui) {
        ui.menu_button(crate::sprache::t("Ansichten und Fenster"), |ui| {
            for (s, name) in [
                (Sicht::Grundriss, "Grundriss"),
                (Sicht::Raum, "3D"),
                (Sicht::Schnitt, "Schnitt"),
                (Sicht::Hoehen, "Höhen"),
            ] {
                if ui.button(name).clicked() {
                    self.ansicht_waehlen(s);
                    ui.close_menu();
                }
            }
            if ui
                .selectable_label(
                    self.platz.blatt.teilen,
                    crate::sprache::t("Teilen · Grundriss und Schnitt"),
                )
                .clicked()
            {
                self.mehrfachansicht(false);
                ui.close_menu();
            }
            if ui
                .selectable_label(self.ordnung.drei, crate::sprache::t("Drei Ansichten"))
                .clicked()
            {
                self.mehrfachansicht(true);
                ui.close_menu();
            }
            self.fachansichten(ui);
        });
    }
    fn fachansichten(&mut self, ui: &mut Ui) {
        let platz = ui.ctx().screen_rect().width() - self.menumodus(ui.ctx()).width();
        if ui
            .selectable_label(
                self.ordnung.baum_sichtbar(platz),
                crate::sprache::t("Projektbaum"),
            )
            .clicked()
        {
            self.baum_wechseln(platz);
            ui.close_menu();
        }
        if ui
            .selectable_label(
                self.ordnung.tabelle,
                crate::sprache::t("Tabelle · Modellwerte"),
            )
            .clicked()
        {
            self.tafel_wechseln(false);
            ui.close_menu();
        }
        if self.stand.modell.is_some()
            && ui
                .selectable_label(!self.ordnung.pruefstand_zu, crate::sprache::t("Prüfstand"))
                .clicked()
        {
            self.ordnung.pruefstand_zu = !self.ordnung.pruefstand_zu;
            ui.close_menu();
        }
        if ui
            .selectable_label(self.ordnung.detail, crate::sprache::t("Detail"))
            .clicked()
        {
            self.tafel_wechseln(true);
            ui.close_menu();
        }
        if ui
            .selectable_label(
                !self.detail_allein() && self.platz.panel == Panel::Eigenschaften,
                crate::sprache::t("Eigenschaften"),
            )
            .clicked()
        {
            self.umschalten(Panel::Eigenschaften);
            ui.close_menu();
        }
        if ui
            .selectable_label(
                !self.detail_allein() && self.platz.panel == Panel::Agent,
                crate::sprache::t("Agent"),
            )
            .clicked()
        {
            self.agent_oeffnen();
            ui.close_menu();
        }
        ui.separator();
        if self.stand.modell.is_none() {
            if ui
                .selectable_label(self.ansicht.liste, crate::sprache::t("PLAN-Bauteilliste"))
                .clicked()
            {
                self.ansicht_waehlen(Sicht::Grundriss);
                self.ansicht.liste = true;
                ui.close_menu();
            }
            if ui
                .selectable_label(
                    self.platz.nav.wandansicht,
                    crate::sprache::t("PLAN-Wände und Öffnungen"),
                )
                .clicked()
            {
                self.ansicht_waehlen(Sicht::Grundriss);
                self.platz.nav.wandansicht = true;
                ui.close_menu();
            }
        } else if self.plan.raummodell.vorhanden()
            && ui
                .button(crate::sprache::t("PLAN-Grundlage in 3D"))
                .clicked()
        {
            self.plan_3d();
            ui.close_menu();
        }
        if ui
            .selectable_label(
                self.platz.blatt.sicht == Sicht::Hoehen,
                crate::sprache::t("Höhen"),
            )
            .clicked()
        {
            self.ansicht_waehlen(Sicht::Hoehen);
            ui.close_menu();
        }
        if (self.sichtbar().ort.is_some() || self.stand.modell.is_some())
            && ui
                .selectable_label(
                    self.platz.karte.offen,
                    crate::sprache::t("Lage · Karten und Höhen"),
                )
                .clicked()
        {
            self.karte_wechseln();
            ui.close_menu();
        }
        if !self.sichtbar().quellen.is_empty()
            && ui
                .selectable_label(
                    self.platz.belege.aktiv,
                    crate::sprache::t("Original ansehen"),
                )
                .clicked()
        {
            self.bildvergleich();
            ui.close_menu();
        }
        if self.stand.modell.is_some()
            && ui
                .selectable_label(
                    self.platz.blatt.prueffarben(),
                    crate::sprache::t("Fenster prüfen"),
                )
                .clicked()
        {
            self.fensterpruefung(!self.platz.blatt.prueffarben());
            ui.close_menu();
        }
        if ui
            .selectable_label(
                self.platz.blatt.sonne(),
                crate::sprache::t("Sonne und Schatten"),
            )
            .clicked()
        {
            self.schatten_zeigen(None, false, true);
            ui.close_menu();
        }
        self.darstellung(ui, true);
    }
    pub(super) fn baumfunktionen(&mut self, ui: &mut Ui) {
        let label = |ui: &mut Ui, s: &str| {
            ui.add_space(5.);
            ui.label(bold(s, 11.5).color(QUIET));
        };
        label(ui, "ZEICHNEN");
        for w in Werkzeug::ALLE {
            if ui
                .selectable_label(
                    w == self.platz.blatt.werkzeug,
                    format!("{}   ·   {:?}", crate::sprache::t(w.name()), w.key()),
                )
                .clicked()
            {
                self.werkzeug(w);
                self.platz.nav.mobilbaum = false;
            }
        }
        ui.separator();
        label(ui, "ANSICHTEN");
        for (i, s) in [
            "Fenster prüfen",
            "Sonne und Schatten",
            "Wandansicht teilen",
            "Gesamtmodell in 3D",
            "Höhen",
            "Drei Ansichten",
        ]
        .iter()
        .enumerate()
        {
            if ui.selectable_label(false, *s).clicked() {
                self.platz.nav.mobilbaum = false;
                match i {
                    0 => self.fensterpruefung(!self.platz.blatt.prueffarben()),
                    1 => self.schatten_zeigen(None, false, true),
                    2 => self.mehrfachansicht(false),
                    3 => self.ansicht_waehlen(Sicht::Raum),
                    4 => self.ansicht_waehlen(Sicht::Hoehen),
                    _ => self.mehrfachansicht(true),
                }
            }
        }
        ui.separator();
        label(ui, "AUFMASS");
        for (s, z) in [
            ("Aufnahmen", Seite::Arbeit),
            ("Maße und Belege", Seite::Pruefung),
            ("Übergabe an PLAN", Seite::Uebergabe),
        ] {
            if ui.selectable_label(false, s).clicked() {
                self.platz.nav.mobilbaum = false;
                self.weg(z);
            }
        }
    }
    fn geschossliste(&mut self, ui: &mut Ui, breit: f32) {
        let k = self.platz.blatt.ebene;
        let geschosse: Vec<_> = self
            .sichtbar()
            .ebenen
            .iter()
            .map(|e| e.name.clone())
            .collect();
        let name = geschosse.get(k).map_or("Geschoss", String::as_str);
        ComboBox::from_id_salt("geschoss")
            .width(if breit < 660. { 61. } else { 82. })
            .truncate()
            .selected_text(bold(name, 13.).color(TEAL))
            .show_ui(ui, |ui| {
                ui.set_min_width(148.);
                for (ix, e) in geschosse.iter().enumerate() {
                    if ui.selectable_label(ix == k, e).clicked() {
                        self.geschoss_zeigen(ix);
                        ui.close_menu();
                    }
                }
                if self.stand.modell.is_some() {
                    ui.separator();
                    if ui.button(crate::sprache::t("+ Geschoss")).clicked() {
                        self.neue_ebene();
                        ui.close_menu();
                    }
                }
            })
            .response
            .on_hover_text(crate::sprache::satz!("Geschoss wechseln · {name}"));
    }
    pub(super) fn werkleiste(&mut self, c: &Context, daten: &[navigation::Objekt]) {
        let platz = c.screen_rect().width() - self.menumodus(c).width();
        let titel = daten
            .iter()
            .find(|z| self.aktives_element(z))
            .map(|z| z.titel());
        TopBottomPanel::top("ansichten")
            .exact_height(41.)
            .frame(weiss(9))
            .show(c, |ui| {
                kompakt(ui);
                let breit = ui.available_width();
                ui.spacing_mut().item_spacing.x = 3.;
                ui.horizontal_centered(|ui| {
                    self.geschossliste(ui, breit);
                    let sicht = if self.ansicht.raum {
                        Sicht::Raum
                    } else {
                        self.platz.blatt.sicht
                    };
                    for (s, t) in [
                        (
                            Sicht::Grundriss,
                            if breit < 610. { "Plan" } else { "Grundriss" },
                        ),
                        (Sicht::Raum, "3D"),
                        (Sicht::Schnitt, "Schnitt"),
                    ] {
                        if breit < 465. && s == Sicht::Schnitt {
                            continue;
                        }
                        if taste(
                            ui,
                            t,
                            sicht == s && !self.platz.karte.offen && !self.ansicht.liste,
                        ) {
                            self.ansicht_waehlen(s)
                        }
                    }
                    if breit >= 610.
                        && ui
                            .selectable_label(self.platz.blatt.teilen, crate::sprache::t("Teilen"))
                            .on_hover_text(crate::sprache::t(
                                "Grundriss und Wandansicht nebeneinander",
                            ))
                            .clicked()
                    {
                        self.mehrfachansicht(false);
                    }
                    if breit >= 945.
                        && ui
                            .selectable_label(
                                self.ordnung.drei,
                                crate::sprache::t("Drei Ansichten"),
                            )
                            .on_hover_text(crate::sprache::t(
                                "Grundriss, Schnitt und 3D mit gemeinsamer Auswahl",
                            ))
                            .clicked()
                    {
                        self.mehrfachansicht(true);
                    }
                    if breit >= 848.
                        && ui
                            .selectable_label(
                                self.ordnung.baum_sichtbar(platz),
                                crate::sprache::t("Baum"),
                            )
                            .clicked()
                    {
                        self.baum_wechseln(platz);
                    }
                    if breit >= 772.
                        && ui
                            .selectable_label(self.ordnung.tabelle, crate::sprache::t("Tabelle"))
                            .on_hover_text(crate::sprache::t("Modellwerte · Strg+Alt+T"))
                            .clicked()
                    {
                        self.tafel_wechseln(false);
                    }
                    if breit >= 902.
                        && ui
                            .selectable_label(self.ordnung.detail, crate::sprache::t("Detail"))
                            .on_hover_text(crate::sprache::t("Detail · Strg+Alt+D"))
                            .clicked()
                    {
                        self.tafel_wechseln(true);
                    }
                    if breit >= 665. {
                        ui.menu_button(
                            if ui.available_width() > 319. {
                                crate::sprache::t("Fachansichten")
                            } else {
                                crate::sprache::t("Mehr")
                            },
                            |ui| self.fachansichten(ui),
                        );
                    }
                    if ui.available_width() > 322. && !self.ansicht.raum {
                        self.darstellung(ui, breit < 1090.);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if taste(
                            ui,
                            "Agent",
                            !self.detail_allein() && self.platz.panel == Panel::Agent,
                        ) {
                            self.agent_oeffnen();
                        }
                        if ui.available_width() > 64.
                            && taste(
                                ui,
                                if ui.available_width() > 121. {
                                    "Eigenschaften"
                                } else {
                                    "Daten"
                                },
                                !self.detail_allein() && self.platz.panel == Panel::Eigenschaften,
                            )
                        {
                            self.umschalten(Panel::Eigenschaften);
                        }
                    });
                });
            });
        TopBottomPanel::top("infoleiste")
            .exact_height(42.)
            .frame(weiss(9))
            .show(c, |ui| {
                kompakt(ui);
                ui.horizontal_centered(|ui| {
                    let breit = ui.available_width();
                    let w = self.platz.blatt.werkzeug;
                    let edit = self.stand.modell.is_some()
                        && self.platz.agent.vorschau(self.modell()).is_none();
                    if werkzeugsymbol(ui, w, true, true) {
                        self.werkzeug(Werkzeug::Auswahl);
                    }
                    let auswahl = ui
                        .menu_button(format!("{}     ", crate::sprache::t(w.name())), |ui| {
                            self.werkzeugmenue(ui)
                        })
                        .response
                        .on_hover_text(crate::sprache::t(
                            "Zeichnen, messen und Ansichten wechseln",
                        ));
                    let mitte = auswahl.rect.right_center() - vec2(12., 0.);
                    ui.painter().add(Shape::convex_polygon(
                        vec![
                            mitte + vec2(-4., -2.),
                            mitte + vec2(4., -2.),
                            mitte + vec2(0., 3.),
                        ],
                        SUB,
                        Stroke::NONE,
                    ));
                    if breit >= 638. {
                        ui.separator();
                        for t in Werkzeug::ALLE.into_iter().skip(1) {
                            if werkzeugsymbol(ui, t, t == w, edit || t == Werkzeug::Mass) {
                                self.werkzeug(t);
                            }
                        }
                    }
                    ui.separator();
                    if let Some(titel) = titel {
                        let breite = (ui.available_width() - 98.).clamp(54., 164.);
                        if ui
                            .add_sized(
                                [breite, 28.],
                                Button::new(bold(&titel, 13.).color(TEAL))
                                    .truncate()
                                    .frame(false),
                            )
                            .on_hover_text(crate::sprache::satz!("Eigenschaften von {titel}"))
                            .clicked()
                        {
                            self.panel_zeigen(Panel::Eigenschaften);
                        }
                    }
                    if self.stand.modell.is_none() {
                        if ui.available_width() > 240.
                            && ui
                                .selectable_label(
                                    self.ansicht.liste,
                                    crate::sprache::t("Bauteilliste"),
                                )
                                .clicked()
                        {
                            let liste = !self.ansicht.liste;
                            self.ansicht_waehlen(Sicht::Grundriss);
                            self.ansicht.liste = liste;
                        }
                        if ui.available_width() > 280.
                            && ui.button(crate::sprache::t("Neues Aufmaß")).clicked()
                        {
                            self.anfordern(Aktion::Neu, c);
                        }
                    } else if self.platz.blatt.sicht == Sicht::Hoehen && ui.available_width() > 235.
                    {
                        if ui.button(crate::sprache::t("Höhenversatz")).clicked() {
                            self.platz.blatt.wahl(None, None);
                            self.platz.panel = Panel::Eigenschaften;
                        }
                    } else {
                        if ui.available_width() > 224.
                            && (self.platz.panel != Panel::Eigenschaften
                                || self.markierung().is_none())
                            && ui
                                .button(crate::sprache::t("Maße prüfen"))
                                .on_hover_text(crate::sprache::t(
                                    "Maße und Belege im Messbuch öffnen",
                                ))
                                .clicked()
                        {
                            self.weg(Seite::Pruefung);
                        }
                        if !self.sichtbar().quellen.is_empty()
                            && ui.available_width() > 197.
                            && ui
                                .selectable_label(
                                    self.platz.belege.aktiv,
                                    crate::sprache::t("Original"),
                                )
                                .clicked()
                        {
                            self.bildvergleich();
                        }
                        if ui.available_width() > 244.
                            && ui.button(crate::sprache::t("Aufnahmen")).clicked()
                        {
                            self.weg(Seite::Arbeit);
                        }
                        if ui.available_width() > 249.
                            && ui.button(crate::sprache::t("Übergabe")).clicked()
                        {
                            self.weg(Seite::Uebergabe);
                        }
                    }
                    if self.platz.blatt.sicht == Sicht::Raum
                        && !self.platz.karte.offen
                        && crate::atelier::raum::relief::Umgebung::vorhanden(self.sichtbar())
                        && !self.platz.blatt.prueffarben()
                        && ui.available_width() > 390.
                    {
                        ui.separator();
                        self.platz.blatt.relieftasten(ui);
                        if ui.available_width() > 180.
                            && ui
                                .selectable_label(
                                    self.platz.blatt.sonne(),
                                    crate::sprache::t("Sonne"),
                                )
                                .clicked()
                        {
                            self.schatten_zeigen(None, false, true);
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.ruecktasten(ui)
                    });
                });
            });
    }
    pub(in crate::app) fn ruecktasten(&mut self, ui: &mut Ui) {
        if verlaufstaste(ui, true, !self.wieder.is_empty()) {
            self.rueck(true);
        }
        if verlaufstaste(ui, false, !self.historie.is_empty()) {
            self.rueck(false);
        }
        if ui.available_width() > 150. {
            let text = if self.sichtbar().einheit == "relativ" {
                "Maßstab offen"
            } else if self.stand.modell.is_none() {
                "PLAN · nur lesen"
            } else if self.platz.blatt.prueffarben() {
                "Fensterprüfung"
            } else if self.platz.agent.vorschau(self.modell()).is_some() {
                "Vorschau"
            } else {
                ""
            };
            if !text.is_empty() {
                ui.label(txt(text).color(WARNUNG));
            }
        }
    }
}
