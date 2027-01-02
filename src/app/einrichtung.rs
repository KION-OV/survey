//! Lokale Rechenwerkzeuge und optionale KI-Verbindung. Der Dialog arbeitet
//! unabhängig vom Projekt. Die beiden Entscheidungen bleiben getrennt.
mod diagnose;
mod installation;
mod prozess;
mod wechsel;
mod werkzeuge;
use super::*;
use crate::{
    atelier::agentenlauf::{self, client},
    ki::{self, Anbieter, Verbindung, Ziel, Zugang},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Art {
    Konto,
    Anmelden,
    Liste,
    Probe,
}

struct Pruefung {
    art: Art,
    stop: Arc<AtomicBool>,
    rx: Receiver<Result<Vec<String>, String>>,
}
impl Drop for Pruefung {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
pub(super) struct Einrichtung {
    start: bool,
    werkzeuge: Option<werkzeuge::Dialog>,
    sichtprobe: bool,
    anbieter: Anbieter,
    lokal: Ziel,
    server: Ziel,
    modelle: Vec<String>,
    pruefung: Option<Pruefung>,
    hinweis: Option<(String, Color32)>,
    konto: Option<Result<(), String>>,
    fehler: Option<String>,
    speichern: bool,
    vergessen: bool,
    hat_profile: bool,
    schliessen: bool,
}

impl Einrichtung {
    pub(super) fn initial(interaktiv: bool) -> (Verbindung, Option<Self>) {
        if !interaktiv || cfg!(test) {
            return (Verbindung::default(), None);
        }
        match Verbindung::laden() {
            Ok(Some(ki)) => {
                let fenster = ki
                    .bereit()
                    .err()
                    .filter(|_| ki.aktiv())
                    .map(|e| Self::neu(&ki, false, Some(e)));
                (ki, fenster)
            }
            v => (
                Verbindung::default(),
                Some(Self::neu(&Verbindung::chatgpt(), true, v.err())),
            ),
        }
    }
    fn neu(v: &Verbindung, start: bool, fehler: Option<String>) -> Self {
        let ziel = |art| v.ziel.as_ref().filter(|_| v.anbieter == art).cloned();
        let profile = if start {
            ki::Profile::default()
        } else {
            ki::Profile::vormerken()
        };
        let hat_profile = profile.server.is_some() || profile.lokal.is_some();
        Self {
            anbieter: v.anbieter,
            start,
            werkzeuge: None,
            sichtprobe: false,
            lokal: ziel(Anbieter::Lokal)
                .or(profile.lokal)
                .unwrap_or_else(Ziel::lokal),
            server: ziel(Anbieter::Server)
                .or(profile.server)
                .unwrap_or_else(|| Ziel {
                    bilder: true,
                    ..Default::default()
                }),
            pruefung: None,
            modelle: vec![],
            hinweis: None,
            konto: None,
            fehler,
            speichern: false,
            vergessen: false,
            hat_profile,
            schliessen: false,
        }
    }
    fn entwurf(&self) -> Verbindung {
        Verbindung {
            anbieter: self.anbieter,
            ziel: match self.anbieter {
                Anbieter::Lokal => Some(self.lokal.clone()),
                Anbieter::Server => Some(self.server.clone()),
                _ => None,
            },
        }
    }
    fn pruefen(&mut self, ctx: &Context, art: Art) {
        self.fehler = None;
        self.hinweis = None;
        let v = self.entwurf();
        if matches!(art, Art::Liste | Art::Probe) {
            if let Err(e) = v.normalisiert(art == Art::Probe) {
                self.fehler = Some(e);
                return;
            }
        }
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        self.pruefung = Some(Pruefung {
            art,
            stop: stop.clone(),
            rx,
        });
        let c = ctx.clone();
        std::thread::spawn(move || {
            let r = match art {
                Art::Konto => agentenlauf::konto(&stop).map(|_| vec![]),
                Art::Anmelden => agentenlauf::anmelden(&stop).map(|_| vec![]),
                Art::Liste => client::modelle(&v, &stop),
                Art::Probe => client::probe(&v, &stop).map(|_| vec![]),
            };
            let _ = tx.send(r);
            c.request_repaint();
        });
    }
    pub(super) fn wartet(&self) -> bool {
        self.pruefung.is_some()
            || self
                .werkzeuge
                .as_ref()
                .is_some_and(werkzeuge::Dialog::wartet)
    }
    fn aktualisieren(&mut self) {
        let Some(p) = &self.pruefung else {
            return;
        };
        let art = p.art;
        let result = match p.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Disconnected) => Err("Prüfung unterbrochen.".into()),
            Err(mpsc::TryRecvError::Empty) => return,
        };
        self.pruefung = None;
        match art {
            Art::Konto | Art::Anmelden => self.konto = Some(result.map(|_| ())),
            Art::Liste | Art::Probe => {
                match result {
                    Ok(ids) if art == Art::Liste => {
                        self.hinweis=Some((format!("{} Modelle verfügbar. Die gewünschte Kennung aus der Liste wählen.",ids.len()),GUT));
                        self.modelle = ids;
                    }
                    Ok(_) => self.hinweis = Some((
                        "Text und JSON-Antwort geprüft. Bild, Ton und Werkzeuge bleiben ungeprüft."
                            .into(),
                        GUT,
                    )),
                    Err(e) => self.fehler = Some(e),
                }
            }
        }
    }
    fn auswahl(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let breite = (ui.available_width() - 3. * ui.spacing().item_spacing.x) / 4.;
            for (art, titel) in [
                (Anbieter::ChatGpt, "ChatGPT"),
                (Anbieter::Lokal, "Dieser Rechner"),
                (Anbieter::Server, "Modellserver"),
                (Anbieter::Aus, "Ohne KI"),
            ] {
                let aktiv = art == self.anbieter;
                let b = Button::new(bold(titel, 13.).color(if aktiv { TEAL } else { INK }))
                    .fill(if aktiv { SOFT } else { WHITE })
                    .stroke(Stroke::new(1.0_f32, if aktiv { TEAL } else { EDGE }));
                if ui.add_sized([breite, 39.], b).clicked() && !aktiv {
                    self.anbieter = art;
                    self.pruefung = None;
                    self.modelle.clear();
                    self.hinweis = None;
                    self.fehler = None;
                }
            }
        });
    }
    fn chatgpt(&mut self, ui: &mut Ui) {
        ui.label(bold("Mit ChatGPT arbeiten", 16.));
        ui.label(crate::sprache::t("Mit deinem ChatGPT-Konto nutzt der KI-Agent GPT-6.3 für Pläne, Fotos, Videos und Fragen zum Aufmaß."));
        ui.add_space(4.);
        if self.konto.is_none() && self.pruefung.is_none() && !cfg!(test) {
            self.pruefen(ui.ctx(), Art::Konto);
        }
        if self.pruefung.is_none() {
            match &self.konto {
                Some(Ok(_)) => {
                    ui.label(bold("Mit ChatGPT angemeldet", 14.).color(GUT));
                    ui.label(txt("SURVEY verwendet deine bestehende Anmeldung. Du brauchst keinen API-Schlüssel."));
                }
                Some(Err(e)) => {
                    ui.label(txt(e).color(WARNUNG));
                    if ui
                        .button(crate::sprache::t("Mit ChatGPT anmelden …"))
                        .clicked()
                    {
                        self.pruefen(ui.ctx(), Art::Anmelden);
                    }
                    ui.label(txt("Die Anmeldung öffnet sich im Browser. Dafür muss die Codex CLI auf diesem Rechner verfügbar sein."));
                }
                None => {}
            }
            if ui
                .link(crate::sprache::t("Anmeldung erneut prüfen"))
                .clicked()
            {
                self.pruefen(ui.ctx(), Art::Konto);
            }
        }
    }

    fn modellserver(&mut self, ui: &mut Ui) {
        let lokal = self.anbieter == Anbieter::Lokal;
        ui.label(txt(if lokal {
            crate::sprache::t("Lokalen Dienst mit OpenAI-kompatibler API starten und seine Adresse angeben.")
        } else {
            crate::sprache::t("OpenAI-kompatiblen Server eintragen. Du kannst die Verbindung auch offline speichern.")
        }));
        let z = if lokal {
            &mut self.lokal
        } else {
            &mut self.server
        };
        let mut liste = false;
        let mut probe = false;
        let vorher = z.clone();
        ui.spacing_mut().interact_size.y = 30.;
        ui.horizontal(|ui| {
            ui.add_sized([86., 30.], Label::new(bold("Adresse", 13.)));
            if ui
                .add(
                    TextEdit::singleline(&mut z.adresse)
                        .desired_width(ui.available_width())
                        .char_limit(1024)
                        .hint_text(if lokal {
                            "http://127.0.0.1:11434/v1"
                        } else {
                            "https://mein-server.example/v1"
                        }),
                )
                .changed()
            {
                z.adresswechsel();
                self.modelle.clear();
            }
        });
        let basis = ki::basis(&z.adresse, lokal);
        let klar = matches!(&basis, Ok((_, true)));
        if klar {
            ui.checkbox(
                &mut z.http_erlaubt,
                crate::sprache::t("Unverschlüsseltes HTTP im eigenen Netz ohne Schlüssel erlauben"),
            );
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.add_sized([86., 29.], Label::new(bold("Zugang", 13.)));
                ComboBox::from_id_salt("ki-zugang")
                    .width(152.)
                    .selected_text(match z.zugang {
                        Zugang::Frei => crate::sprache::t("Ohne Schlüssel"),
                        Zugang::Sitzung => crate::sprache::t("Für diese Sitzung"),
                        Zugang::Umgebung => crate::sprache::t("Umgebungsvariable"),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut z.zugang,
                            Zugang::Frei,
                            crate::sprache::t("Ohne Schlüssel"),
                        );
                        ui.selectable_value(
                            &mut z.zugang,
                            Zugang::Sitzung,
                            crate::sprache::t("Für diese Sitzung"),
                        );
                        ui.selectable_value(
                            &mut z.zugang,
                            Zugang::Umgebung,
                            crate::sprache::t("Umgebungsvariable"),
                        );
                    });
                match z.zugang {
                    Zugang::Sitzung => {
                        ui.add(
                            TextEdit::singleline(&mut z.schluessel)
                                .password(true)
                                .hint_text(crate::sprache::t("API-Schlüssel"))
                                .id_salt(("ki-token", &z.adresse))
                                .char_limit(8192)
                                .desired_width(ui.available_width()),
                        );
                    }
                    Zugang::Umgebung => {
                        ui.label(txt("SURVEY_AI_API_KEY"));
                    }
                    Zugang::Frei => {}
                }
            });
        }
        if z.zugang != Zugang::Sitzung {
            z.schluessel.clear();
        }
        ui.horizontal(|ui| {
            ui.add_sized([86., 30.], Label::new(bold("Modell", 13.)));
            let mit_liste = !self.modelle.is_empty();
            let breite = (ui.available_width() - if mit_liste { 237. } else { 140. }).max(145.);
            ui.add(
                TextEdit::singleline(&mut z.modell)
                    .desired_width(breite)
                    .char_limit(128)
                    .hint_text(crate::sprache::t("Modellkennung")),
            );
            if mit_liste {
                ComboBox::from_id_salt("ki-liste")
                    .width(87.)
                    .selected_text(crate::sprache::t("Auswahl"))
                    .show_ui(ui, |ui| {
                        ui.set_max_width(360.);
                        for id in &self.modelle {
                            ui.selectable_value(&mut z.modell, id.clone(), ki::anzeigen(id));
                        }
                    });
            }
            liste = ui
                .button(crate::sprache::t("Modelle laden"))
                .on_hover_text(crate::sprache::t(
                    "Ruft nur die Modellliste über GET /models ab.",
                ))
                .clicked();
        });
        ui.horizontal_wrapped(|ui| {
            ui.add_sized([86., 27.], Label::new(bold("Eingaben", 13.)));
            ui.label(txt("Text"));
            ui.checkbox(&mut z.bilder, crate::sprache::t("Bilder"));
            ui.add_enabled(z.bilder, Checkbox::new(&mut z.ton, "Ton"))
                .on_hover_text(crate::sprache::t(
                    "Audio im WAV-Format. Du wählst die Tonspur je Videoauftrag.",
                ));
            ui.add_enabled(z.bilder, Checkbox::new(&mut z.werkzeuge, "Videoleser"))
                .on_hover_text(crate::sprache::t(
                    "Erfordert Funktionsaufrufe für ausgewählte Filmabschnitte.",
                ));
        });
        ui.collapsing(crate::sprache::t("Antwortformat und Länge"), |ui| {
            ui.checkbox(
                &mut z.schema,
                crate::sprache::t("JSON-Schema für Aufmaßdialog und Begehung mitsenden"),
            );
            ui.horizontal(|ui| {
                ui.label(crate::sprache::t("Ausgabelimit"));
                ui.add(DragValue::new(&mut z.limit).range(0..=131072).speed(32.));
                ui.label(txt("Token · 0 übernimmt die Servervorgabe"));
            });
        });
        ui.horizontal_wrapped(|ui| {
            probe = ui.button(crate::sprache::t("Verbindung prüfen")).clicked();
            ui.label(txt("Sendet eine kurze Textprobe ohne Projektdaten."));
        });
        if vorher != *z {
            self.fehler = None;
            self.hinweis = None;
            if vorher.zugang != z.zugang || vorher.schluessel != z.schluessel {
                self.modelle.clear();
            }
        }
        if !z.adresse.trim().is_empty() {
            match basis {
                Ok((adresse, _)) => {
                    ui.label(
                        txt(crate::sprache::satz!("Ziel · {adresse}/chat/completions"))
                            .color(if klar { WARNUNG } else { SUB }),
                    );
                }
                Err(e) => {
                    ui.label(txt(e).color(WARNUNG));
                }
            }
        }
        if liste || probe {
            self.pruefen(ui.ctx(), if liste { Art::Liste } else { Art::Probe });
        }
    }

    fn inhalt(&mut self, ui: &mut Ui) {
        ui.add_enabled_ui(self.pruefung.is_none(),|ui|{
            ui.set_width(ui.available_width());
            match self.anbieter{
                Anbieter::ChatGpt=>self.chatgpt(ui),
                Anbieter::Lokal|Anbieter::Server=>self.modellserver(ui),
                Anbieter::Aus=>{
                    ui.label(bold("Ohne KI arbeiten",16.));
                    ui.label(crate::sprache::t("Du kannst zeichnen, Aufnahmen verwalten, Messwerte prüfen und deine Entwürfe speichern. Der KI-Agent bleibt ausgeschaltet."));
                    if self.hat_profile {
                        ui.checkbox(&mut self.vergessen,crate::sprache::t("Gespeicherte Modelladressen und Kennungen vergessen"));
                        ui.label(txt("Die ChatGPT-Anmeldung bleibt erhalten."));
                    }
                }
            }
        });
        if let Some(p) = &self.pruefung {
            let text = match p.art {
                Art::Konto => "ChatGPT-Anmeldung prüfen …",
                Art::Anmelden => "Bitte im Browser anmelden …",
                Art::Liste => "Modellliste laden …",
                Art::Probe => "Modellantwort prüfen …",
            };
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(crate::sprache::t(text));
                if ui.button(crate::sprache::t("Abbrechen")).clicked() {
                    self.pruefung = None;
                    self.hinweis = Some(("Vorgang abgebrochen.".into(), SUB));
                    if self.anbieter == Anbieter::ChatGpt && self.konto.is_none() {
                        self.konto = Some(Err("Anmeldung noch nicht geprüft.".into()));
                    }
                }
            });
        }
        if let Some((text, farbe)) = &self.hinweis {
            ui.label(txt(text).color(*farbe));
        }
        if let Some(e) = &self.fehler {
            ui.label(txt(e).color(RED));
        }
    }

    fn zeigen(&mut self, ctx: &Context, grat: bool) -> Option<Verbindung> {
        self.aktualisieren();
        let card = Frame::new()
            .fill(WHITE)
            .inner_margin(Margin::symmetric(24, 22))
            .stroke(Stroke::new(1.0_f32, EDGE))
            .corner_radius(18);
        if let Some(werkzeuge) = &mut self.werkzeuge {
            let mut fertig = false;
            let dialog = Modal::new(Id::new("rechenwerkzeuge"))
                .frame(card)
                .backdrop_color(Color32::from_rgba_unmultiplied(13, 28, 47, 146))
                .show(ctx, |ui| {
                    ui.set_width((ctx.screen_rect().width() - 86.).clamp(420., 560.));
                    ui.label(bold(if grat { "Survey" } else { "KIONOV.survey" }, 13.).color(TEAL));
                    ui.label(title("Rechenwerkzeuge", 23.));
                    ui.label(txt(
                        "Auf diesem Rechner · ohne Projektdateien und ohne KI-Agenten",
                    ));
                    ui.add_space(5.);
                    fertig = werkzeuge.zeigen(ui);
                });
            if fertig || (dialog.should_close() && werkzeuge.zurueck()) {
                self.schliessen = werkzeuge.direkt;
                self.werkzeuge = None;
                ctx.request_repaint();
            }
            return None;
        }
        let dialog=Modal::new(Id::new("ki-einrichtung")).frame(card)
            .backdrop_color(Color32::from_rgba_unmultiplied(13,28,47,146))
            .show(ctx,|ui|{
            ui.set_width((ctx.screen_rect().width()-86.).clamp(420.,560.));
            ui.horizontal(|ui|{
                ui.label(bold(if grat{"Survey"}else{"KIONOV.survey"},13.).color(TEAL));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add_enabled(self.pruefung.is_none(), Button::new(crate::sprache::t("Rechenwerkzeuge …")))
                        .on_hover_text(crate::sprache::t("Lokale Werkzeuge unabhängig von der KI prüfen, einrichten oder wiederherstellen"))
                        .clicked() {
                        self.werkzeuge = Some(werkzeuge::Dialog::neu(false, self.sichtprobe));
                        ctx.request_repaint();
                    }
                });
            });
            ui.label(title(if self.start{crate::sprache::t("Wie möchtest du arbeiten?")}else{crate::sprache::t("KI einrichten")},23.));
            ui.add_space(5.);
            self.auswahl(ui);
            ui.add_space(5.);
            ScrollArea::vertical().id_salt(("ki-inhalt",self.anbieter as u8))
                .max_height((ctx.screen_rect().height()-322.).max(180.))
                .auto_shrink([false,true]).show(ui,|ui|self.inhalt(ui));
            ui.add_space(4.);
            let hinweis=match self.anbieter{
                Anbieter::Aus=>"Die Auswahl kannst du jederzeit unter Datei → KI einrichten ändern.",
                Anbieter::ChatGpt=>"Erst beim Senden gehen Auftrag, Modellkontext und ausgewählte Anhänge an OpenAI.",
                Anbieter::Lokal=>"SURVEY sendet KI-Aufträge nur an den Dienst auf diesem Rechner. Prüfe, wie er deine Daten verarbeitet.",
                Anbieter::Server=>"Beim Senden erhält dieser Server den Auftrag, Modellkontext und die ausgewählten Anhänge.",
            };
            ui.label(txt(hinweis));
            ui.separator();
            ui.horizontal(|ui|{
                if ui.button(if self.start{crate::sprache::t("Später")}else{crate::sprache::t("Abbrechen")}).clicked(){self.schliessen=true;}
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    let name=match self.anbieter{
                        Anbieter::ChatGpt=>"ChatGPT verwenden",
                        Anbieter::Aus=>"Ohne KI weiter",
                        _=>"Verbindung speichern",
                    };
                    let bereit=self.pruefung.is_none() && (self.anbieter!=Anbieter::ChatGpt||matches!(self.konto,Some(Ok(_))));
                    self.speichern=ui.add_enabled(bereit,Button::new(bold(name,14.).color(WHITE)).fill(TEAL)
                        .min_size(vec2(165.,38.))).clicked();
                });
            });
        });
        if dialog.should_close() {
            self.schliessen = true;
        }
        if self.speichern && !self.schliessen {
            let v = self.entwurf().normalisiert(true).and_then(|v| {
                if v.aktiv() {
                    v.bereit()?;
                }
                if !cfg!(test) {
                    v.speichern(self.vergessen)?;
                }
                Ok(v)
            });
            match v {
                Err(e) => self.fehler = Some(e),
                Ok(v) => {
                    self.schliessen = true;
                    return Some(v);
                }
            }
        }
        None
    }
}
impl App {
    /// Für den Menüpunkt Datei → Rechenwerkzeuge. Kein Login und kein
    /// Speichern der KI-Einstellungen, auch wenn noch kein Profil existiert.
    pub(crate) fn rechenwerkzeuge_einrichten(&mut self) {
        if self.einrichtung.is_some() {
            return;
        }
        if self.platz.agent.beschaeftigt()
            || self.dialog.beschaeftigt()
            || self.platz.belege.wartet()
            || self.platz.laedt_vergleich()
            || self.auftrag.is_some()
        {
            self.melden(
                crate::sprache::t("Den laufenden Auftrag zuerst abschließen oder abbrechen."),
                true,
            );
            return;
        }
        let mut d = Einrichtung::neu(&Verbindung::default(), true, None);
        d.werkzeuge = Some(werkzeuge::Dialog::neu(true, self.capture.is_some()));
        self.einrichtung = Some(d);
    }

