//! Gemeinsamer Rahmen für Modell und Fachbereiche. Die Anordnung ist
//! unabhängig vom Entwurf und enthält weder Projektpfade noch Messdaten.
use super::*;

impl App {
    fn sprachwahl(&mut self, ui: &mut Ui) {
        use crate::sprache::{aktiv, Sprache};
        for (code, wort) in [
            (Sprache::De, "Deutsch"),
            (Sprache::It, "Italiano"),
            (Sprache::En, "English"),
        ] {
            if ui.selectable_label(aktiv() == code, wort).clicked() {
                code.aktivieren();
                if !cfg!(test)
                    && self.capture.is_none()
                    && lokal("sprache.json", &code.code()).is_err()
                {
                    self.melden(
                        crate::sprache::t("Sprache nur für dieses Fenster geändert."),
                        true,
                    );
                }
                ui.close_menu();
                ui.ctx().request_repaint();
            }
        }
    }
    fn dateimenue(&mut self, ui: &mut Ui, c: &Context) {
        ui.menu_button(crate::sprache::t("Datei"), |ui| {
            ui.menu_button("Sprache · Lingua · Language", |ui| {
                self.sprachwahl(ui);
            });
            if ui.button(crate::sprache::t("Projekt starten")).clicked() {
                self.weg(Seite::Start);
                ui.close_menu();
            }
            if ui.button(crate::sprache::t("Rechenwerkzeuge …")).clicked() {
                self.rechenwerkzeuge_einrichten();
                ui.close_menu();
            }
            if ui
                .button(crate::sprache::t("KI einrichten …"))
                .on_hover_text(self.ki.empfaenger())
                .clicked()
            {
                self.ki_oeffnen = true;
                ui.close_menu();
            }
            ui.separator();
            for (s, a) in [
                ("Neues Aufmaß     Strg+N", Aktion::Neu),
                ("Öffnen …     Strg+O", Aktion::Oeffnen(Datei::Plan)),
                ("Kopie speichern unter …", Aktion::Oeffnen(Datei::Speichern)),
                ("Atelierhaus · Aufmaßbeispiel", Aktion::Atelierhaus),
                ("Campus Lindenhof · PLAN-Beispiel", Aktion::Beispiel),
            ] {
                if ui.button(crate::sprache::t(s)).clicked() {
                    ui.close_menu();
                    self.anfordern(a, c)
                }
            }
            if self.stand.modell.is_some() {
                ui.separator();
                if ui
                    .button(crate::sprache::t("Mit anderem Aufmaß vergleichen …"))
                    .clicked()
                {
                    ui.close_menu();
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter(crate::sprache::t("SURVEY-Entwurf"), &["json"])
                        .pick_file()
                    {
                        match entwurf::eigen(&path) {
                            Ok(Some((_, s))) if s.modell.is_some() => {
                                self.vergleichen(s.modell.unwrap())
                            }
                            Err(e) => self.melden(e, true),
                            _ => self.melden(
                                crate::sprache::t(
                                    "Zum Vergleich ein eigenständiges Aufmaß wählen.",
                                ),
                                true,
                            ),
                        }
                    }
                }
                if ui
                    .button(crate::sprache::t("Prüfbericht speichern …"))
                    .clicked()
                {
                    ui.close_menu();
                    if let (Some(m), Some(path)) = (
                        &self.stand.modell,
                        rfd::FileDialog::new()
                            .add_filter(crate::sprache::t("Prüfbericht"), &["json"])
                            .set_file_name("Prüfbericht.json")
                            .save_file(),
                    ) {
                        match self.stand.fach.survey.bericht_schreiben(m, &path) {
                            Ok(_) => self.melden(
                                crate::sprache::t("Prüfbericht zum aktuellen Entwurf gespeichert."),
                                false,
                            ),
                            Err(e) => self.melden(e, true),
                        }
                    }
                }
            }
        });
    }
}

