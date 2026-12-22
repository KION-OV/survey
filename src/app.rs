//! Arbeitsoberfläche der Fachanwendung. Quelle, Entwurf und Navigation leben getrennt.
mod agent;
mod arbeitsplatz;
mod belege;
mod einrichtung;
#[cfg(feature = "produktfilm")]
mod produktfilm;
mod pruefung;
mod transfer;
use crate::{
    ansicht::Ansicht,
    anzeige::*,
    design::*,
    entwurf::{self, Stand},
    fach,
    plan::Plan,
    profil::*,
};
use arbeitsplatz::{Panel, Platz};
use eframe::egui::*;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
};
/// Primäre Aktion neben Messwerten oder weiteren Befehlen. In einer Zeile
/// soll der Knopf nur den Platz für den eigenen Text beanspruchen.
fn aktionstaste(name: &str) -> Button<'static> {
    Button::new(bold(name, 14.).color(WHITE))
        .fill(INK)
        .min_size(vec2(0., 36.))
}
fn bauteilzahl(waende: usize, oeffnungen: usize) -> String {
    let w = if waende == 1 { "Wand" } else { "Wände" };
    let o = if oeffnungen == 1 {
        "Öffnung"
    } else {
        "Öffnungen"
    };
    format!("{waende} {w} · {oeffnungen} {o}")
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seite {
    Arbeit,
    Modell,
    Pruefung,
    Uebergabe,
    Projekt,
    Verlauf,
    Hilfe,
}
impl Seite {
    fn titel(self) -> &'static str {
        match self {
            Self::Arbeit => TITEL,
            Self::Modell => "Modell aus KIONOV.plan",
            Self::Pruefung => "Messbuch",
            Self::Uebergabe => "Übergabe an PLAN",
            Self::Projekt => "Projektstand",
            Self::Verlauf => "Bearbeitungsverlauf",
            Self::Hilfe => "Hilfe und Grenzen",
        }
    }
}
#[derive(Clone, Copy)]
enum Datei {
    Plan,
    Entwurf,
    Speichern,
}
#[derive(Clone)]
enum Aktion {
    Neu,
    Oeffnen(Datei),
    Pfad(PathBuf),
    Beispiel,
    Atelierhaus,
    Schliessen,
}
struct Arbeit {
    stop: Arc<AtomicBool>,
    result: Receiver<Result<Plan, String>>,
    aufmass: Option<(PathBuf, String)>,
}
struct Schritt {
    vorher: Stand,
    titel: String,
}
#[derive(Default)]
struct Suche {
    offen: bool,
    neu: bool,
    wort: String,
    treffer: usize,
    focus: Option<Id>,
}
pub struct App {
    ki: crate::ki::Verbindung,
    einrichtung: Option<einrichtung::Einrichtung>,
    ki_oeffnen: bool,
    platz: Platz,
    messplatz: pruefung::Platz,
    transfer: transfer::Platz,
    dialog: crate::spatial::dialog::Dialog,
    ui: Workspace,
    menu: Menu,
    grat: bool,
    schmal: bool,
    details: bool,
    seite: Seite,
    letzte: Seite,
    plan: Plan,
    stand: Stand,
    gesichert: Stand,
    pub(crate) dateiname: Option<PathBuf>,
    sichern_nach_eingabe: bool,
    wahl: Option<String>,
    historie: Vec<Schritt>,
    wieder: Vec<Schritt>,
    ansicht: Ansicht,
    messbilder: crate::spatial::Messbilder,
    suche: Suche,
    hinweis: Option<(String, bool)>,
    auftrag: Option<Arbeit>,
    bestaetigung: Option<Aktion>,
    exit_ok: bool,
    pfad: Option<(Datei, String, Option<Aktion>)>,
    pub capture: Option<PathBuf>,
    #[cfg(feature = "produktfilm")]
    film: Option<produktfilm::Aufnahme>,
    frame: u32,
}
pub(crate) fn einstellung() -> Option<PathBuf> {
    let dir = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
    };
    dir.map(|x| x.join("KIONOV").join(ID).join("navigation.json"))
}
fn startziel(p: &Plan) -> Option<String> {
    if p.bezug.beispiel && p.index(FOKUS).is_some() {
        Some(FOKUS.into())
    } else {
        p.teile
            .iter()
            .find(|v| v.geschoss == p.aktiv)
            .map(|v| v.token.clone())
    }
}
impl App {
    pub fn neu(c: &Context, p: Plan, grat: bool, capture: Option<PathBuf>) -> Self {
        style(c);
        let mut menu = Menu::Auto;
        if capture.is_none() && !cfg!(test) {
            if let Some(b) = einstellung().and_then(|path| std::fs::read(path).ok()) {
                menu = serde_json::from_slice(&b).unwrap_or_default()
            }
        }
        let seite = Seite::Modell;
        let wahl = startziel(&p);
        let mut basis = Stand::default();
        if !p.bezug.beispiel {
            basis.fach.sichten(std::iter::empty())
        }
        let (ki, einrichtung) = einrichtung::Einrichtung::initial(capture.is_none());
        let mut platz = Platz::new(&p);
        platz.agent.verbindungswechsel(&ki);
        Self {
            ki,
            einrichtung,
            ki_oeffnen: false,
            platz,
            messplatz: Default::default(),
            transfer: Default::default(),
            dialog: Default::default(),
            ui: Workspace::new(c),
            menu,
            grat,
            seite,
            letzte: seite,
            details: false,
            schmal: false,
            plan: p,
            stand: basis.clone(),
            gesichert: basis,
            dateiname: None,
            sichern_nach_eingabe: false,
            wahl,
            historie: Vec::new(),
            wieder: Vec::new(),
            ansicht: Ansicht::neu(),
            messbilder: Default::default(),
            suche: Suche::default(),
            hinweis: None,
            auftrag: None,
            bestaetigung: None,
            exit_ok: false,
            pfad: None,
            capture,
            #[cfg(feature = "produktfilm")]
            film: None,
            frame: 0,
        }
    }
    fn offen(&self) -> bool {
        self.stand != self.gesichert || self.messplatz.offen()
    }
    fn modellname(&self) -> &'static str {
        if self.platz.im_vergleich() {
            "3D-Vergleich"
        } else if self.stand.modell.is_some() {
            "Mein Aufmaß"
        } else {
            "PLAN-Modell"
        }
    }
    fn melden(&mut self, text: impl Into<String>, fehler: bool) {
        self.hinweis = Some((text.into(), fehler))
    }
    pub fn plan_3d(&mut self) {
        if self.plan.raummodell.vorhanden() {
            self.weg(Seite::Modell);
            self.ansicht.liste = false;
            self.ansicht.raum = true;
        }
    }
    fn weg(&mut self, z: Seite) {
        if z != self.seite {
            if z == Seite::Pruefung {
                self.messauswahl();
            }
            self.letzte = self.seite;
            self.seite = z
        }
        self.details = false;
        self.hinweis = None;
    }
    pub(crate) fn bereich_zeigen(&mut self, z: Seite) {
        self.weg(z);
    }
    fn merke(&mut self, vorher: Stand, titel: &str) {
        if self.stand == vorher {
            return;
        }
        if self.historie.len() == 80 {
            self.historie.remove(0);
        }
        self.historie.push(Schritt {
            vorher,
            titel: titel.into(),
        });
        self.wieder.clear();
    }
    fn rueck(&mut self, redo: bool) {
        if self.messplatz.offen() {
            self.messung_abschliessen();
            return;
        }
        let s = if redo {
            self.wieder.pop()
        } else {
            self.historie.pop()
        };
        if let Some(s) = s {
            self.messplatz.aktualisieren();
            self.transfer.aktualisieren();
            let vorher = std::mem::replace(&mut self.stand, s.vorher);
            if vorher.modell.as_ref().map(|m| &m.adresse)
                != self.stand.modell.as_ref().map(|m| &m.adresse)
            {
                self.platz.agent.adresse_zuruecksetzen();
            }
            let name = s.titel;
            self.melden(
                format!(
                    "{} · {name}",
                    if redo {
                        "Wiederhergestellt"
                    } else {
                        "Zurückgenommen"
                    }
                ),
                false,
            );
            let neu = Schritt {
                vorher,
                titel: name,
            };
            if redo {
                self.historie.push(neu)
            } else {
                self.wieder.push(neu)
            }
        }
    }
    fn empfehlung(&self) -> String {
        if self.seite == Seite::Arbeit {
            self.stand.fach.empfehlung()
        } else {
            fach::pruefe(&self.plan)
        }
    }
    fn pruefvorschlag(&mut self) {
        let alt = self.stand.clone();
        let text = self.empfehlung();
        if self.seite == Seite::Arbeit {
            self.stand.fach = alt.fach.vorschlag();
        }
        self.stand.vorschlag = Some(text);
        self.stand.markierung = self.wahl.clone();
        self.merke(alt, "Lokale Regel · Prüfvorschlag");
        self.melden(
            "Lokaler Vorschlag im Entwurf. Keine Freigabe oder Übertragung.",
            false,
        );
    }
    fn neuer_stand(&mut self, p: Plan) {
        let seite = Seite::Modell;
        self.wahl = startziel(&p);
        self.platz = Platz::new(&p);
        self.messplatz = Default::default();
        self.transfer = Default::default();
        self.platz.agent.verbindungswechsel(&self.ki);
        self.plan = p;
        self.dialog = Default::default();
        self.stand = Stand::default();
        if !self.plan.bezug.beispiel {
            self.stand.fach.sichten(std::iter::empty())
        }
        self.gesichert = self.stand.clone();
        self.dateiname = None;
        self.sichern_nach_eingabe = false;
        self.historie.clear();
        self.wieder.clear();
        self.ansicht = Ansicht::neu();
        self.messbilder = Default::default();
        self.suche = Suche::default();
        self.weg(seite);
        self.letzte = seite;
    }
    fn anfordern(&mut self, aktion: Aktion, c: &Context) {
        if self.messplatz.offen() && matches!(aktion, Aktion::Oeffnen(Datei::Speichern)) {
            self.messung_abschliessen();
            return;
        }
        if self.auftrag.is_some() {
            self.melden("Bitte den laufenden Import beenden oder abbrechen.", true);
            return;
        }
        if self.offen() && !matches!(aktion, Aktion::Oeffnen(Datei::Speichern)) {
            self.bestaetigung = Some(aktion);
            return;
        }
        self.start(aktion, c)
    }
    fn start(&mut self, aktion: Aktion, c: &Context) {
        match aktion {
            Aktion::Neu => {
                let m = crate::atelier::Modell::neu();
                self.lade_modell(m);
                self.platz.panel = Panel::Eigenschaften;
            }
            Aktion::Beispiel => self.neuer_stand(Plan::beispiel()),
            Aktion::Atelierhaus => match crate::entwurf::atelierhaus() {
                Ok((plan, s)) => {
                    self.neuer_stand(plan);
                    self.startansicht(Some(s), crate::atelier::zeichnung::Sicht::Raum, None, false);
                }
                Err(e) => self.melden(e, true),
            },
            Aktion::Schliessen => {
                self.exit_ok = true;
                c.send_viewport_cmd(ViewportCommand::Close)
            }
            Aktion::Pfad(p) => self.datei(
                if p.extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("json"))
                {
                    Datei::Entwurf
                } else {
                    Datei::Plan
                },
                &p,
                c,
            ),
            Aktion::Oeffnen(art) => {
                // In minimalen X11-Sitzungen ohne Portal bleibt die Pfadeingabe verfügbar.
                #[cfg(target_os = "linux")]
                if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none()
                    && std::env::var_os("XDG_RUNTIME_DIR").is_none()
                {
                    self.pfad = Some((art, String::new(), None));
                    return;
                }
                {
                    let picker = rfd::FileDialog::new();
                    let pfad = match art {
                        Datei::Plan => picker
                            .add_filter("KIONOV.survey und KIONOV.plan", &["json", "kplan"])
                            .add_filter("SURVEY-Entwurf", &["json"])
                            .add_filter("KIONOV.plan", &["kplan"])
                            .pick_file(),
                        Datei::Entwurf => picker.add_filter("Fachentwurf", &["json"]).pick_file(),
                        Datei::Speichern => picker
                            .add_filter("Fachentwurf", &["json"])
                            .set_file_name(format!("KIONOV-{ID}-Entwurf.survey.json"))
                            .save_file(),
                    };
                    if let Some(path) = pfad {
                        self.datei(art, &path, c)
                    }
                }
            }
        }
    }
    fn sichern(&mut self, c: &Context) {
        if self.messplatz.offen() {
            self.messung_abschliessen();
            return;
        }
        if self.auftrag.is_some() {
            self.melden("Zuerst den Import abschließen oder abbrechen.", true);
            return;
        }
        let Some(pfad) = &self.dateiname else {
            self.anfordern(Aktion::Oeffnen(Datei::Speichern), c);
            return;
        };
        match entwurf::fortschreiben(pfad, &self.plan, &self.gesichert, &self.stand) {
            Ok(Some(_)) => {
                self.gesichert = self.stand.clone();
                self.melden("Gespeichert und geprüft. Die vorherige Fassung liegt im Ordner SURVEY-Verlauf.",false);
            }
            Ok(None) => self.melden("Keine ungesicherten Änderungen.", false),
            Err(e) => self.melden(e, true),
        }
    }
    fn sichern_und_weiter(&mut self, a: Aktion, c: &Context) {
        self.bestaetigung = None;
        self.sichern(c);
        // Bei manueller Pfadeingabe liegt das Speicherziel erst im nächsten Dialog vor.
        if let Some((Datei::Speichern, _, danach)) = &mut self.pfad {
            *danach = Some(a);
        } else if !self.offen() && self.auftrag.is_none() {
            self.start(a, c);
        }
    }
    fn datei(&mut self, art: Datei, path: &Path, c: &Context) {
        let art = if matches!(art, Datei::Plan)
            && path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("json"))
        {
            Datei::Entwurf
        } else {
            art
        };
        match art {
            Datei::Speichern => match entwurf::speichern(path, &self.plan, &self.stand) {
                Ok(_) => {
                    self.dateiname = Some(path.to_owned());
                    self.gesichert = self.stand.clone();
                    self.melden("Entwurf lokal gespeichert und wieder eingelesen.", false)
                }
                Err(e) => self.melden(e, true),
            },
            Datei::Entwurf => match entwurf::eigen(path).and_then(|own| match own {
                Some((p, s)) => {
                    self.neuer_stand(p);
                    Ok(s)
                }
                None => entwurf::lesen(path, &self.plan),
            }) {
                Ok(s) => {
                    self.dialog = Default::default();
                    self.messplatz = Default::default();
                    self.transfer = Default::default();
                    self.dateiname = Some(path.to_owned());
                    self.stand = s.clone();
                    self.gesichert = s;
                    self.historie.clear();
                    self.wieder.clear();
                    self.wahl = self
                        .stand
                        .markierung
                        .clone()
                        .or_else(|| startziel(&self.plan));
                    if let Some(v) = self.auswahl() {
                        self.plan.aktiv = v.geschoss;
                    }
                    if self.stand.modell.is_some() {
                        self.startansicht(
                            None,
                            crate::atelier::zeichnung::Sicht::Grundriss,
                            None,
                            true,
                        );
                        self.weg(Seite::Modell)
                    } else {
                        self.weg(Seite::Arbeit)
                    }
                    self.melden("Entwurf geöffnet.", false)
                }
                Err(e) => self.melden(e, true),
            },
            Datei::Plan => {
                let (tx, result) = mpsc::channel();
                let stop = Arc::new(AtomicBool::new(false));
                let flag = stop.clone();
                let path = path.to_owned();
                let ctx = c.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Plan::oeffnen(&path, &flag));
                    ctx.request_repaint();
                });
                self.auftrag = Some(Arbeit {
                    result,
                    stop,
                    aufmass: None,
                });
                self.hinweis = None;
            }
        }
    }
    fn import(&mut self) {
        if let Some(arbeit) = &self.auftrag {
            let stop = arbeit.stop.load(Ordering::Relaxed);
            let r = match arbeit.result.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("Import beendet.".to_owned()),
            };
            let aufmass = arbeit.aufmass.clone();
            self.auftrag = None;
            if stop {
                self.melden(
                    "Import abgebrochen. Der vorherige Stand bleibt geöffnet.",
                    false,
                );
                return;
            }
            match r {
                Ok(p) => {
                    self.neuer_stand(p);
                    if let Some((datei, wand)) = aufmass {
                        self.aufmass_zuordnen(datei, wand);
                        return;
                    }
                    self.melden("PLAN-Stand gelesen und Prüfsumme bestätigt.", false)
                }
                Err(e) => self.melden(e, true),
            }
        }
    }
    fn auswahl(&self) -> Option<&crate::plan::Bauteil> {
        self.wahl
            .as_ref()
            .and_then(|key| self.plan.index(key))
            .map(|i| &self.plan.teile[i])
    }
    fn suchstart(&mut self, c: &Context) {
        self.suche.focus = c.memory(|m| m.focused());
        self.suche.offen = true;
        self.suche.neu = true;
        self.suche.treffer = 0;
    }
    fn suchende(&mut self, c: &Context) {
        self.suche.offen = false;
        if let Some(id) = self.suche.focus.take() {
            c.memory_mut(|m| m.request_focus(id));
        }
    }
    fn treffer(&self) -> Vec<(String, Seite, Option<usize>)> {
        let q = self.suche.wort.trim().to_lowercase();
        let mut v = Vec::new();
        let direkt = if q.is_empty() {
            None
        } else {
            self.plan
                .teile
                .iter()
                .position(|t| t.token.eq_ignore_ascii_case(&q))
        };
        if let Some(i) = direkt {
            let e = &self.plan.teile[i];
            v.push((
                format!("{} · {}", e.label(), self.plan.ebenen[e.geschoss]),
                Seite::Modell,
                Some(i),
            ));
        }
        for (titel, z) in [
            (BEREICH, Seite::Arbeit),
            ("Projektstand", Seite::Projekt),
            (self.modellname(), Seite::Modell),
            ("Maße und Belege prüfen", Seite::Pruefung),
            ("Messung und Bestand verbinden", Seite::Uebergabe),
            ("Verlauf", Seite::Verlauf),
            ("Hilfe", Seite::Hilfe),
        ] {
            if format!("{titel} {}", z.titel()).to_lowercase().contains(&q) {
                v.push((titel.into(), z, None))
            }
        }
        for (i, e) in self.plan.teile.iter().enumerate() {
            if direkt == Some(i) {
                continue;
            }
            let name = format!("{} · {}", e.label(), self.plan.ebenen[e.geschoss]);
            if q.is_empty() || name.to_lowercase().contains(&q) {
                v.push((name, Seite::Modell, Some(i)));
            }
            if v.len() == 10 {
                break;
            }
        }
        v
    }
    fn suche(&mut self, c: &Context) {
        let response = Modal::new(Id::new("Suchdialog")).show(c, |ui| {
            ui.set_width((c.screen_rect().width() - 70.).clamp(240., 500.));
            ui.label(title("Im Projekt suchen", 20.));
            ui.label(txt(
                "Bereich, Kennung oder Objektart · ↑↓ wählen · Eingabe öffnen · Esc zurück",
            ));
            let edit = ui.add_sized(
                [ui.available_width(), 40.],
                TextEdit::singleline(&mut self.suche.wort)
                    .hint_text("z. B. Wand, Projekt oder UZ-04"),
            );
            if self.suche.neu {
                edit.request_focus();
                self.suche.neu = false;
            }
            if edit.changed() {
                self.suche.treffer = 0;
            }
            let hit = self.treffer();
            let n = (hit.len() + self.befehle().len()).max(1);
            if c.input(|i| i.key_pressed(Key::ArrowDown)) {
                self.suche.treffer = (self.suche.treffer + 1) % n
            }
            if c.input(|i| i.key_pressed(Key::ArrowUp)) {
                self.suche.treffer = (self.suche.treffer + n - 1) % n
            }
            if hit.is_empty() && self.befehle().is_empty() {
                ui.label("Keine Treffer. Verkürze die Eingabe oder suche nach einer Objektart.");
            }
            let mut action = None;
            let befehl = self.suchbefehl(ui, c, hit.len());
            ScrollArea::vertical()
                .max_height(c.screen_rect().height() - 230.)
                .show(ui, |ui| {
                    for (i, (s, z, idx)) in hit.iter().enumerate() {
                        let sel = i == self.suche.treffer;
                        let a =
                            ui.add_sized([ui.available_width(), 38.], SelectableLabel::new(sel, s));
                        if sel {
                            a.scroll_to_me(None);
                        }
                        if a.clicked() || sel && c.input(|q| q.key_pressed(Key::Enter)) {
                            action = Some((*z, *idx));
                        }
                    }
                });
            if befehl {
                self.suchende(c);
                return;
            }
            if let Some((z, index)) = action {
                if let Some(i) = index {
                    let e = &self.plan.teile[i];
                    self.wahl = Some(e.token.clone());
                    self.plan.aktiv = e.geschoss;
                    self.ansicht.zoom = 1.;
                    self.ansicht.verschiebung = Vec2::ZERO;
                    self.platz.blatt.ebene(e.geschoss);
                    let k = self.platz.basis.waende.iter().position(|w| {
                        w.id == e.token || w.oeffnungen.iter().any(|o| o.id == e.token)
                    });
                    self.platz.blatt.wahl(k, None);
                    self.ansicht.liste = false
                }
                self.weg(z);
                self.suchende(c)
            }
        });
        if response.should_close() {
            self.suchende(c)
        }
    }
    fn kopf(&mut self, c: &Context) {
        let breite = c.screen_rect().width();
        TopBottomPanel::top("kopf")
            .exact_height(60.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(12, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.set_height(59.);
                    if self
                        .ui
                        .control(ui, 0, "Navigation wechseln", false)
                        .clicked()
                    {
                        self.menu = self.menumodus(c).next(breite, false);
                        if !cfg!(test) && self.capture.is_none() {
                            if let Some(p) = einstellung() {
                                let saved =
                                    std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| {
                                        std::fs::write(&p, serde_json::to_vec(&self.menu)?)
                                    });
                                if saved.is_err() {
                                    self.melden("Menü nur für dieses Fenster geändert.", true)
                                }
                            }
                        }
                    }
                    self.ui
                        .brand(ui, if self.grat { ID } else { ZUSATZ }, self.grat);
                    ui.add_space(if breite > 1050. { 24. } else { 4. });
                    if self
                        .ui
                        .search(ui, ((breite - 850.) * 0.72).clamp(40., 382.))
                        .clicked()
                    {
                        self.suchstart(c)
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if breite < 860. {
                                "Sichern"
                            } else {
                                "Speichern"
                            })
                            .on_hover_text("Entwurf lokal speichern · Strg+S")
                            .clicked()
                        {
                            self.sichern_nach_eingabe = true;
                        }
                        ui.menu_button("Datei", |ui| {
                            if ui.button("Rechenwerkzeuge …").clicked() {
                                self.rechenwerkzeuge_einrichten();
                                ui.close_menu();
                            }
                            if ui
                                .button("KI einrichten …")
                                .on_hover_text(self.ki.empfaenger())
                                .clicked()
                            {
                                self.ki_oeffnen = true;
                                ui.close_menu();
                            }
                            ui.separator();
                            for (s, a) in [
                                ("Neues Aufmaß", Aktion::Neu),
                                ("Öffnen …     Strg+O", Aktion::Oeffnen(Datei::Plan)),
                                ("Kopie speichern unter …", Aktion::Oeffnen(Datei::Speichern)),
                                ("Atelierhaus · Aufmaßbeispiel", Aktion::Atelierhaus),
                                ("Campus Lindenhof · PLAN-Beispiel", Aktion::Beispiel),
                            ] {
                                if ui.button(s).clicked() {
                                    ui.close_menu();
                                    self.anfordern(a, c)
                                }
                            }
                            if self.stand.modell.is_some() {
                                ui.separator();
                                if ui.button("Mit anderem Aufmaß vergleichen …").clicked() {
                                    ui.close_menu();
                                    if let Some(path) = rfd::FileDialog::new()
                                        .add_filter("SURVEY-Entwurf", &["json"])
                                        .pick_file()
                                    {
                                        match entwurf::eigen(&path) {
                                            Ok(Some((_, s))) if s.modell.is_some() => {
                                                self.vergleichen(s.modell.unwrap())
                                            }
                                            Err(e) => self.melden(e, true),
                                            _ => self.melden(
                                                "Zum Vergleich ein eigenständiges Aufmaß wählen.",
                                                true,
                                            ),
                                        }
                                    }
                                }
                                if ui.button("Prüfbericht speichern …").clicked() {
                                    ui.close_menu();
                                    if let (Some(m), Some(path)) = (
                                        &self.stand.modell,
                                        rfd::FileDialog::new()
                                            .add_filter("Prüfbericht", &["json"])
                                            .set_file_name("Prüfbericht.json")
                                            .save_file(),
                                    ) {
                                        let wert = crate::atelier::bericht::bericht(m);
                                        match crate::atelier::agentenlauf::schreiben(&path, &wert) {
                                            Ok(_) => self.melden(
                                                "Prüfbericht zum aktuellen Entwurf gespeichert.",
                                                false,
                                            ),
                                            Err(e) => self.melden(e, true),
                                        }
                                    }
                                }
                            }
                        });
                        if self.schmal
                            && !matches!(
                                self.seite,
                                Seite::Modell | Seite::Pruefung | Seite::Uebergabe
                            )
                            && ui
                                .button(if self.details { "Zurück" } else { "Details" })
                                .clicked()
                        {
                            self.details = !self.details
                        }
                        if breite >= 1060. {
                            let text = format!(
                                "{}  ·  {}",
                                self.plan.name,
                                if self.offen() {
                                    "Entwurf •"
                                } else {
                                    &self.plan.bezug.revision
                                }
                            );
                            if ui
                                .add(
                                    Label::new(RichText::new(text).font(sem(13.)).color(TEAL))
                                        .truncate()
                                        .sense(Sense::click()),
                                )
                                .on_hover_text("Projektstand anzeigen")
                                .clicked()
                            {
                                self.weg(Seite::Projekt)
                            }
                        }
                    });
                });
            });
    }
    fn fuss(&mut self, c: &Context) {
        TopBottomPanel::bottom("status")
            .exact_height(34.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    let p = &self.plan;
                    let status = if self.offen() {
                        "Ungesicherter Entwurf"
                    } else if self.dateiname.is_some() {
                        "Lokal gesichert"
                    } else if self.stand.modell.is_some() {
                        "Neu"
                    } else {
                        "Unverändert"
                    };
                    let quelle = if p.bezug.beispiel {
                        "Beispieldaten"
                    } else if self.stand.modell.is_some() {
                        "Aufmaß · Entwurf"
                    } else {
                        "KPLAN · nur lesen"
                    };
                    ui.label(RichText::new(quelle).font(sem(12.)).color(TEAL));
                    ui.separator();
                    ui.label(if self.offen() {
                        txt(status).color(WARNUNG)
                    } else {
                        txt(status)
                    });
                    ui.separator();
                    ui.add(
                        Label::new(txt(format!(
                            "{}   /   {}   /   {}",
                            p.name, p.bezug.revision, p.ebenen[p.aktiv]
                        )))
                        .truncate(),
                    );
                    if !self.schmal {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if self.seite == Seite::Modell {
                                self.blatt_status(ui);
                            } else {
                                ui.label(txt("Lokale Projektdatei"));
                            }
                        });
                    }
                });
            });
    }
    fn nav(&mut self, c: &Context) {
        let mode = self.menumodus(c);
        if mode == Menu::Aus {
            if c.screen_rect().width() < 980. {
                TopBottomPanel::top("einklappen")
                    .exact_height(46.)
                    .frame(
                        Frame::new()
                            .fill(NAVY)
                            .inner_margin(Margin::symmetric(12, 0)),
                    )
                    .show(c, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.menu_button(RichText::new("Bereiche").color(INK), |ui| {
                                for (s, z) in [
                                    ("Projektstand", Seite::Projekt),
                                    (self.modellname(), Seite::Modell),
                                    (BEREICH, Seite::Arbeit),
                                    ("Messbuch", Seite::Pruefung),
                                    ("Übergabe", Seite::Uebergabe),
                                    ("Verlauf", Seite::Verlauf),
                                    ("Hilfe", Seite::Hilfe),
                                ] {
                                    if ui.selectable_label(z == self.seite, s).clicked() {
                                        self.weg(z);
                                        ui.close_menu()
                                    }
                                }
                            });
                            ui.label(
                                RichText::new(if self.details {
                                    "Auswahl und KI-Agent"
                                } else if self.seite == Seite::Modell {
                                    self.modellname()
                                } else {
                                    self.seite.titel()
                                })
                                .font(sem(13.))
                                .color(WHITE),
                            );
                        });
                    });
            }
            return;
        }
        let text = mode == Menu::Text;
        SidePanel::left("bereiche")
            .resizable(false)
            .exact_width(mode.width())
            .frame(
                Frame::new()
                    .fill(NAVY)
                    .inner_margin(Margin::symmetric(12, 18)),
            )
            .show(c, |ui| {
                ScrollArea::vertical().id_salt("nav").show(ui, |ui| {
                    let groups: [(&str, &[(Seite, &'static str, &'static str, usize)]); 3] = [
                        (
                            "PROJEKT",
                            &[
                                (Seite::Projekt, "projekt", "Projektstand", 2),
                                (Seite::Modell, "modell", self.modellname(), 4),
                            ],
                        ),
                        (
                            GRUPPE,
                            &[
                                (Seite::Arbeit, ID, BEREICH, SYMBOL),
                                (Seite::Pruefung, "messbuch", "Messbuch", 6),
                                (Seite::Uebergabe, "uebergabe", "Übergabe", 7),
                            ],
                        ),
                        (
                            "ARBEIT",
                            &[
                                (Seite::Verlauf, "verlauf", "Verlauf", 10),
                                (Seite::Hilfe, "hilfe", "Hilfe", 9),
                            ],
                        ),
                    ];
                    for (group, links) in groups {
                        if text {
                            ui.horizontal(|ui| {
                                ui.add_space(10.);
                                ui.label(
                                    RichText::new(group.to_uppercase())
                                        .font(sem(11.5))
                                        .color(QUIET),
                                );
                            });
                        }
                        for &(z, id, title, icon) in links {
                            if self
                                .ui
                                .destination(
                                    ui,
                                    crate::design::Link { id, title, icon },
                                    z == self.seite,
                                    text,
                                )
                                .clicked()
                            {
                                self.weg(z)
                            }
                        }
                        ui.add_space(19.);
                    }
                });
            });
    }
    fn seitenleiste(&mut self, ui: &mut Ui) {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("AUSWAHL").font(sem(11.5)).color(SUB));
        let demo = self.seite == Seite::Arbeit;
        if demo {
            ui.label(title(OBJEKT, 19.));
            ui.label(txt(QUELLE));
            ui.add_space(6.);
            for (name, value) in self.stand.fach.fakten() {
                textzeile(ui, name, &value);
            }
        } else if let Some(v) = self.auswahl() {
            ui.label(title(&v.art, 20.));
            ui.label(txt(&v.token));
            textzeile(ui, "Ebene", &self.plan.ebenentext(v.geschoss));
            if v.laenge() > 0. && v.art != "Decke" {
                textzeile(ui, "Länge", &format!("{} m", zahl(v.laenge(), 3)));
            }
            if v.dicke > 0. {
                textzeile(
                    ui,
                    "Breite / Dicke",
                    &format!("{} mm", zahl(1000. * v.dicke, 0)),
                );
            }
            if v.hoehe > 0. {
                textzeile(ui, "Höhe", &format!("{} m", zahl(v.hoehe, 2)));
            }
            if let Some(host) = &v.bezug {
                textzeile(ui, "Wand", host)
            }
        } else {
            ui.label(title("Projekt", 19.));
            ui.label(&self.plan.name);
        }
        textzeile(
            ui,
            "Quelle",
            &format!("PLAN · {}", self.plan.bezug.revision),
        );
        ui.add_space(6.);
        ui.separator();
        ui.add_space(7.);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(21., 21.), Sense::hover());
            for (at, radius) in [
                (r.center() + vec2(-2., 2.), 8.),
                (r.right_top() + vec2(-4., 4.), 3.8),
            ] {
                for i in 0..4 {
                    let a = Vec2::angled(std::f32::consts::FRAC_PI_2 * i as f32);
                    let b = a.rot90();
                    ui.painter().add(Shape::convex_polygon(
                        vec![
                            at,
                            at + radius * a,
                            at + (a + b) * radius * 0.26,
                            at + radius * b,
                        ],
                        TEAL,
                        Stroke::NONE,
                    ));
                }
            }
            ui.label(title("KI-Agent", 19.));
            ui.label(txt("Schnellprüfung · lokale Regeln"));
        });
        let frage = if demo {
            AUFTRAG
        } else {
            "Welche Daten aus PLAN kann ich hier verwenden?"
        };
        Frame::new()
            .fill(PAPER)
            .corner_radius(10)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(bold(frage, 13.));
            });
        let hint = if demo {
            self.empfehlung()
        } else {
            fach::pruefe(&self.plan)
        };
        ui.add_space(3.);
        ui.label(&hint);
        if ui
            .button("KI einrichten …")
            .on_hover_text(self.ki.empfaenger())
            .clicked()
        {
            self.ki_oeffnen = true;
        }
        let last = self.historie.last().map(|s| s.titel.as_str());
        let action = self.dialog.ui(
            ui,
            &self.plan,
            &self.stand.fach,
            self.wahl.as_deref(),
            last,
            &self.ki,
            self.platz.agent.denkstufe,
        );
        use crate::spatial::dialog::Action;
        match action {
            Some(Action::Undo) => self.rueck(false),
            Some(Action::Import) => {
                if let Some(files) = rfd::FileDialog::new()
                    .set_title("Aufnahmen für Scan-to-BIM")
                    .pick_files()
                {
                    if !files.is_empty() {
                        let alt = self.stand.clone();
                        self.stand.fach.sichten(files.iter().map(|p| p.as_path()));
                        self.stand.fach.survey.detail = false;
                        self.merke(alt, "Aufnahmen sichten");
                    }
                }
                self.weg(Seite::Arbeit);
            }
            Some(Action::Apply(next)) => {
                let alt = self.stand.clone();
                self.stand.fach.survey = *next;
                self.stand.vorschlag = None;
                self.merke(alt, "KI-Agent · Aufmaß");
                self.weg(Seite::Arbeit);
            }
            None => (),
        }
        ui.add_space(4.);
        if primary(
            ui,
            if demo && self.stand.fach.bereit() {
                "Vorschlag übernehmen"
            } else if demo {
                AKTION
            } else {
                "Prüfhinweis vormerken"
            },
        )
        .clicked()
        {
            if demo || !self.plan.bezug.beispiel {
                self.pruefvorschlag()
            } else {
                let alt = self.stand.clone();
                self.stand.vorschlag = Some(hint);
                self.stand.markierung = self.wahl.clone();
                self.merke(alt, "Lokale Regel · Modellhinweis");
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.historie.is_empty(), Button::new("Rückgängig"))
                .on_hover_text("Letzten Schritt rückgängig machen")
                .clicked()
            {
                self.rueck(false)
            }
            if ui
                .add_enabled(!self.wieder.is_empty(), Button::new("Wiederholen"))
                .clicked()
            {
                self.rueck(true)
            }
        });
        if let Some(t) = &self.stand.vorschlag {
            ui.label(RichText::new("Im Entwurf").font(sem(13.)).color(GUT));
            ui.label(txt(t));
        }
        ui.label(txt(
            "Die Schnellprüfung folgt lokalen Regeln. Für Gespräche gilt die unter „KI einrichten“ gewählte Verbindung.",
        ));
        ui.separator();
        ui.add_space(3.);
        ui.label(bold("Eigene Notiz", 14.));
        let alt = self.stand.clone();
        let resp = ui.add(
            TextEdit::multiline(&mut self.stand.notiz)
                .desired_width(f32::INFINITY)
                .desired_rows(3)
                .char_limit(12000)
                .hint_text("Was soll als Nächstes geprüft werden?"),
        );
        if resp.changed() {
            if !self
                .historie
                .last()
                .is_some_and(|s| s.titel == "Notiz" && self.gesichert != alt)
            {
                self.merke(alt, "Notiz");
            } else {
                self.wieder.clear()
            }
        }
        if self.schmal && ui.button("Zur Arbeitsfläche").clicked() {
            self.details = false;
        }
    }
    fn auswertung(&mut self, ui: &mut Ui) {
        if let Some(i) = crate::auswertung::zeigen(ui, &self.plan) {
            self.plan.aktiv = i;
            self.ansicht = Ansicht::neu();
            self.wahl = self
                .plan
                .teile
                .iter()
                .find(|t| t.geschoss == i)
                .map(|t| t.token.clone());
            self.weg(Seite::Modell);
        }
    }
    fn inhalt(&mut self, ui: &mut Ui, c: &Context) {
        let seite = self.seite;
        if seite == Seite::Pruefung {
            self.messbuch(ui);
            return;
        }
        if seite == Seite::Uebergabe {
            self.uebergabeseite(ui, c);
            return;
        }
        ui.label(txt(format!(
            "{}    /    {}",
            self.plan.name,
            if self.stand.modell.is_some() {
                "Eigenes Aufmaß"
            } else if self.plan.bezug.beispiel {
                "Beispielprojekt"
            } else {
                "KIONOV.plan"
            }
        )));
        let headline = if seite == Seite::Arbeit && !self.plan.bezug.beispiel {
            BEREICH
        } else {
            seite.titel()
        };
        ui.label(title(headline, if self.schmal { 24. } else { 29. }));
        ui.add_space(10.);
        card().show(ui,|ui|{
            ui.set_width(ui.available_width());
            match seite{
                Seite::Pruefung|Seite::Uebergabe=>unreachable!(),
                Seite::Arbeit=>{
                    if !self.plan.bezug.beispiel{
                        ui.horizontal_wrapped(|ui|{
                            if ui.button(if self.stand.modell.is_some(){"Messflächen im Modell zuordnen"}else{"Übergabe und Verlauf"}).clicked(){self.weg(Seite::Uebergabe);}
                            if ui.button("Rechenwerkzeuge …").clicked(){self.rechenwerkzeuge_einrichten();}
                        });
                    }
                    let alt=self.stand.clone();
                    self.stand.fach.zeigen(ui,&self.plan,&mut self.messbilder);
                    if self.stand!=alt{
                        self.stand.vorschlag=None;
                        if !(ui.input(|i|i.pointer.any_down())&&self.historie.last().is_some_and(|s|s.titel=="Fachwerte")&&self.gesichert!=alt){
                           self.merke(alt,"Fachwerte")
                        }else{self.wieder.clear()}
                    }
                    ui.add_space(6.);ui.label(txt(GRENZE));
                }
                Seite::Modell=>self.ansicht.zeichnen(ui,&mut self.plan,&mut self.wahl),
                Seite::Projekt=>{
                    ui.label(title(&self.plan.name,21.));
                    if let Some(m)=&self.stand.modell{
                        textzeile(ui,"Quelle",&crate::ki::anzeigen(&m.herkunft));
                        if !m.adresse.is_empty(){textzeile(ui,"Adresse",&m.adresse);}
                        textzeile(ui,"Projektkennung",&m.id);
                        textzeile(ui,"Geometrie",if m.einheit=="m"{"Meter · Entwurf prüfen"}else{"Relativ · Maßstab offen"});
                        let u=m.uebersicht();
                        ui.label(format!("{} Ebenen · {} Wände · {} Öffnungen · {} Raumtexte",m.ebenen.len(),m.waende.len(),u["oeffnungen"],m.raeume.len()));
                        ui.label(txt(format!("{} Wandhöhen, {} Dicken und {} Öffnungsmaße fehlen.",u["ohneWandhoehe"],u["ohneDicke"],u["ohneOeffnungshoehen"])));
                        ui.label(txt(crate::atelier::messbuch::kurz(m)));
                        for fehler in crate::atelier::bericht::treppen(m).iter().take(6){ui.label(txt(fehler).color(WARNUNG));}
                        if ui.button("Prüfbericht als JSON speichern …").clicked(){
                            if let Some(p)=rfd::FileDialog::new().add_filter("Prüfbericht",&["json"]).set_file_name("Prüfbericht.json").save_file(){
                                let ergebnis=crate::atelier::agentenlauf::schreiben(&p,&crate::atelier::bericht::bericht(m));
                                match ergebnis{
                                    Ok(())=>self.melden("Prüfbericht gesichert.",false),
                                    Err(e)=>self.melden(e,true)
                                }
                                return;
                            }
                        }
                        for lauf in m.protokoll.iter().rev(){
                            ui.collapsing(crate::ki::anzeigen(&lauf.id),|ui|{
                                ui.label(crate::ki::anzeigen(&lauf.auftrag));ui.label(crate::ki::anzeigen(&lauf.antwort));
                                ui.label(txt(format!("{} Originaldateien · {} Modellansichten · Internet {}",lauf.quellen.len(),lauf.ansichten,if lauf.internet{"an"}else{"aus"})));
                                for bild in &lauf.ueberlagerungen {ui.label(txt(format!("Bildvergleich · {}",crate::ki::anzeigen(bild))));}
                                for q in &lauf.suche{ui.label(txt(q));}
                            });
                        }
                        for h in &m.hinweise{ui.label(txt(h));}
                        if ui.button("Zurück zum Modell").clicked(){self.weg(Seite::Modell);}
                        return;
                    }
                    let p=&self.plan;
                    for (n,v) in [("Quelle",if p.bezug.beispiel{"Katalogbeispiel"}else{"KIONOV.plan · Format 2"}),("Projektkennung",p.bezug.projekt_id.as_str()),("Revision",p.bezug.revision.as_str())]{textzeile(ui,n,v);}
                    ui.label(txt("Prüfwert des Stands"));ui.add(Label::new(RichText::new(&p.bezug.digest).monospace().size(12.)).wrap());
                    ui.add_space(8.);
                    ui.horizontal_wrapped(|ui|{
                       if ui.button("PLAN-Datei öffnen").clicked(){self.anfordern(Aktion::Oeffnen(Datei::Plan),c)}
                       if ui.button("Entwurf laden").clicked(){self.anfordern(Aktion::Oeffnen(Datei::Entwurf),c)}
                       if ui.button("Beispiel öffnen").clicked(){self.anfordern(Aktion::Beispiel,c)}
                    });
                    if !self.plan.bezug.beispiel{self.auswertung(ui);}
                    band(ui,"Übernahme und Rückgabe");ui.label(DATEN);
                    ui.label(RUECKGABE);
                    ui.label(txt("Die PLAN-Quelle bleibt schreibgeschützt. Ein eigenes Aufmaß kannst du als neue PLAN-Studie ausgeben. Kontrollierte Änderungen am Bestand benötigen einen passenden PLAN-Auftrag."));
                }
                Seite::Verlauf=>{
                    ui.label("Die letzten 80 lokalen Änderungen bleiben bis zum Projektwechsel oder Schließen verfügbar.");
                    if self.historie.is_empty(){ui.label(txt("Bisher gibt es keine Änderungen im Verlauf."));}
                    for (i,s) in self.historie.iter().enumerate().rev(){ui.separator();ui.label(format!("{:02}    {}",i+1,s.titel));}
                    if ui.button("Zurück zur Arbeit").clicked(){self.weg(Seite::Arbeit)}
                }
                Seite::Hilfe=>{
                    ui.label(title(NAME,20.));ui.label(KURZ);band(ui,"Bedienung");
                    for a in ["Strg+K findet Werkzeuge und Bauteile. Wähle mit den Pfeiltasten und bestätige mit Eingabe. Esc führt zurück.",
                    "Strg+O öffnet ein eigenes Aufmaß (.survey.json) oder eine PLAN-Datei (.kplan). Für einen gebundenen Fachentwurf zuerst denselben PLAN-Stand öffnen.",
                    "Strg+S speichert das Aufmaß. Beim Fortschreiben bleibt der letzte Stand im Ordner SURVEY-Verlauf erhalten. Strg+Z nimmt einen Schritt zurück, Strg+Y wiederholt ihn.",
                    "Im Messbuch vergleichst du Zeichnung, Messung und unabhängige Kontrolle. Erst die Vorschau zeigt, was eine Änderung bewirkt. Unter Übergabe verbindest du Aufmaß und Messlauf oder bereitest den Entwurf für PLAN vor.",
                    "Ziehe Bilder oder Videos auf deine Zeichenfläche. Strg+J öffnet den KI-Agenten. Anhänge und Auftrag kannst du vor dem Senden prüfen.",
                    "Im Grundriss wählst du ein Geschoss. In 3D drehst du mit der linken Maustaste und zoomst mit dem Mausrad. Pos1 passt das Modell ein.",
                    "Unter Lage vergleichst du den Entwurf mit der Karte. Original zeigt das zugehörige Bild. Die Belege kannst du in einem Ordner Belege neben dem Aufmaß ablegen."]{ui.label(a);}
                    band(ui,"Daten und Grenzen");ui.label(GRENZE);ui.label("Unter Datei → KI einrichten wählst du den Empfänger für Aufträge, Modellkontext und ausgewählte Belege. Internet steuert bei ChatGPT die Websuche und die öffentlichen Geodienste. Bei eigenen Modellen kannst du den Kartenabruf separat einschalten. Keine automatische Freigabe.");
                    if ui.button("Zurück").clicked(){self.weg(self.letzte)}
                }
            }
        });
        if self.schmal {
            ui.add_space(10.);
            if primary(ui, "Auswahl und KI-Agent anzeigen").clicked() {
                self.details = true
            }
        }
    }
    fn zeichnen(&mut self, c: &Context) {
        self.import();
        if self.stand.modell.is_some() {
            self.synchronisieren();
        }
        self.schmal = c.screen_rect().width() < 1090.;
        if c.input(|i| i.viewport().close_requested()) && !self.exit_ok && self.offen() {
            c.send_viewport_cmd(ViewportCommand::CancelClose);
            self.einrichtung = None;
            self.bestaetigung = Some(Aktion::Schliessen);
        }
        // Einige Zeichenwerkzeuge lesen die Tastatur direkt. Während der Einrichtung
        // gehören auch Eingabetaste, Einfügen und Esc allein dem Dialog.
        let ereignisse = self
            .einrichtung
            .is_some()
            .then(|| c.input_mut(|i| std::mem::take(&mut i.events)));
        let block = self.einrichtung.is_some()
            || self.suche.offen
            || self.pfad.is_some()
            || self.bestaetigung.is_some()
            || self.auftrag.is_some();
        if !block {
            let command = |k| c.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
            if command(Key::J) {
                self.agent_oeffnen();
            }
            if command(Key::K) {
                self.suchstart(c)
            }
            if command(Key::O) {
                self.anfordern(Aktion::Oeffnen(Datei::Plan), c)
            }
            if command(Key::S) {
                if let Some(id) = c.memory(|m| m.focused()) {
                    c.memory_mut(|m| m.surrender_focus(id));
                }
                self.sichern_nach_eingabe = true;
            }
            if !c.wants_keyboard_input() {
                if command(Key::Z) {
                    self.rueck(false)
                }
                if command(Key::Y) {
                    self.rueck(true)
                }
            }
            if c.input(|i| i.key_pressed(Key::F1)) {
                self.weg(Seite::Hilfe)
            }
            if c.input(|i| i.key_pressed(Key::Escape)) {
                if self.seite == Seite::Modell && self.abbruch(c) {
                } else if self.details {
                    self.details = false
                } else if self.hinweis.is_some() {
                    self.hinweis = None
                } else {
                    self.weg(self.letzte)
                }
            }
            let drop = c.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>()
            });
            let projekt = drop.iter().find(|p| {
                p.extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("kplan") || ext.eq_ignore_ascii_case("json")
                })
            });
            if let Some(p) = projekt {
                self.anfordern(Aktion::Pfad(p.to_owned()), c)
            } else if !drop.is_empty() && !self.bildablage(&drop) {
                let alt = self.stand.clone();
                self.stand.fach.sichten(drop.iter().map(|p| p.as_path()));
                self.stand.vorschlag = None;
                self.merke(alt, "Aufnahmen sichten");
                self.weg(Seite::Arbeit);
            }
        }
        self.kopf(c);
        self.fuss(c);
        self.nav(c);
        if self.seite == Seite::Modell && !self.ansicht.liste && !self.ansicht.raum {
            self.cad(c);
        } else {
            if !self.schmal && !matches!(self.seite, Seite::Pruefung | Seite::Uebergabe) {
                self.details = false;
                SidePanel::right("auswahl")
                    .resizable(false)
                    .exact_width((c.screen_rect().width() * 0.247).clamp(340., 430.))
                    .frame(
                        Frame::new()
                            .fill(WHITE)
                            .inner_margin(Margin::symmetric(20, 21)),
                    )
                    .show(c, |ui| {
                        ScrollArea::vertical()
                            .id_salt(("details", self.seite as u8))
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.seitenleiste(ui));
                    });
            }
            CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(PAPER)
                        .inner_margin(if self.schmal { 12 } else { 22 }),
                )
                .show(c, |ui| {
                    if let Some((text, err)) = self.hinweis.clone() {
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .small_button("×")
                                .on_hover_text("Hinweis schließen")
                                .clicked()
                            {
                                self.hinweis = None;
                            }
                            ui.label(RichText::new(text).size(13.).color(if err {
                                RED
                            } else {
                                GUT
                            }));
                        });
                    }
                    ScrollArea::vertical()
                        .id_salt(("arbeitsflaeche", self.seite as u8, self.details))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if self.details
                                && !matches!(self.seite, Seite::Pruefung | Seite::Uebergabe)
                            {
                                self.seitenleiste(ui)
                            } else {
                                self.inhalt(ui, c)
                            }
                        });
                });
        }
        if std::mem::take(&mut self.sichern_nach_eingabe) {
            self.sichern(c);
        }
        if self.suche.offen {
            self.suche(c)
        }
        if let Some(a) = self.bestaetigung.clone() {
            let ask = Modal::new(Id::new("schutz")).show(c, |ui| {
                ui.set_width((c.screen_rect().width()-60.).clamp(245., 462.));
                ui.label(title("Ungesicherte Änderungen", 20.));
                let messung=self.messplatz.offen();
                let text=if messung {
                    "Im Messbuch gibt es eine offene Eingabe. Prüfe sie vor dem Speichern oder verwirf alle ungesicherten Änderungen."
                } else if matches!(a,Aktion::Schliessen) {
                    "Möchtest du den aktuellen Entwurf vor dem Schließen speichern?"
                } else {
                    "Möchtest du den aktuellen Entwurf vor dem Wechsel speichern?"
                };
                ui.label(text);
                ui.add_space(6.);
                ui.horizontal_wrapped(|ui|{
                    let name=if messung{"Zum Messbuch"}else if matches!(a, Aktion::Schliessen){"Speichern und schließen"}else{"Speichern und weiter"};
                    if primary(ui,name).clicked() {
                        self.sichern_und_weiter(a.clone(),c);
                    }
                    if ui.button("Verwerfen").on_hover_text("Alle ungesicherten Änderungen verwerfen").clicked(){
                        self.bestaetigung=None;
                        self.start(a,c);
                    }
                    if ui.button("Zurück").clicked() { self.bestaetigung=None; }
                });
            });
            if ask.should_close() {
                self.bestaetigung = None;
            }
        }
        if let Some(job) = &self.auftrag {
            Modal::new(Id::new("laden")).show(c, |ui| {
                ui.label("PLAN-Stand wird gelesen und geprüft …");
                if ui.button("Abbrechen").clicked() || c.input(|i| i.key_pressed(Key::Escape)) {
                    job.stop.store(true, Ordering::Relaxed)
                }
            });
        }
        if let Some((art, pfad, danach)) = &mut self.pfad {
            let art = *art;
            let response = Modal::new(Id::new("pfad")).show(c, |ui| {
                ui.set_width(460.);
                ui.label(match art {
                    Datei::Plan => "Pfad zu .survey.json oder .kplan",
                    Datei::Entwurf => "Pfad zur Entwurfsdatei",
                    Datei::Speichern => "Neuer Dateiname (.json)",
                });
                ui.text_edit_singleline(pfad);
                if ui.button("Bestätigen").clicked() {
                    Some(Some(PathBuf::from(pfad.trim())))
                } else if ui.button("Abbrechen").clicked() {
                    Some(None)
                } else {
                    None
                }
            });
            if response.should_close() {
                self.pfad = None
            } else if let Some(path) = response.inner {
                let aktion = danach.take();
                self.pfad = None;
                if let Some(p) = path {
                    self.datei(art, &p, c);
                    if let Some(a) = aktion.filter(|_| !self.offen() && self.auftrag.is_none()) {
                        self.start(a, c);
                    }
                }
            }
        }
        if let Some(events) = ereignisse {
            c.input_mut(|i| i.events = events);
        }
        self.ki_dialog(c);
    }
    fn capture(&mut self, c: &Context) {
        let Some(path) = self.capture.as_ref() else {
            return;
        };
        if self.einrichtung.as_ref().is_some_and(|d| d.wartet())
            || self.platz.belege.wartet() && !self.platz.im_vergleich()
            || self.platz.laedt_vergleich()
        {
            return;
        }
        self.frame += 1;
        if self.frame == 5 {
            c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
        }
        if let Some(image) = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) {
            let bytes = image
                .pixels
                .iter()
                .flat_map(|x| x.to_array())
                .collect::<Vec<_>>();
            let mut f = std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(path)
                .expect("Neuer Ausgabepfad für die Sichtprobe");
            image::ImageEncoder::write_image(
                image::codecs::png::PngEncoder::new(&mut f),
                &bytes,
                image.width() as u32,
                image.height() as u32,
                image::ExtendedColorType::Rgba8,
            )
            .expect("Sichtprobe schreiben");
            self.exit_ok = true;
            self.capture = None;
            c.send_viewport_cmd(ViewportCommand::Close);
        } else if self.frame > 400 {
            panic!("Keine Antwort auf den Bildabruf")
        }
        c.request_repaint();
    }
}
impl eframe::App for App {
    #[cfg(feature = "produktfilm")]
    fn raw_input_hook(&mut self, _c: &Context, input: &mut RawInput) {
        if let Some(film) = &mut self.film {
            film.eingabe(input);
        }
    }
    fn update(&mut self, c: &Context, _: &mut eframe::Frame) {
        self.zeichnen(c);
        #[cfg(feature = "produktfilm")]
        if let Some(film) = &mut self.film {
            if film.bild(c) {
                self.exit_ok = true;
                c.send_viewport_cmd(ViewportCommand::Close);
            }
            return;
        }
        self.capture(c)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn test_frame(ctx: &Context, app: &mut App, w: f32, h: f32, events: Vec<Event>) -> usize {
        let frame = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                events,
                ..Default::default()
            },
            |c| {
                app.zeichnen(c);
                let r = c.used_rect();
                assert!(
                    r.is_finite() && r.left() >= -2. && r.right() <= w + 2.,
                    "Ungültiges Layout bei {w} auf {} bei {:?}",
                    app.seite.titel(),
                    r
                );
            },
        );
        frame.shapes.len()
    }
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/module/ansicht3d/tests/hilfen/auswahl.rs"
    ));

    #[test]
    fn aufmass_3d_fenster_auswaehlen_bearbeiten_und_stand_wechseln() {
        use crate::atelier::zeichnung::Sicht;
        let c = Context::default();
        let (p, s) = entwurf::atelierhaus().unwrap();
        let mut app = App::neu(&c, p, false, None);
        app.startansicht(Some(s), Sicht::Raum, None, false);
        for (w, h) in [(1440., 900.), (1280., 720.), (720., 620.)] {
            for _ in 0..2 {
                test_frame(&c, &mut app, w, h, vec![]);
            }
            let a = app.platz.blatt.gemeinsam.ansicht_test();
            let m = a.sichtbar();
            let (bild, r) = a.viewer.bildstand(m).unwrap();
            let szene = m.szene();
            let index = ansicht3d::treffer::Index::neu(&szene);
            let (pos, id) = (4..96)
                .flat_map(|j| (4..96).map(move |i| (i, j)))
                .find_map(|(i, j)| {
                    let pos = r.lerp_inside(vec2(i as f32 / 100., j as f32 / 100.));
                    let treffer = bild.hit(pos - r.min);
                    let k = m.kennung(treffer)?;
                    let id = k.id.strip_prefix("oeffnung/")?;
                    let (nr, _, punkt) =
                        index.punkt(&szene, bild, (pos - r.min) * bild.ss as f32, None, true);
                    (punkt.is_some() && nr == treffer).then_some((pos, id.to_string()))
                })
                .expect("Sichtbare Öffnung");
            let digest = a.paket().staende["survey"].pruefwert.clone();
            for pressed in [true, false] {
                test_frame(
                    &c,
                    &mut app,
                    w,
                    h,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
            let b = &app.platz.blatt;
            let (i, j) = (b.wand.unwrap(), b.loch.unwrap());
            let m = app.stand.modell.as_ref().unwrap();
            assert_eq!(m.waende[i].oeffnungen[j].id, id);
            assert_eq!(m.waende[i].ebene, b.ebene);
            assert!(!app.offen());
            app.platz.blatt.ansicht(Sicht::Schnitt);
            test_frame(&c, &mut app, w, h, vec![]);
            let alt = app.stand.clone();
            let o = &mut app.stand.modell.as_mut().unwrap().waende[i].oeffnungen[j];
            o.hoehe = Some(o.hoehe.unwrap() - 0.05);
            app.merke(alt, "Höhe");
            app.platz.blatt.ansicht(Sicht::Raum);
            test_frame(&c, &mut app, w, h, vec![]);
            let a = app.platz.blatt.gemeinsam.ansicht_test();
            assert_ne!(a.paket().staende["survey"].pruefwert, digest);
            assert_eq!(a.viewer.gruppe, Some(format!("oeffnung/{id}")));
            app.rueck(false);
            app.platz.panel = Panel::Zu;
            test_frame(&c, &mut app, w, h, vec![]);
            assert_eq!(
                app.platz.blatt.gemeinsam.ansicht_test().paket().staende["survey"].pruefwert,
                digest
            );
            assert!(!app.offen());
        }
    }

    #[test]
    fn plan_3d_bauteil_ins_richtige_geschoss_und_zurueck() {
        let c = Context::default();
        let mut app = App::neu(&c, Plan::beispiel(), false, None);
        let offen = app.offen();
        app.plan_3d();
        assert!(app.ansicht.raum && !app.ansicht.liste);
        for (w, h) in [(1440., 900.), (1280., 720.), (720., 620.)] {
            for _ in 0..2 {
                test_frame(&c, &mut app, w, h, vec![]);
            }
            let a = app
                .ansicht
                .fenster
                .ansicht()
                .expect("3D-Ansicht im Modellbereich");
            let (pos, token) = sichtbares_bauteil(a, app.wahl.as_deref());
            let ziel = app
                .plan
                .teile
                .iter()
                .find(|t| t.token == token)
                .unwrap()
                .geschoss;
            for pressed in [true, false] {
                let events = vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ];
                test_frame(&c, &mut app, w, h, events);
            }
            assert_eq!(app.wahl.as_ref(), Some(&token));
            assert_eq!(app.plan.aktiv, ziel);
            app.ansicht.raum = false;
            test_frame(&c, &mut app, w, h, vec![]);
            assert_eq!(app.wahl.as_ref(), Some(&token));
            app.plan_3d();
            test_frame(&c, &mut app, w, h, vec![]);
            let a = app.ansicht.fenster.ansicht().unwrap();
            assert_eq!(a.viewer.gruppe.as_ref(), Some(&token));
        }
        assert_eq!(app.offen(), offen);
        app.plan.bezug.digest.push('0');
        test_frame(&c, &mut app, 1280., 720., vec![]);
        assert!(app.ansicht.fenster.ansicht().is_none());
    }

    #[test]
    fn fenster_und_navigation() {
        for (w, h) in [(1440., 900.), (1280., 720.), (980., 680.), (720., 620.)] {
            let c = Context::default();
            let mut app = App::neu(&c, Plan::beispiel(), false, None);
            for z in [
                Seite::Arbeit,
                Seite::Pruefung,
                Seite::Uebergabe,
                Seite::Projekt,
                Seite::Modell,
                Seite::Verlauf,
                Seite::Hilfe,
            ] {
                app.weg(z);
                assert!(test_frame(&c, &mut app, w, h, vec![]) > 10);
                test_frame(&c, &mut app, w, h, vec![]);
            }
            app.weg(Seite::Arbeit);
            app.stand
                .fach
                .sichten(std::iter::once(std::path::Path::new("Bestand.xyz")));
            test_frame(&c, &mut app, w, h, vec![]);
            app.menu = Menu::Symbole;
            app.details = true;
            test_frame(&c, &mut app, w, h, vec![]);
        }
    }
    #[test]
    fn suche_und_rueckweg() {
        let c = Context::default();
        let mut app = App::neu(&c, Plan::beispiel(), false, None);
        app.suchstart(&c);
        app.suche.wort = "fehlt-vollstaendig".into();
        assert!(app.treffer().is_empty());
        app.suche.wort = " UZ-04 ".into();
        assert_eq!(app.treffer()[0].2, app.plan.index("UZ-04"));
        let key = |key| Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        test_frame(&c, &mut app, 1280., 720., vec![]);
        test_frame(&c, &mut app, 1280., 720., vec![key(Key::Enter)]);
        assert_eq!(app.seite, Seite::Modell);
        assert_eq!(app.wahl.as_deref(), Some("UZ-04"));
        app.suchstart(&c);
        test_frame(&c, &mut app, 1280., 720., vec![]);
        test_frame(&c, &mut app, 1280., 720., vec![key(Key::Escape)]);
        assert!(!app.suche.offen);
    }
    #[test]
    fn projektansicht_ohne_beispieldaten() {
        let c = Context::default();
        let mut p = Plan::beispiel();
        p.bezug.beispiel = false;
        p.name = "Neuer Stand".into();
        p.bezug.revision = "Revision 42".into();
        p.teile.clear();
        let mut app = App::neu(&c, p, false, None);
        assert_eq!(app.seite, Seite::Modell);
        for z in [Seite::Projekt, Seite::Arbeit, Seite::Modell] {
            app.weg(z);
            test_frame(&c, &mut app, 1280., 720., vec![]);
        }
        app.pruefvorschlag();
        assert!(app.stand.markierung.is_none());
        assert_eq!(
            app.stand.vorschlag.as_deref(),
            Some(fach::pruefe(&app.plan).as_str())
        );
    }
    #[test]
    fn eigener_entwurf_suche_auswahl_und_ablage() {
        use crate::atelier::{Modell, Oeffnung, Wand};
        let c = Context::default();
        let mut m = Modell::neu();
        m.waende.push(Wand {
            id: "Süd".into(),
            a: [1., 2.],
            b: [8., 2.],
            hoehe: Some(3.),
            oeffnungen: vec![Oeffnung {
                id: "F-07".into(),
                art: "Fenster".into(),
                ab: 2.,
                breite: 1.6,
                hoehe: Some(1.7),
                bruestung: Some(0.8),
                ..Default::default()
            }],
            ..Default::default()
        });
        let mut app = App::neu(&c, m.plan(), false, None);
        app.lade_modell(m);
        for (w, h) in [(720., 620.), (1280., 720.), (1440., 900.)] {
            app.bauteil_zeigen(0, Some(0), true);
            test_frame(&c, &mut app, w, h, vec![]);
            for seite in [Seite::Pruefung, Seite::Uebergabe, Seite::Modell] {
                app.weg(seite);
                test_frame(&c, &mut app, w, h, vec![]);
            }
        }
        assert!(app.bildablage(&[PathBuf::from("synthetisch.jpg")]));
        assert!(!app.bildablage(&[PathBuf::from("Wolke.e57")]));
        assert!(!app.offen());
        app.suchstart(&c);
        app.suche.wort = "F-07".into();
        assert!(app.befehle()[0].starts_with("Fenster F-07"));
        test_frame(&c, &mut app, 1280., 720., vec![]);
        test_frame(
            &c,
            &mut app,
            1280.,
            720.,
            vec![Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert_eq!(
            (app.platz.blatt.wand, app.platz.blatt.loch),
            (Some(0), Some(0))
        );
        assert!(!app.suche.offen);
        assert!(!app.offen());
    }
    #[test]
    fn sichern_bevor_das_projekt_wechselt() {
        let c = Context::default();
        let m = crate::atelier::messbuch::tests::wand();
        let mut a = App::neu(&c, m.plan(), false, None);
        let ordner = std::env::temp_dir().join(format!("{}-wechsel", m.id));
        std::fs::create_dir(&ordner).unwrap();
        let ziel = ordner.join("Stand.survey.json");
        a.lade_modell(m);
        a.datei(Datei::Speichern, &ziel, &c);
        let alt = a.gesichert.clone();
        a.stand.notiz = "Teständerung".into();
        a.anfordern(Aktion::Neu, &c);
        assert!(a.bestaetigung.is_some());
        test_frame(&c, &mut a, 720., 620., vec![]);
        // Eine abweichende Datei darf den Wechsel nie freischalten.
        a.dateiname = Some(ordner.join("unbekannt.json"));
        a.sichern_und_weiter(Aktion::Neu, &c);
        assert!(a.offen());
        assert_eq!(a.stand.notiz, "Teständerung");
        a.dateiname = Some(ziel.clone());
        a.sichern_und_weiter(Aktion::Neu, &c);
        assert!(!a.offen() && a.dateiname.is_none());
        assert_eq!(
            entwurf::eigen(&ziel).unwrap().unwrap().1.notiz,
            "Teständerung"
        );
        let vorher = std::fs::read_dir(ordner.join("SURVEY-Verlauf"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(entwurf::eigen(&vorher).unwrap().unwrap().1, alt);
        std::fs::remove_file(vorher).unwrap();
        std::fs::remove_file(ziel).unwrap();
        std::fs::remove_dir(ordner.join("SURVEY-Verlauf")).unwrap();
        std::fs::remove_dir(ordner).unwrap();
    }
    #[test]
    fn pruefvorschlag_und_aufgabenschutz() {
        let c = Context::default();
        let mut app = App::neu(&c, Plan::beispiel(), true, None);
        app.stand.notiz = "Eigene Notiz".into();
        let alt = app.stand.clone();
        app.pruefvorschlag();
        let neu = app.stand.clone();
        assert_ne!(alt, neu);
        assert!(app.offen());
        app.anfordern(Aktion::Beispiel, &c);
        assert!(app.bestaetigung.is_some());
        app.rueck(false);
        assert_eq!(app.stand, alt);
        app.rueck(true);
        assert_eq!(app.stand, neu);
    }
}
