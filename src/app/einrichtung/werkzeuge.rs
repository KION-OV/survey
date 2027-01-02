use super::{
    diagnose::{self, Bericht, AUFGABE, NAMEN, PYTHON},
    installation::{self, Start},
    prozess::weiter,
    wechsel::{self, Vorschau},
};
use crate::design::*;
use eframe::egui::*;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
};

enum Auftrag {
    Pruefen,
    Einrichten(Vorschau, Start, bool),
    Zurueck(Vorschau),
}

struct Ergebnis {
    bericht: Bericht,
    ziel: Result<Vorschau, String>,
    start: Option<Start>,
    hinweis: &'static str,
}

impl Auftrag {
    fn ausfuehren(
        self,
        wahl: Option<PathBuf>,
        stop: &AtomicBool,
        melde: &dyn Fn(&str),
    ) -> Result<Ergebnis, String> {
        let (bericht, hinweis) = match self {
            Self::Pruefen => (diagnose::pruefen(stop, wahl.as_deref(), melde)?, ""),
            Self::Einrichten(ziel, quelle, offline) => (
                installation::einrichten(&ziel, &quelle, offline, stop, melde)?,
                "Beide Umgebungen wurden eingerichtet und am Einsatzort geprüft.",
            ),
            Self::Zurueck(ziel) => {
                weiter(stop)?;
                melde("Vorherige Werkzeugordner wiederherstellen …");
                let bericht = ziel.zurueck(|| diagnose::pruefen(stop, wahl.as_deref(), melde))?;
                (bericht, "Der vorherige Stand ist wiederhergestellt. Die Prüfung zeigt seinen aktuellen Zustand.")
            }
        };
        let ziel = wechsel::vorschau();
        let start = if ziel.is_ok() {
            Start::waehlen(&bericht)
        } else {
            None
        };
        Ok(Ergebnis {
            bericht,
            ziel,
            start,
            hinweis,
        })
    }
}

enum Nachricht {
    Stand(String),
    Ende(Result<Ergebnis, String>),
}

struct Lauf {
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<Nachricht>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Drop for Lauf {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // Auch beim Schließen des Hauptfensters einen begonnenen Wechsel
        // zurückrollen lassen. Der Hintergrundlauf wartet nie auf UI-Eingaben.
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy, Default)]
enum Seite {
    #[default]
    Stand,
    Einrichtung,
    Ruecknahme,
}

#[derive(Default)]
pub(super) struct Dialog {
    pub direkt: bool,
    seite: Seite,
    lauf: Option<Lauf>,
    stand: String,
    fehler: Option<String>,
    ergebnis: Option<Ergebnis>,
    wahl: Option<PathBuf>,
    offline: bool,
    starten: bool,
    sichtprobe: bool,
}

impl Dialog {
    pub fn neu(direkt: bool, sichtprobe: bool) -> Self {
        Self {
            direkt,
            starten: !sichtprobe && !cfg!(test),
            sichtprobe,
            ..Default::default()
        }
    }
    pub fn wartet(&self) -> bool {
        self.lauf.is_some()
    }

    fn start(&mut self, ctx: &Context, auftrag: Auftrag) {
        if self.wartet() || self.sichtprobe {
            return;
        }
        self.starten = false;
        self.seite = Seite::Stand;
        self.ergebnis = None;
        self.fehler = None;
        self.stand = "Vorgang wird vorbereitet …".into();
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let ende = Arc::clone(&stop);
        let c = ctx.clone();
        let wahl = self.wahl.clone();
        let thread = thread::spawn(move || {
            let ergebnis = auftrag.ausfuehren(wahl, &ende, &|text| {
                let _ = tx.send(Nachricht::Stand(text.into()));
                c.request_repaint();
            });
            let _ = tx.send(Nachricht::Ende(ergebnis));
            c.request_repaint();
        });
        self.lauf = Some(Lauf {
            stop,
            rx,
            thread: Some(thread),
        });
        ctx.request_repaint();
    }