const BEREICHE: [(Seite, &str, &str, usize); 4] = [
    (Seite::Modell, "modell", "Modell", 4),
    (Seite::Arbeit, ID, BEREICH, SYMBOL),
    (Seite::Pruefung, "messbuch", "Messbuch", 6),
    (Seite::Uebergabe, "uebergabe", "Übergabe", 7),
];
const PROJEKT: (Seite, &str, &str, usize) = (Seite::Projekt, "projekt", "Projektstand", 2);
const VERLAUF: (Seite, &str, &str, usize) = (Seite::Verlauf, "verlauf", "Verlauf", 13);
const HILFE: (Seite, &str, &str, usize) = (Seite::Hilfe, "hilfe", "Hilfe", 16);

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(default)]
pub(super) struct Anordnung {
    pub baum: Option<bool>,
    pub tabelle: bool,
    pub pruefstand_zu: bool,
    pub frei: [bool; 2],
    pub zweitgroesse: [[f32; 2]; 2],
    pub detail: bool,
    pub tabelle_oben: bool,
    pub eigenschaften_links: bool,
    pub zusatz_links: bool,
    pub getauscht: bool,
    pub drei: bool,
    pub geteilt: bool,
    pub kontext_zu: bool,
    pub navigation: Menu,
    pub baumbreite: f32,
    pub kontextbreite: f32,
    pub detailbreite: f32,
    pub tabellenhoehe: f32,
    pub trennung_x: f32,
    pub trennung_y: f32,
    pins: [bool; 4],
}
impl Default for Anordnung {
    fn default() -> Self {
        Self {
            baum: None,
            tabelle: false,
            pruefstand_zu: false,
            frei: [false; 2],
            zweitgroesse: [[984., 420.], [356., 550.]],
            detail: false,
            tabelle_oben: false,
            eigenschaften_links: false,
            zusatz_links: false,
            getauscht: false,
            drei: false,
            geteilt: false,
            kontext_zu: false,
            navigation: Menu::Auto,
            baumbreite: 212.,
            kontextbreite: 340.,
            detailbreite: 245.,
            tabellenhoehe: 190.,
            trennung_x: 0.54,
            trennung_y: 0.5,
            pins: [true; 4],
        }
    }
}
impl Anordnung {
    pub(super) fn lesen(erlaubt: bool) -> Option<Self> {
        if !erlaubt {
            return None;
        }
        let pfad = einstellung()?.with_file_name("anordnung.json");
        serde_json::from_slice(&std::fs::read(pfad).ok()?).ok()
    }
    pub(super) fn baum_sichtbar(&self, platz: f32) -> bool {
        self.baum.unwrap_or(platz >= 990.) && platz >= 915.
    }
}
fn lokal(name: &str, wert: &impl serde::Serialize) -> std::io::Result<()> {
    let pfad = einstellung()
        .ok_or_else(|| std::io::Error::other("Kein Einstellungsordner"))?
        .with_file_name(name);
    if let Some(dir) = pfad.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(pfad, serde_json::to_vec(wert)?)
}
impl App {
    pub(super) fn anordnung_merken(&mut self) {
        self.ordnung.geteilt = self.platz.blatt.teilen && !self.ordnung.drei;
        self.ordnung.kontext_zu = self.platz.panel == Panel::Zu;
        self.ordnung.navigation = self.menu;
        self.gemerkt = Some(self.ordnung.clone());
        if cfg!(test) || self.capture.is_some() {
            self.melden(
                crate::sprache::t("Anordnung für diese Sitzung gemerkt."),
                false,
            )
        } else if let Err(e) = lokal("anordnung.json", &self.ordnung) {
            self.melden(
                crate::sprache::satz!("Anordnung nur für diese Sitzung gemerkt. {e}"),
                true,
            )
        } else {
            self.melden(crate::sprache::t("Anordnung lokal gespeichert."), false)
        }
    }
    pub(super) fn raumtasten(&mut self, c: &Context) {
        let kombiniert = |k| c.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::ALT, k));
        for ((seite, ..), key) in
            BEREICHE
                .into_iter()
                .zip([Key::Num1, Key::Num2, Key::Num3, Key::Num4])
        {
            if kombiniert(key) {
                self.weg(seite);
                return;
            }
        }
        if kombiniert(Key::T) {
            self.tafel_wechseln(false);
        }
        if kombiniert(Key::D) {
            self.tafel_wechseln(true);
        }
        if c.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowLeft)) {
            if self.seite == Seite::Modell {
                self.vorheriges_objekt();
            } else {
                self.weg(self.letzte);
            }
        }
    }
    pub(super) fn tafel_wechseln(&mut self, detail: bool) {
        let von_aussen = self.seite != Seite::Modell;
        self.weg(Seite::Modell);
        let an = if detail {
            &mut self.ordnung.detail
        } else {
            &mut self.ordnung.tabelle
        };
        *an = von_aussen || !*an;
    }
    fn bereiche(&mut self, ui: &mut Ui, c: &Context) {
        let platz = c.screen_rect().width() - self.menumodus(c).width();
        ui.menu_button(crate::sprache::t("Bereiche"), |ui| {
            ui.set_min_width(215.);
            ui.label(bold("Bereich öffnen", 13.));
            for (ix, (z, _, titel, _)) in BEREICHE
                .into_iter()
                .chain([PROJEKT, VERLAUF, HILFE])
                .enumerate()
            {
                let titel = crate::sprache::t(titel);
                let name = if ix < 4 {
                    crate::sprache::satz!("{titel}     Strg+Alt+{}", ix + 1)
                } else {
                    titel.to_owned()
                };
                if ui.selectable_label(z == self.seite, name).clicked() {
                    self.weg(z);
                    ui.close_menu();
                }
            }
            ui.separator();
            ui.menu_button(crate::sprache::t("Im Kopf anheften"), |ui| {
                ui.label(txt("Sichtbar, sobald der Platz reicht."));
                for ((_, _, s, _), pin) in BEREICHE.into_iter().zip(&mut self.ordnung.pins) {
                    ui.checkbox(pin, crate::sprache::t(s));
                }
            });
            let baum = self.ordnung.baum_sichtbar(platz);
            if ui
                .button(if baum {
                    crate::sprache::t("Projektbaum ausblenden")
                } else {
                    crate::sprache::t("Projektbaum zeigen")
                })
                .clicked()
            {
                self.weg(Seite::Modell);
                self.baum_wechseln(platz);
                ui.close_menu();
            }
            for (detail, s) in [
                (false, "Modellwerte     Strg+Alt+T"),
                (true, "Detail     Strg+Alt+D"),
            ] {
                let aktiv = if detail {
                    self.ordnung.detail
                } else {
                    self.ordnung.tabelle
                };
                if ui.selectable_label(aktiv, s).clicked() {
                    self.tafel_wechseln(detail);
                    ui.close_menu();
                }
            }
            ui.menu_button(crate::sprache::t("Anordnung und Tastatur"), |ui| {
                ui.checkbox(
                    &mut self.ordnung.tabelle_oben,
                    crate::sprache::t("Tabelle oben"),
                );
                if !c.embed_viewports() {
                    if ui
                        .checkbox(
                            &mut self.ordnung.frei[0],
                            crate::sprache::t("Tabelle im Zweitfenster"),
                        )
                        .changed()
                    {
                        self.ordnung.tabelle = true;
                        self.weg(Seite::Modell);
                    }
                    if ui
                        .checkbox(
                            &mut self.ordnung.frei[1],
                            crate::sprache::t("Detail im Zweitfenster"),
                        )
                        .changed()
                    {
                        self.ordnung.detail = true;
                        self.weg(Seite::Modell);
                    }
                    ui.label(txt("Strg+Enter im Zweitfenster dockt es an."));
                }
                ui.checkbox(
                    &mut self.ordnung.eigenschaften_links,
                    crate::sprache::t("Eigenschaften links"),
                );
                ui.checkbox(
                    &mut self.ordnung.zusatz_links,
                    crate::sprache::t("Zusatzansicht links"),
                );
                ui.checkbox(
                    &mut self.ordnung.getauscht,
                    crate::sprache::t("Grundriss und Schnitt tauschen"),
                );
                ui.separator();
                for s in [
                    "Strg+K    Befehl oder Bauteil",
                    "Strg+J    Agent",
                    "Alt+←    Zurück",
                    "V    Auswahl    W    Wand    M    Messen",
                    "T    Tür    F    Fenster",
                    "Pos1    Einpassen",
                    "Strg+Z / Strg+Y    Rückgängig / Wiederholen",
                    "Esc    Abbrechen oder schließen",
                ] {
                    ui.label(txt(s));
                }
            });
            if ui
                .button(crate::sprache::t("Anordnung merken"))
                .on_hover_text(crate::sprache::t(
                    "Bereiche, Fenstergrößen und Teilung für den nächsten Start speichern",
                ))
                .clicked()
            {
                self.anordnung_merken();
                ui.close_menu();
            }
            if ui
                .add_enabled(
                    self.gemerkt.is_some(),
                    Button::new(crate::sprache::t("Anordnung wiederherstellen")),
                )
                .clicked()
            {
                if let Some(saved) = &self.gemerkt {
                    self.ordnung = saved.clone();
                }
                self.anordnung_anwenden(c);
                ui.close_menu();
            }
            if ui
                .button(crate::sprache::t("Standardanordnung"))
                .on_hover_text(crate::sprache::t("Die gemerkte Anordnung bleibt erhalten"))
                .clicked()
            {
                self.ordnung = Anordnung::default();
                self.anordnung_anwenden(c);
                ui.close_menu();
            }
        })
        .response
        .on_hover_text(crate::sprache::t("Bereich öffnen und Fenster anordnen"));
    }
    pub(super) fn kopf(&mut self, c: &Context) {
        let breite = c.screen_rect().width();
        TopBottomPanel::top("kopf")
            .exact_height(48.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(12, 0)),
            )
            .show(c, |ui| {
                ui.spacing_mut().interact_size.y = 28.;
                ui.spacing_mut().button_padding = vec2(8., 4.);
                ui.horizontal_centered(|ui| {
                    if self
                        .ui
                        .control(ui, 0, crate::sprache::t("Navigation wechseln"), false)
                        .clicked()
                    {
                        self.menu = self.menumodus(c).next(breite, false);
                        if !cfg!(test)
                            && self.capture.is_none()
                            && lokal("navigation.json", &self.menu).is_err()
                        {
                            self.melden(
                                crate::sprache::t("Menü nur für dieses Fenster geändert."),
                                true,
                            )
                        }
                    }
                    if self
                        .ui
                        .brand(
                            ui,
                            if self.grat { ID } else { ZUSATZ },
                            self.grat,
                            breite < 990.,
                        )
                        .clicked()
                    {
                        self.weg(Seite::Projekt)
                    }
                    if breite >= 990. {
                        ui.add_space(16.);
                    }
                    if self
                        .ui
                        .search(ui, ((breite - 840.) * 0.52).clamp(36., 340.))
                        .clicked()
                    {
                        self.suchstart(c)
                    }
                    let pins = self.ordnung.pins;
                    let benoetigt: f32 = BEREICHE
                        .iter()
                        .zip(pins)
                        .filter(|(_, pin)| *pin)
                        .map(|((_, _, name, _), _)| {
                            ui.painter()
                                .layout_no_wrap(crate::sprache::t(name).into(), sem(13.), INK)
                                .size()
                                .x
                                + 26.
                        })
                        .sum();
                    if ui.available_width() > benoetigt + 650. {
                        for ((z, _, name, _), pin) in BEREICHE.into_iter().zip(pins) {
                            if pin
                                && ui
                                    .selectable_label(self.seite == z, crate::sprache::t(name))
                                    .clicked()
                            {
                                self.weg(z);
                            }
                        }
                    }
                    self.bereiche(ui, c);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let dirty = self.offen();
                        let name = if breite < 650. {
                            "Sichern"
                        } else {
                            "Speichern"
                        };
                        let taste =
                            Button::new(bold(name, 13.).color(if dirty { WHITE } else { INK }))
                                .min_size(vec2(if breite < 990. { 84. } else { 104. }, 36.))
                                .fill(if dirty { INK } else { WHITE });
                        if ui
                            .add(taste)
                            .on_hover_text(crate::sprache::t("Entwurf lokal speichern · Strg+S"))
                            .clicked()
                        {
                            self.nach_eingabe(Aktion::Sichern, c);
                        }
                        self.dateimenue(ui, c);
                        if breite >= 990. {
                            ui.menu_button(
                                crate::sprache::aktiv().code().to_ascii_uppercase(),
                                |ui| self.sprachwahl(ui),
                            );
                        }
                        if breite >= 685.
                            && self
                                .ui
                                .control(ui, 12, crate::sprache::t("KI einrichten"), false)
                                .clicked()
                        {
                            self.ki_oeffnen = true;
                        }
                        let rest = ui.available_width();
                        if rest > 24. {
                            ui.allocate_ui_with_layout(
                                vec2(rest, 36.),
                                Layout::left_to_right(Align::Center).with_main_align(Align::Center),
                                |ui| {
                                    let revision = if self.stand.modell.is_some() {
                                        crate::sprache::t("Entwurf").to_owned()
                                    } else {
                                        self.plan.bezug.revision.clone()
                                    };
                                    let status = if rest > 325. {
                                        (rest * 0.32).min(160.)
                                    } else {
                                        0.
                                    };
                                    // Projektnamen und PLAN-Kennungen bleiben auch bei einem
                                    // gleichlautenden Eintrag im Sprachkatalog unverändert.
                                    let projekt = if self.dateiname.is_none()
                                        && self.stand.modell.is_some()
                                        && self.plan.name == "Neues Aufmaß"
                                    {
                                        crate::sprache::t("Neues Aufmaß")
                                    } else {
                                        self.plan.name.as_str()
                                    };
                                    let name =
                                        format!("{projekt}{}", if dirty { "  •" } else { "" });
                                    if ui
                                        .add_sized(
                                            [((rest - status - 12.).max(20.)).min(290.), 32.],
                                            Button::new(
                                                RichText::new(name).font(sem(14.)).color(INK),
                                            )
                                            .frame(false)
                                            .truncate(),
                                        )
                                        .on_hover_text(crate::sprache::satz!(
                                            "{} · {revision} · Projektstand öffnen",
                                            self.plan.name
                                        ))
                                        .clicked()
                                    {
                                        self.weg(Seite::Projekt)
                                    }
                                    if status > 0. {
                                        ui.add_sized(
                                            [status, 28.],
                                            Label::new(
                                                RichText::new(&revision).size(12.).color(SUB),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(revision);
                                    }
                                },
                            );
                        }
                    });
                });
            });
    }
}