    /// Synchroner Prüfeinstieg ohne Projekt, Oberfläche, Installation oder
    /// Netzabruf. Beide Varianten enthalten den lokalen, lesbaren Bericht.
    pub(crate) fn rechenwerkzeuge_pruefen() -> Result<String, String> {
        let bericht = diagnose::pruefen(&AtomicBool::new(false), None, &|_| {})?;
        if bericht.bereit() {
            Ok(bericht.text())
        } else {
            Err(bericht.text())
        }
    }

    pub(crate) fn ki_einrichten(&mut self) {
        if self.einrichtung.is_none() {
            if self.platz.agent.beschaeftigt() || self.dialog.beschaeftigt() {
                self.melden(
                    crate::sprache::t("Den laufenden Auftrag zuerst abschließen oder abbrechen."),
                    true,
                );
                return;
            }
            self.einrichtung = Some(if self.capture.is_some() {
                // In der Sichtprobe keine benutzerspezifischen Serverangaben abbilden.
                let mut d = Einrichtung::neu(&Verbindung::chatgpt(), true, None);
                d.sichtprobe = true;
                d
            } else {
                Einrichtung::neu(&self.ki, false, None)
            });
        }
    }
    pub(super) fn ki_dialog(&mut self, c: &Context) {
        if self.ki_oeffnen {
            self.ki_oeffnen = false;
            self.ki_einrichten();
        }
        let Some(dialog) = self.einrichtung.as_mut() else {
            return;
        };
        let ergebnis = dialog.zeigen(c, self.grat);
        if dialog.schliessen {
            self.einrichtung = None;
            if let Some(neu) = ergebnis {
                if neu != self.ki {
                    self.platz.agent.verbindungswechsel(&neu);
                    self.dialog.verbindungswechsel();
                }
                self.ki = neu;
                let text = if self.ki.aktiv() {
                    format!("{} · Auswahl gespeichert.", self.ki.name())
                } else {
                    "KI ausgeschaltet.".into()
                };
                self.melden(text, false);
            }
            c.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Lokale Nur-Prüfen-Diagnose beider Python-Umgebungen ohne Installation"]
    fn lokale_rechenwerkzeuge() {
        match App::rechenwerkzeuge_pruefen() {
            Ok(bericht) => println!("{bericht}"),
            Err(bericht) => panic!("{bericht}"),
        }
    }

    #[test]
    fn erste_auswahl_korrigieren_und_abbrechen() {
        let c = Context::default();
        let m = crate::atelier::Modell::neu();
        let mut app = App::neu(&c, m.plan(), false, None);
        app.lade_modell(m);
        app.einrichtung = Some(Einrichtung::neu(&Verbindung::chatgpt(), true, None));
        let frame = |app: &mut App, events: Vec<Event>| {
            let out = c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(720., 620.))),
                    events,
                    ..Default::default()
                },
                |ctx| app.zeichnen(ctx),
            );
            let mut labels = std::collections::BTreeMap::new();
            for shape in out.shapes {
                if let epaint::Shape::Text(t) = shape.shape {
                    labels.insert(t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5);
                }
            }
            labels
        };
        let klick = |app: &mut App, text: &str| {
            for _ in 0..3 {
                frame(app, vec![]);
            }
            let labels = frame(app, vec![]);
            let pos = *labels
                .get(text)
                .unwrap_or_else(|| panic!("{text} fehlt. {:?}", labels.keys()));
            assert!(
                pos.x > 0. && pos.x < 720. && pos.y > 0. && pos.y < 620.,
                "{text} · {pos:?}"
            );
            frame(app, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    app,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        };
        klick(&mut app, "Rechenwerkzeuge …");
        assert!(app.einrichtung.as_ref().unwrap().werkzeuge.is_some());
        klick(&mut app, "Zurück");
        assert!(app.einrichtung.as_ref().unwrap().werkzeuge.is_none());
        klick(&mut app, "Modellserver");
        let d = app.einrichtung.as_mut().unwrap();
        assert!(d.anbieter == Anbieter::Server);
        d.server.adresse = "https://server.example".into();
        d.server.modell = "Synthetisch".into();
        klick(&mut app, "Verbindung speichern");
        assert!(app.einrichtung.is_none() && app.ki.aktiv());
        assert_eq!(app.ki.modell(), "Synthetisch");
        assert!(!app.offen());
        app.stand.notiz = "Nicht gespeichert".into();
        app.rechenwerkzeuge_einrichten();
        assert!(
            app.einrichtung
                .as_ref()
                .unwrap()
                .werkzeuge
                .as_ref()
                .unwrap()
                .direkt
        );
        klick(&mut app, "Schließen");
        assert!(app.einrichtung.is_none() && app.offen());
        assert_eq!(app.ki.modell(), "Synthetisch");
        app.ki_einrichten();
        klick(&mut app, "Dieser Rechner");
        frame(
            &mut app,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(app.einrichtung.is_none());
        assert_eq!(app.ki.modell(), "Synthetisch");
        app.ki_einrichten();
        klick(&mut app, "Ohne KI");
        klick(&mut app, "Ohne KI weiter");
        assert!(!app.ki.aktiv() && app.offen());
        assert_eq!(app.stand.notiz, "Nicht gespeichert");
    }
}