    fn lesen(&mut self) {
        let Some(lauf) = &self.lauf else { return };
        loop {
            let ergebnis = match lauf.rx.try_recv() {
                Ok(Nachricht::Stand(s)) => {
                    self.stand = s;
                    continue;
                }
                Ok(Nachricht::Ende(r)) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Err("Vorgang unterbrochen. Werkzeugordner erneut prüfen.".into())
                }
            };
            match ergebnis {
                Ok(e) => self.ergebnis = Some(e),
                Err(e) => self.fehler = Some(e),
            }
            self.lauf = None;
            return;
        }
    }

    pub fn zurueck(&mut self) -> bool {
        if let Some(lauf) = &self.lauf {
            lauf.stop.store(true, Ordering::Release);
            return false;
        }
        if self.seite != Seite::Stand {
            self.seite = Seite::Stand;
            return false;
        }
        true
    }

    fn befund(ui: &mut Ui, bericht: &Bericht) {
        let (titel, farbe) = if bericht.bereit() {
            ("Beide Python-Umgebungen sind bereit.", GUT)
        } else {
            ("Für das vollständige Aufmaß fehlen Werkzeuge.", WARNUNG)
        };
        ui.label(bold(titel, 15.).color(farbe));
        for (i, g) in bericht.gruppen.iter().enumerate() {
            let zustand = if g.bereit() { "Bereit" } else { "Offen" };
            ui.collapsing(
                format!(
                    "{} · {}",
                    crate::sprache::t(AUFGABE[i]),
                    crate::sprache::t(zustand)
                ),
                |ui| {
                    ui.add(Label::new(txt(format!("{} · {}", g.quelle, g.pfad))).wrap());
                    for (ok, text) in &g.zeilen {
                        ui.label(
                            txt(format!(
                                "{} · {}",
                                if *ok {
                                    "OK"
                                } else {
                                    crate::sprache::t("Offen")
                                },
                                crate::sprache::meldung(text)
                            ))
                            .color(if *ok { SUB } else { RED }),
                        );
                    }
                },
            );
            if let Some((_, e)) = g.zeilen.iter().find(|z| !z.0) {
                ui.label(txt(e).color(WARNUNG));
            }
        }
        ui.collapsing(crate::sprache::t("Einrichtung und Wiedergabe"), |ui| {
            ui.add(Label::new(txt(diagnose::zusatz("uv", &bericht.uv))).wrap());
            ui.add(Label::new(txt(diagnose::zusatz("ffplay", &bericht.ffplay))).wrap());
            ui.label(txt("uv hilft bei der Einrichtung. ffplay spielt Videobelege ab. Die Berechnung läuft unabhängig davon."));
        });
        if bericht.ffplay.is_err() {
            ui.label(txt("Für „Abspielen“ bitte ffplay im Suchpfad prüfen.").color(SUB));
        }
    }

    fn inhalt(&mut self, ui: &mut Ui, besetzt: bool) -> Option<Auftrag> {
        ui.set_width(ui.available_width());
        if let Some(lauf) = &self.lauf {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(if lauf.stop.load(Ordering::Acquire) {
                    crate::sprache::t(
                        "Abbruch läuft. Einen begonnenen Wechsel nimmt SURVEY zurück.",
                    )
                } else {
                    &self.stand
                });
            });
            return None;
        }
        if let Some(e) = &self.fehler {
            ui.label(txt(e).color(RED));
        }
        let Some(e) = &self.ergebnis else {
            ui.label(crate::sprache::t("Die Prüfung startet lokale Werkzeuge. Sie braucht weder Projektdateien noch einen Internetzugang."));
            return None;
        };
        if self.seite == Seite::Stand {
            if !e.hinweis.is_empty() {
                ui.label(txt(e.hinweis).color(INK));
            }
            Self::befund(ui, &e.bericht);
            match &e.ziel {
                Ok(ziel) => {
                    ui.add_space(6.);
                    let belegt = ziel.belegt(0) || ziel.belegt(1);
                    let vorbereiten = if e.bericht.bereit() {
                        ui.button(crate::sprache::t("Neu einrichten …"))
                    } else if belegt {
                        primary(ui, crate::sprache::t("Reparatur vorbereiten …"))
                    } else {
                        primary(ui, crate::sprache::t("Einrichtung vorbereiten …"))
                    };
                    if vorbereiten.clicked() {
                        self.seite = Seite::Einrichtung;
                    }
                    if ziel.sicherung().is_some()
                        && ui
                            .button(crate::sprache::t("Letzte Einrichtung zurücknehmen …"))
                            .clicked()
                    {
                        self.seite = Seite::Ruecknahme;
                    }
                }
                Err(grund) => {
                    ui.label(txt(grund).color(SUB));
                }
            }
            return None;
        }
        let ziel = e.ziel.as_ref().ok()?;
        if besetzt {
            ui.label(
                txt("Zuerst laufende Berechnungen abschließen oder abbrechen.").color(WARNUNG),
            );
        }
        ui.add(
            Label::new(txt(crate::sprache::satz!(
                "Lokaler Ordner · {}",
                ziel.basis.display()
            )))
            .wrap(),
        );
        if self.seite == Seite::Ruecknahme {
            let vorher = ziel.sicherung()?;
            ui.label(crate::sprache::t("SURVEY legt beide aktuellen Umgebungen beiseite und stellt die vorherigen Ordner wieder her. Nach einer Ersteinrichtung können die Werkzeuge anschließend fehlen."));
            ui.add(
                Label::new(txt(crate::sprache::satz!(
                    "Sicherung · {}",
                    vorher.display()
                )))
                .wrap(),
            );
            ui.label(txt(
                "Es werden keine Pakete geladen. Die Prüfung läuft danach erneut.",
            ));
            if !besetzt
                && primary(ui, crate::sprache::t("Vorherigen Stand wiederherstellen")).clicked()
            {
                return Some(Auftrag::Zurueck(ziel.clone()));
            }
            return None;
        }
        ui.label(crate::sprache::t("SURVEY erstellt zwei neue Umgebungen. Erst wenn beide geprüft sind, legt es bisherige Ordner für die Rücknahme beiseite."));
        for i in 0..2 {
            let aktion = if ziel.belegt(i) {
                "sichern und ersetzen"
            } else {
                "anlegen"
            };
            ui.collapsing(
                format!(
                    "{} · Python {} · {}",
                    NAMEN[i],
                    PYTHON[i],
                    crate::sprache::t(aktion)
                ),
                |ui| {
                    ui.label(txt(diagnose::pakete(i).collect::<Vec<_>>().join(", ")));
                },
            );
        }
        match &e.start {
            Some(Start::Uv(p, v)) => {
                ui.add(Label::new(txt(format!("uv {v} · {}", p.display()))).wrap());
                ui.checkbox(
                    &mut self.offline,
                    crate::sprache::t("Offline einrichten · nur lokale Laufzeiten und uv-Cache"),
                );
            }
            Some(Start::Windows) => {
                self.offline = false;
                ui.label(txt("Windows kann uv 0.12.17 für x64 direkt von PyPI laden (18 MB). SURVEY prüft das Paket und die Programmdatei vor dem Start. Python wird nicht vorausgesetzt."));
            }
            quelle => {
                self.offline = false;
                ui.label(txt(diagnose::zusatz("uv", &e.bericht.uv)).color(WARNUNG));
                if let Some(Start::Python(p)) = quelle {
                    ui.add(
                        Label::new(txt(crate::sprache::satz!(
                            "{} richtet {} über pip in einer eigenen Hilfsumgebung ein.",
                            p.display(),
                            installation::UV_PAKET
                        )))
                        .wrap(),
                    );
                } else {
                    ui.label(txt("Ein lokales uv auswählen. Alternativ Python mit venv und ensurepip bereitstellen.").color(WARNUNG));
                }
            }
        }
        let name = if cfg!(windows) { "uv.exe" } else { "uv" };
        if ui
            .button(crate::sprache::satz!("Lokales {name} wählen …"))
            .clicked()
        {
            let dialog =
                rfd::FileDialog::new().set_title(crate::sprache::t("Lokales uv auswählen"));
            #[cfg(windows)]
            let dialog = dialog.add_filter("uv.exe", &["exe"]);
            if let Some(p) = dialog.pick_file() {
                if p.file_name().is_some_and(|s| s.eq_ignore_ascii_case(name))
                    && super::prozess::programm(&p).is_some()
                {
                    self.wahl = Some(p);
                    return Some(Auftrag::Pruefen);
                }
                self.fehler = Some(format!("Bitte das ausführbare Programm {name} auswählen."));
            }
        }
        ui.label(txt(if self.offline {
            crate::sprache::t("Keine Downloads. Fehlende Pakete oder Laufzeiten stoppen die Einrichtung.")
        } else {
            crate::sprache::t("Mit der Bestätigung darf uv fehlende Python-Laufzeiten und Pakete von GitHub und PyPI laden. Laufzeiten und Cache können nach der Rücknahme erhalten bleiben.")
        }));
        ui.label(txt(
            "Andere SURVEY-Fenster und laufende Rechenaufträge vor dem Wechsel schließen.",
        ));
        if !besetzt {
            if let Some(start) = &e.start {
                let text = if self.offline {
                    "Jetzt offline einrichten"
                } else {
                    "Download erlauben und einrichten"
                };
                if primary(ui, text).clicked() {
                    return Some(Auftrag::Einrichten(
                        ziel.clone(),
                        start.clone(),
                        self.offline,
                    ));
                }
            }
        }
        None
    }

    pub fn zeigen(&mut self, ui: &mut Ui) -> bool {
        if self.starten {
            self.start(ui.ctx(), Auftrag::Pruefen);
        }
        self.lesen();
        // pilot.rs und spatial.rs halten diese laufenden Aufgaben im egui-Kontext.
        type Messlauf = Arc<std::sync::Mutex<Option<Result<serde_json::Value, String>>>>;
        let besetzt = ui.data(|d| d.count::<Messlauf>() != 0);
        let auftrag = ScrollArea::vertical()
            .id_salt(("werkzeuge", self.seite as u8))
            .max_height((ui.ctx().screen_rect().height() - 255.).max(180.))
            .auto_shrink([false, true])
            .show(ui, |ui| self.inhalt(ui, besetzt))
            .inner;
        if let Some(auftrag) = auftrag {
            self.start(ui.ctx(), auftrag);
        }
        ui.separator();
        let mut schliessen = false;
        ui.horizontal_wrapped(|ui| {
            let text = if self.wartet() {
                "Abbrechen"
            } else if self.direkt && self.seite == Seite::Stand {
                "Schließen"
            } else {
                "Zurück"
            };
            if ui.button(crate::sprache::t(text)).clicked() {
                schliessen = self.zurueck();
            }
            if self.seite == Seite::Stand && !self.wartet() && !self.sichtprobe {
                if ui
                    .button(if self.ergebnis.is_none() {
                        crate::sprache::t("Nur prüfen")
                    } else {
                        crate::sprache::t("Erneut prüfen")
                    })
                    .clicked()
                {
                    self.start(ui.ctx(), Auftrag::Pruefen);
                }
                if let Some(e) = &self.ergebnis {
                    if ui
                        .button(crate::sprache::t("Bericht kopieren"))
                        .on_hover_text(crate::sprache::t(
                            "Mit lokalen Werkzeugpfaden in die Zwischenablage kopieren",
                        ))
                        .clicked()
                    {
                        ui.ctx().copy_text(e.bericht.text());
                    }
                }
            }
        });
        schliessen
    }
}