impl App {
    pub(super) fn nav(&mut self, c: &Context) {
        let mode = self.menumodus(c);
        if mode == Menu::Aus {
            return;
        }
        let text = mode == Menu::Text;
        SidePanel::left("bereiche")
            .resizable(false)
            .exact_width(mode.width())
            .frame(
                Frame::new()
                    .fill(NAVY)
                    .inner_margin(Margin::symmetric(10, 12)),
            )
            .show(c, |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                ScrollArea::vertical().id_salt("nav").show(ui, |ui| {
                    for (n, (z, id, title, icon)) in std::iter::once(PROJEKT)
                        .chain(BEREICHE)
                        .chain([VERLAUF, HILFE])
                        .enumerate()
                    {
                        if n == 6 {
                            ui.add_space((ui.available_height() - 56.).max(0.));
                        }
                        if matches!(n, 1 | 5 | 6) {
                            ui.add_space(3.);
                            let (r, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 1.),
                                Sense::hover(),
                            );
                            ui.painter().hline(
                                r.shrink2(vec2(5., 0.)).x_range(),
                                r.top(),
                                Stroke::new(1_f32, LINE),
                            );
                        }
                        if text && matches!(n, 0 | 1 | 5) {
                            ui.label(
                                RichText::new(match n {
                                    0 => crate::sprache::t("PROJEKT").to_owned(),
                                    1 => GRUPPE.to_uppercase(),
                                    _ => "ARBEIT".to_owned(),
                                })
                                .font(sem(11.5))
                                .color(QUIET),
                            );
                        }
                        if self
                            .ui
                            .destination(
                                ui,
                                crate::design::Link { id, title, icon },
                                z == self.seite
                                    || z == Seite::Projekt && self.seite == Seite::Start,
                                text,
                            )
                            .clicked()
                        {
                            self.weg(z)
                        }
                    }
                });
            });
    }
    pub(super) fn fuss(&mut self, c: &Context) {
        TopBottomPanel::bottom("status")
            .exact_height(34.)
            .frame(
                Frame::new()
                    .fill(PAPER)
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .show(c, |ui| {
                let breit = ui.available_width();
                ui.horizontal_centered(|ui| {
                    let status = if self.messplatz.offen() {
                        "Messung offen"
                    } else if self.offen() {
                        "nicht gespeichert"
                    } else if self.dateiname.is_some() {
                        "lokal gespeichert"
                    } else if self.stand.modell.is_some() {
                        "Entwurf"
                    } else {
                        "nur lesen"
                    };
                    let quelle = if self.plan.bezug.beispiel {
                        "Beispieldaten"
                    } else if self.stand.modell.is_some() {
                        "Aufmaß"
                    } else {
                        "PLAN"
                    };
                    let geschoss = self
                        .plan
                        .ebenen
                        .get(self.plan.aktiv)
                        .map_or("–", String::as_str);
                    let quelle = crate::sprache::t(quelle);
                    let status = crate::sprache::t(status);
                    let text = if breit > 920. {
                        format!(
                            "{quelle}   ·   {}   /   {geschoss}   ·   {status}",
                            self.plan.name
                        )
                    } else {
                        format!("{quelle}   ·   {status}")
                    };
                    let col = if self.offen() || self.plan.bezug.beispiel {
                        WARNUNG
                    } else {
                        SUB
                    };
                    let (r, _) = ui.allocate_exact_size(vec2(9., 10.), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.4, col);
                    let modell = self.seite == Seite::Modell;
                    let platz = if modell {
                        (breit - 405.).clamp(124., 550.)
                    } else {
                        (breit - 140.).max(100.)
                    };
                    ui.allocate_ui_with_layout(
                        vec2(platz, 26.),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add(Label::new(txt(&text).color(col)).truncate())
                                .on_hover_text(format!(
                                    "{text}
{} · {}",
                                    self.plan.name, self.plan.bezug.revision
                                ));
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if modell {
                            self.blatt_status(ui);
                        } else {
                            ui.add(Label::new(txt(self.seite.titel())).truncate());
                        }
                    });
                });
            });
    }
}

impl App {
    pub(super) fn fachseite_umschalten(&mut self, p: Panel) {
        if self.schmal {
            self.details = !(self.details && self.fachpanel == p);
            self.fachpanel = p;
        } else {
            self.fachpanel = if self.fachpanel == p { Panel::Zu } else { p };
        }
    }

    pub(super) fn fachleiste(&mut self, c: &Context) {
        TopBottomPanel::top("fachleiste")
            .exact_height(42.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(10, 0)),
            )
            .show(c, |ui| {
                arbeitsplatz::kompakt(ui);
                ui.horizontal_centered(|ui| {
                    let breite = ui.available_width();
                    for (z, _, titel, _) in BEREICHE {
                        if breite < 620. && z != self.seite && z != Seite::Modell {
                            continue;
                        }
                        if arbeitsplatz::taste(ui, titel, z == self.seite) {
                            self.weg(z);
                        }
                    }
                    if self.seite == Seite::Arbeit && ui.available_width() > 475. {
                        ui.separator();
                        ui.menu_button(crate::sprache::t("Werkzeuge"), |ui| {
                            if ui.button(crate::sprache::t("Rechenwerkzeuge …")).clicked() {
                                self.rechenwerkzeuge_einrichten();
                                ui.close_menu();
                            }
                            if ui
                                .button(crate::sprache::t("Messflächen zuordnen"))
                                .clicked()
                            {
                                self.weg(Seite::Uebergabe);
                                ui.close_menu();
                            }
                        });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.ruecktasten(ui);
                        let kontext = !self.schmal || self.details;
                        if ui.available_width() > 85.
                            && arbeitsplatz::taste(
                                ui,
                                "Agent",
                                kontext && self.fachpanel == Panel::Agent,
                            )
                        {
                            self.fachseite_umschalten(Panel::Agent);
                        }
                        if !matches!(self.seite, Seite::Pruefung | Seite::Uebergabe)
                            && ui.available_width() > 75.
                            && arbeitsplatz::taste(
                                ui,
                                if ui.available_width() > 128. {
                                    "Eigenschaften"
                                } else {
                                    "Details"
                                },
                                kontext && self.fachpanel == Panel::Eigenschaften,
                            )
                        {
                            self.fachseite_umschalten(Panel::Eigenschaften);
                        }
                    });
                });
            });
    }
}

impl App {
    pub(super) fn projektstart(&mut self, c: &Context) {
        let leer = self
            .stand
            .modell
            .as_ref()
            .is_some_and(|m| m.waende.is_empty() && m.quellen.is_empty())
            && !self.stand.fach.hat_quellen()
            && self.dateiname.is_none()
            && !self.offen();
        if self.einrichtung.is_none()
            && !self.suche.offen
            && self.pfad.is_none()
            && self.bestaetigung.is_none()
            && self.auftrag.is_none()
            && !c.wants_keyboard_input()
            && c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::W))
        {
            self.werkzeug(crate::atelier::zeichnung::Werkzeug::Wand);
            return;
        }
        let mut auswahl = None;
        CentralPanel::default()
            .frame(Frame::new().fill(PAPER).inner_margin(16))
            .show(c, |ui| {
                let kurz = ui.available_height() < 808. && ui.available_width() >= 644.;
                let h = if kurz { 385. } else { 603. };
                let breite = ui.available_width().min(if kurz { 850. } else { 568. });
                ScrollArea::vertical()
                    .id_salt("einstieg")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(((c.available_rect().height() - h - 32.) * 0.4).max(0.));
                            ui.allocate_ui_with_layout(
                                vec2(breite, 0.),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    card().show(ui, |ui| {
                                        ui.set_width((breite - 34.).max(262.));
                                        ui.spacing_mut().item_spacing = vec2(8., 7.);
                                        ui.horizontal(|ui| {
                                            ui.label(title("Projekt starten", 22.));
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if ui
                                                        .small_button("×")
                                                        .on_hover_text(crate::sprache::t(
                                                            "Zum Modell · Esc",
                                                        ))
                                                        .clicked()
                                                    {
                                                        auswahl = Some(6);
                                                    }
                                                },
                                            );
                                        });
                                        if !leer {
                                            ui.add(
                                                Label::new(txt(crate::sprache::satz!(
                                                    "Aktuelles Projekt · {}",
                                                    self.plan.name
                                                )))
                                                .truncate(),
                                            );
                                        }
                                        if let Some((text, err)) = &self.hinweis {
                                            ui.label(txt(text).color(if *err { RED } else { GUT }));
                                        }
                                        ui.separator();
                                        let optionen = [
                                            (
                                                3,
                                                "Aufnahmen hinzufügen",
                                                "Fotos, Videos und Laserscans zuordnen",
                                            ),
                                            (
                                                23,
                                                "Mobiles Aufmaß",
                                                "Räume und Belege aus einer .kaufnahme",
                                            ),
                                            (
                                                4,
                                                if leer {
                                                    "Selbst zeichnen"
                                                } else {
                                                    "Zum Modell"
                                                },
                                                if leer {
                                                    "Mit W die erste Wand zeichnen"
                                                } else {
                                                    "Im geöffneten Projekt weiterarbeiten"
                                                },
                                            ),
                                            (
                                                2,
                                                "Projekt öffnen …",
                                                "SURVEY-Aufmaß oder PLAN-Datei · Strg+O",
                                            ),
                                            (
                                                5,
                                                "Atelierhaus",
                                                "Aufmaß mit zwei Geschossen erkunden",
                                            ),
                                            (
                                                7,
                                                "Campus Lindenhof",
                                                "PLAN-Beispiel schreibgeschützt ansehen",
                                            ),
                                        ];
                                        let eintrag = |ui: &mut Ui, i: usize| {
                                            let (symbol, titel, hint) = optionen[i];
                                            let (r, antwort) = ui.allocate_exact_size(
                                                vec2(ui.available_width(), 62.),
                                                Sense::click(),
                                            );
                                            let aktiv = antwort.hovered() || antwort.has_focus();
                                            let p = ui.painter();
                                            p.rect(
                                                r,
                                                9,
                                                if aktiv { SOFT } else { PAPER },
                                                Stroke::new(1_f32, if aktiv { TEAL } else { EDGE }),
                                                StrokeKind::Inside,
                                            );
                                            self.ui.icon(
                                                p,
                                                r.left_center() + vec2(24., 0.),
                                                symbol,
                                                21.,
                                                TEAL,
                                            );
                                            let clip = p.with_clip_rect(r.shrink2(vec2(8., 0.)));
                                            clip.text(
                                                r.left_center() + vec2(47., -10.),
                                                Align2::LEFT_CENTER,
                                                titel,
                                                sem(14.),
                                                INK,
                                            );
                                            clip.text(
                                                r.left_center() + vec2(47., 11.),
                                                Align2::LEFT_CENTER,
                                                hint,
                                                FontId::proportional(12.),
                                                SUB,
                                            );
                                            access(antwort, titel, None)
                                                .on_hover_text(hint)
                                                .clicked()
                                        };
                                        if kurz {
                                            for row in 0..3 {
                                                ui.columns(2, |spalten| {
                                                    for (ix, spalte) in
                                                        spalten.iter_mut().enumerate()
                                                    {
                                                        let k = 2 * row + ix;
                                                        if eintrag(spalte, k) {
                                                            auswahl = Some(k);
                                                        }
                                                    }
                                                });
                                            }
                                        } else {
                                            for k in 0..optionen.len() {
                                                if eintrag(ui, k) {
                                                    auswahl = Some(k);
                                                }
                                            }
                                        }
                                        ui.separator();
                                        ui.horizontal(|ui| {
                                            let half = (ui.available_width() - 8.) * 0.5;
                                            if ui
                                                .add_sized(
                                                    [half, 35.],
                                                    Button::new(crate::sprache::t(
                                                        "Neues Aufmaß    Strg+N",
                                                    )),
                                                )
                                                .clicked()
                                            {
                                                auswahl = Some(7);
                                            }
                                            if ui
                                                .add_sized(
                                                    [half, 35.],
                                                    Button::new(
                                                        bold("Befehl suchen    Strg+K", 13.)
                                                            .color(WHITE),
                                                    )
                                                    .fill(INK),
                                                )
                                                .clicked()
                                            {
                                                auswahl = Some(8);
                                            }
                                        });
                                        if ui
                                            .link(crate::sprache::t(
                                                "Einstellungen · KI einrichten",
                                            ))
                                            .clicked()
                                        {
                                            self.ki_oeffnen = true;
                                        }
                                    });
                                },
                            );
                        });
                    });
            });
        match auswahl {
            Some(0) => {
                self.mobil.offen = self.mobil.beschaeftigt();
                self.weg(Seite::Arbeit);
            }
            Some(1) => {
                self.mobil.offen = true;
                self.weg(Seite::Arbeit);
            }
            Some(2) if leer => self.werkzeug(crate::atelier::zeichnung::Werkzeug::Wand),
            Some(2 | 6) => self.weg(Seite::Modell),
            Some(3) => self.anfordern(Aktion::Oeffnen(Datei::Plan), c),
            Some(4) => self.anfordern(Aktion::Atelierhaus, c),
            Some(5) => self.anfordern(Aktion::Beispiel, c),
            Some(7) => self.anfordern(Aktion::Neu, c),
            Some(8) => self.suchstart(c),
            _ => (),
        }
    }
}
