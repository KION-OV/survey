//! Vorschau und Bestätigung in derselben Zeichnung. Projektwechsel beendet die laufende Anfrage.
mod vergleich;
use super::*;
use crate::atelier::{
    agentenlauf::{self, Antwort, Auftrag, Fehler},
    begehung::Videoweg,
    Modell,
};
use crate::ki::Verbindung;
use vergleich::Vergleich;
struct Job {
    rx: Receiver<Result<Antwort, Fehler>>,
    fortschritt: Receiver<agentenlauf::Phase>,
    phase: String,
    stop: Arc<AtomicBool>,
    frage: String,
    basis: Modell,
    ort: bool,
    start: std::time::Instant,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
struct Vorschlag {
    alt: Modell,
    neu: Modell,
    zeigen: bool,
    frage: String,
    vergleich: Vergleich,
}
impl Vorschlag {
    fn neu(alt: &Modell, neu: Modell, frage: &str) -> Self {
        Self {
            vergleich: Vergleich::neu(alt, &neu),
            alt: alt.clone(),
            neu,
            zeigen: true,
            frage: frage.into(),
        }
    }
}
#[derive(Default)]
pub(super) struct Agent {
    pub(super) text: String,
    pub(super) fokus: bool,
    pub(super) ort_fokus: bool,
    alle: bool,
    quellen: Vec<PathBuf>,
    anzahl: usize,
    belegnummern: String,
    zwischenbilder: bool,
    video: Videoweg,
    ton_aus: bool,
    begehung: bool,
    begehungsbezug: String,
    von: String,
    bis: String,
    job: Option<Job>,
    vorschlag: Option<Vorschlag>,
    nachrichten: Vec<[String; 2]>,
    korrektur: Option<serde_json::Value>,
    ohne_web: bool,
    ohne_bilder: bool,
    bildlupe: bool,
    bildabgleich: bool,
    bildpunkte_behalten: bool,
    pub(super) denkstufe: agentenlauf::Denkstufe,
    neu_abrufen: bool,
    adresse: Option<String>,
    fehler: String,
    neu: bool,
}
impl Agent {
    pub(super) fn beschaeftigt(&self) -> bool {
        self.job.is_some()
    }
    pub(super) fn verbindungswechsel(&mut self, ki: &Verbindung) {
        self.nachrichten.clear();
        self.korrektur = None;
        self.fehler.clear();
        self.ohne_web = !ki.ist_chatgpt();
        self.neu_abrufen = false;
        self.ton_aus = !ki.ist_chatgpt();
        self.ohne_bilder = !ki.bilder();
        if !ki.bilder() {
            self.bildabgleich = false;
            self.bildpunkte_behalten = false;
            self.bildlupe = false;
            self.begehung = false;
        }
        if !ki.ist_chatgpt() {
            self.video = Videoweg::Bildfolge;
        }
    }
    pub(super) fn neu() -> Self {
        let denkstufe = einstellung()
            .filter(|_| !cfg!(test))
            .and_then(|p| {
                std::fs::read(p.with_file_name("agent-stufe.json"))
                    .or_else(|_| std::fs::read(p.with_file_name("astra-stufe.json")))
                    .ok()
            })
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(agentenlauf::Denkstufe::SehrHoch);
        Self {
            denkstufe,
            ..Default::default()
        }
    }
    fn stufe_speichern(&self) -> Result<(), String> {
        if cfg!(test) {
            return Ok(());
        }
        let datei = einstellung()
            .ok_or("Kein Ordner für die Einstellung verfügbar.")?
            .with_file_name("agent-stufe.json");
        let text = serde_json::to_string(&self.denkstufe).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(datei.parent().ok_or("Ordner fehlt.")?)
            .and_then(|_| std::fs::write(&datei, text))
            .map_err(|e| {
                format!("Denkstufe für diese Sitzung aktiv. Speichern fehlgeschlagen. {e}")
            })
    }
    pub(super) fn anhaengen(&mut self, dateien: &[PathBuf]) -> Result<usize, String> {
        if self.job.is_some() {
            return Err("Es läuft bereits ein Auftrag. Nach Abschluss erneut anhängen.".into());
        }
        let mut neu = self.quellen.clone();
        for p in dateien {
            if !neu.contains(p) {
                neu.push(p.clone());
            }
        }
        if neu.len() > agentenlauf::MAX_BILDER {
            return Err(format!(
                "Höchstens {} Anhänge pro Auftrag auswählen.",
                agentenlauf::MAX_BILDER
            ));
        }
        self.quellen = neu;
        self.fokus = true;
        self.fehler.clear();
        Ok(self.quellen.len())
    }
    fn originale(
        &mut self,
        belege: &super::belege::Vergleich,
        m: &Modell,
        stand: Option<&Path>,
    ) -> bool {
        if !self.quellen.is_empty() {
            return true;
        }
        let original = belege
            .anhaenge(m, stand)
            .and_then(|pfade| self.anhaengen(&pfade));
        if let Err(e) = original {
            self.fehler = e;
            return false;
        }
        if self.quellen.len() == 1 && agentenlauf::video(&self.quellen[0]) {
            self.anzahl = m
                .quellen
                .iter()
                .find_map(|q| {
                    let folge = crate::atelier::bildbezug::bildfolge(std::slice::from_ref(q));
                    folge.first()?.zeit.as_ref().map(|_| folge.len())
                })
                .unwrap_or(20)
                .min(agentenlauf::MAX_BILDER);
        }
        true
    }
    fn anhaenge_loesen(&mut self) {
        self.quellen.clear();
        self.bildpunkte_behalten = false;
        self.belegnummern.clear();
        self.zwischenbilder = false;
        self.video = Videoweg::Bildfolge;
        self.begehung = false;
        self.bis.clear();
        self.von.clear();
    }
    pub(super) fn zur_begehung(&mut self, lauf: String, frage: String) {
        self.anhaenge_loesen();
        self.begehungsbezug = lauf;
        self.korrektur = None;
        self.bildabgleich = false;
        self.bildlupe = false;
        self.text = frage;
        self.fokus = true;
        self.neu = true;
    }
    pub(super) fn adresse_zuruecksetzen(&mut self) {
        self.adresse = None;
        self.neu_abrufen = false;
    }
    fn kartenabruf(&mut self, ctx: &Context, m: &Modell, adresse: String) {
        if self.job.is_some() || self.ohne_web || self.vorschlag.is_some() {
            return;
        }
        self.fehler.clear();
        let (tx, rx) = mpsc::channel();
        let (_, fortschritt) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        self.job = Some(Job {
            rx,
            fortschritt,
            phase: "Öffentliche Karten und Höhen laden".into(),
            stop: stop.clone(),
            frage: format!("Karten für {adresse} abrufen"),
            basis: m.clone(),
            ort: true,
            start: std::time::Instant::now(),
        });
        let grund = m.clone();
        let ui = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(agentenlauf::kartenabruf(&adresse, &grund, &stop));
            ui.request_repaint();
        });
    }
    pub(super) fn vorschau(&self, m: &Modell) -> Option<&Modell> {
        self.vorschlag
            .as_ref()
            .filter(|v| v.zeigen && &v.alt == m)
            .map(|p| &p.neu)
    }
    fn senden(&mut self, ctx: &Context, m: &Modell, bezug: String, ki: &Verbindung) {
        if self.job.is_some() || self.text.trim().is_empty() {
            return;
        }
        if let Err(e) = ki.bereit() {
            self.fehler = e;
            return;
        }
        if !ki.bilder() && (!self.quellen.is_empty() || !self.belegnummern.trim().is_empty()) {
            self.fehler="Dieses Modell ist nur für Text eingerichtet. Anhänge lösen oder unter „KI einrichten“ ein Bildmodell wählen.".into();
            return;
        }
        let zeit = |s: &str| -> Result<Option<f64>, String> {
            if s.trim().is_empty() {
                return Ok(None);
            }
            s.trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite() && *x >= 0.)
                .map(Some)
                .ok_or("Zeitpunkt in Sekunden angeben.".into())
        };
        let belegnummern = match agentenlauf::belegnummern(&self.belegnummern) {
            Ok(n) => n,
            Err(e) => {
                self.fehler = e;
                return;
            }
        };
        let exakt = !belegnummern.is_empty();
        let (Ok(von), Ok(bis)) = (
            zeit(if exakt { "" } else { &self.von }),
            zeit(if exakt { "" } else { &self.bis }),
        ) else {
            self.fehler = "Zeit in Sekunden angeben.".into();
            return;
        };
        let basis = if let Some(v) = &self.vorschlag {
            if m != &v.alt {
                self.fehler =
                    "Entwurf inzwischen geändert. Den alten Vorschlag zuerst verwerfen.".into();
                return;
            }
            &v.neu
        } else {
            m
        };
        let film = self.quellen.iter().any(|p| agentenlauf::video(p));
        if self.begehung && self.quellen.is_empty() {
            self.fehler = "Für die Begehung Pläne, Fotos oder Video anhängen.".into();
            return;
        }
        let a = Auftrag {
            ki: ki.clone(),
            video: if film {
                self.video
            } else {
                Videoweg::Bildfolge
            },
            ton: ki.ton() && film && !exakt && !self.ton_aus,
            begehung: self.begehung,
            begehungsbezug: self.begehungsbezug.clone(),
            denkstufe: self.denkstufe,
            bildabgleich: self.bildabgleich && !self.begehung,
            bildpunkte_behalten: self.bildabgleich && self.bildpunkte_behalten,
            frage: self.text.trim().to_owned(),
            adresse: self
                .adresse
                .clone()
                .unwrap_or_else(|| basis.adresse.clone()),
            internet: !self.ohne_web && !self.begehung,
            selbstpruefung: ki.bilder() && !self.ohne_bilder && !self.begehung,
            bildlupe: self.bildlupe && !self.bildabgleich && !self.begehung,
            neu_abrufen: self.neu_abrufen,
            dateien: self.quellen.clone(),
            bezug,
            verlauf: self
                .nachrichten
                .iter()
                .skip(self.nachrichten.len().saturating_sub(6))
                .cloned()
                .collect(),
            einzelbilder: self.anzahl,
            belegnummern,
            zwischenbilder: !exakt
                && self.zwischenbilder
                && self.quellen.iter().any(|q| agentenlauf::video(q)),
            von: von.unwrap_or(0.),
            bis,
            korrektur: self.korrektur.clone(),
        };
        self.fehler.clear();
        self.neu_abrufen = false;
        let (tx, rx) = mpsc::channel();
        let (sender, fortschritt) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        self.job = Some(Job {
            rx,
            fortschritt,
            phase: "Auftrag vorbereiten".into(),
            stop: stop.clone(),
            frage: a.frage.clone(),
            basis: m.clone(),
            ort: false,
            start: std::time::Instant::now(),
        });
        self.text.clear();
        let q = basis.clone();
        let ui = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(agentenlauf::auswerten(&a, &q, &stop, |p| {
                let _ = sender.send(p);
                ui.request_repaint();
            }));
            ui.request_repaint();
        });
    }
    fn pruefen(&mut self, ctx: &Context, m: &Modell) -> bool {
        let Some(j) = &mut self.job else { return false };
        let mut neu = false;
        while let Ok(ereignis) = j.fortschritt.try_recv() {
            match ereignis {
                agentenlauf::Phase::Text(t) => j.phase = t,
                agentenlauf::Phase::Pruefung(modell) if &j.basis == m => {
                    self.vorschlag = Some(Vorschlag::neu(m, *modell, &j.frage));
                    neu = true;
                }
                _ => {}
            }
        }
        let result = match j.rx.try_recv() {
            Ok(a) => a,
            Err(mpsc::TryRecvError::Disconnected) => Err("Auftrag unterbrochen.".into()),
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
                return neu;
            }
        };
        let j = self.job.take().unwrap();
        if &j.basis != m {
            self.fehler="Während des Auftrags wurde weitergezeichnet. Bitte für den aktuellen Stand erneut senden.".into();
            if !j.ort && self.text.is_empty() {
                self.text = j.frage.clone();
            }
            return false;
        }
        let mut fit = false;
        match result {
            Ok(r) => {
                if r.modell
                    .as_ref()
                    .is_some_and(|v| v.begehungen.len() > m.begehungen.len())
                {
                    self.begehungsbezug.clear();
                }
                self.korrektur = None;
                self.nachrichten.push([j.frage.clone(), r.text]);
                self.neu = true;
                if let Some(neu) = r.modell {
                    self.vorschlag = Some(Vorschlag::neu(m, neu, &j.frage));
                    fit = true;
                }
            }
            Err(e) => {
                self.fehler = crate::ki::anzeigen(&e.text);
                self.korrektur = e.daten;
                if !j.ort && self.text.is_empty() {
                    self.text = j.frage.clone();
                }
            }
        }
        fit
    }
    fn dateien(&mut self, ui: &mut Ui, m: &Modell, ki: &Verbindung) {
        ui.horizontal_wrapped(|ui| {
            #[cfg(windows)]
            if ki.bilder() && ui.button("+ Bilder / Video").clicked() {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter(
                        "Pläne, Fotos oder Video",
                        &[
                            "jpg", "jpeg", "png", "mp4", "mov", "avi", "mkv", "m4v", "webm",
                        ],
                    )
                    .pick_files()
                {
                    if let Err(e) = self.anhaengen(&files) {
                        self.fehler = e;
                    }
                }
            }
            if !self.quellen.is_empty() && ui.button("Alle lösen").clicked() {
                self.anhaenge_loesen();
            }
        });
        if !self.quellen.is_empty() {
            ui.collapsing(
                format!("{} Anhänge · Auswahl prüfen", self.quellen.len()),
                |ui| {
                    self.quellen.retain(|p| {
                        ui.horizontal(|ui| {
                            let weg = ui.small_button("×").clicked();
                            ui.add(
                                Label::new(txt(p
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()))
                                .truncate(),
                            )
                            .on_hover_text(p.to_string_lossy());
                            !weg
                        })
                        .inner
                    });
                },
            );
            if self.quellen.is_empty() {
                self.anhaenge_loesen();
                return;
            }
            if !ki.bilder() {
                ui.label(txt("Die Anhänge bleiben lokal. Für die Auswertung ein Modell mit Bildeingabe wählen.").color(WARNUNG));
                return;
            }
            let video = self.quellen.iter().any(|p| agentenlauf::video(p));
            ui.checkbox(&mut self.begehung,"Nur Begehung und Stiegenhäuser")
                .on_hover_text("Der KI-Agent untersucht die Aufnahmen und verortet mögliche Erschließungen an bestehenden Bauteilen. Die Geometrie bleibt unverändert.");
            if video {
                ComboBox::from_id_salt("agent-videoweg")
                    .width(ui.available_width() - 12.)
                    .selected_text(self.video.titel())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.video, Videoweg::Bildfolge, "Bildfolge");
                        if ki.leser() {
                            ui.selectable_value(
                                &mut self.video,
                                Videoweg::Leser,
                                "Lokaler Videoleser",
                            );
                        }
                        if ki.ist_chatgpt() {
                            ui.selectable_value(
                                &mut self.video,
                                Videoweg::Original,
                                "Originalvideo an ChatGPT",
                            );
                        }
                    });
                match self.video {
                    Videoweg::Original => {
                        self.ton_aus = false;
                        ui.label(txt("Senden überträgt das vollständige Original mit Ton an OpenAI Video Understanding. Eine MP4- oder WebM-Datei auswählen.").color(WARNUNG));
                        if !self.belegnummern.is_empty()
                            || !self.von.is_empty()
                            || !self.bis.is_empty()
                            || self.zwischenbilder
                        {
                            if ui
                                .button("Bildauswahl lösen und ganzen Film verwenden")
                                .clicked()
                            {
                                self.belegnummern.clear();
                                self.von.clear();
                                self.bis.clear();
                                self.zwischenbilder = false;
                            } else {
                                ui.label(
                                    txt("Direktvideo benötigt den ganzen Film.").color(WARNUNG),
                                );
                            }
                        }
                        if self.begehung {
                            return;
                        }
                    }
                    weg => {
                        if !self.belegnummern.trim().is_empty() {
                            ui.label(txt("Bei gespeicherten Bildnummern bleibt der Ton aus."));
                        } else if ki.ton() {
                            let mut ton = !self.ton_aus;
                            if ui.checkbox(&mut ton, "Tonspur auswerten").changed() {
                                self.ton_aus = !ton;
                            }
                        }
                        if weg == Videoweg::Leser {
                            ui.label(txt("Die Datei bleibt hier. Der KI-Agent erhält den Überblick und kann weitere Abschnitte im gewählten Zeitraum abrufen. Bilder und gewählter Ton gehen an das ausgewählte Modell."));
                        } else if !self.ton_aus && self.belegnummern.trim().is_empty() {
                            ui.label(txt("Einzelbilder und der Ton des gewählten Zeitabschnitts gehen an das ausgewählte Modell."));
                        }
                    }
                }
                if !self.begehung && (self.video != Videoweg::Bildfolge || !self.ton_aus) {
                    ui.label(txt(
                        "Danach nutzt der Agent die Belege und Einzelbilder für die Modellbearbeitung.",
                    ));
                }
            }
            if (!m.quellen.is_empty() || !self.belegnummern.is_empty())
                && (!video || self.video == Videoweg::Bildfolge)
            {
                ui.horizontal(|ui|{
                    ui.label(txt("Bildnummern"));
                    ui.add(TextEdit::singleline(&mut self.belegnummern).hint_text("z. B. 1, 4–9").desired_width(110.).char_limit(450))
                        .on_hover_text("Leer für eine neue Auswahl. Mit Nummern werden nur diese gespeicherten Originalbilder und Filmzeitpunkte verwendet. Bis 48 pro Auftrag.");
                    if !self.belegnummern.is_empty()&&ui.small_button("×").clicked(){self.belegnummern.clear();}
                });
                if !self.belegnummern.trim().is_empty() {
                    let alle = crate::atelier::bildbezug::bildfolge(&m.quellen);
                    match agentenlauf::belegnummern(&self.belegnummern) {
                        Ok(n) => {
                            if let Some(k) = n.iter().find(|k| **k > alle.len()) {
                                ui.label(
                                    txt(format!("Bild #{k} fehlt im aktuellen Projekt."))
                                        .color(WARNUNG),
                                );
                            } else {
                                let hinweis = n
                                    .iter()
                                    .map(|k| {
                                        let b = &alle[*k - 1];
                                        format!(
                                            "#{k} · {} {}",
                                            b.name,
                                            b.zeit.as_deref().unwrap_or("")
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                ui.label(
                                    txt(format!(
                                        "Nur {} gespeicherte Bilder an den KI-Agenten",
                                        n.len()
                                    ))
                                    .color(TEAL),
                                )
                                .on_hover_text(hinweis);
                            }
                        }
                        Err(e) => {
                            ui.label(txt(e).color(WARNUNG));
                        }
                    }
                    return;
                }
            }
            if video {
                if self.anzahl == 0 {
                    self.anzahl = 20;
                }
                if !self.begehung || self.video == Videoweg::Bildfolge {
                    let text = if self.video == Videoweg::Bildfolge {
                        "Bilder je Video"
                    } else {
                        "Für Geometrie"
                    };
                    ui.add(Slider::new(&mut self.anzahl, 1..=agentenlauf::MAX_BILDER).text(text));
                }
                if self.video == Videoweg::Original {
                    return;
                }
                if self.video == Videoweg::Leser
                    && !self.belegnummern.trim().is_empty()
                    && ui.button("Bisherige Bildnummern lösen").clicked()
                {
                    self.belegnummern.clear();
                }
                if self.begehung && self.video == Videoweg::Leser {
                    self.zwischenbilder = false;
                } else {
                    ui.checkbox(&mut self.zwischenbilder,"Ergänzende Videobilder suchen")
                        .on_hover_text("Wählt im selben Video neue Zeitpunkte zwischen bereits verwendeten Bildern. Die bisherigen Bildnummern bleiben erhalten.");
                }
                ui.horizontal(|ui| {
                    ui.label(txt("Sekunden"));
                    ui.add(
                        TextEdit::singleline(&mut self.von)
                            .hint_text("Start")
                            .desired_width(54.),
                    );
                    ui.add(
                        TextEdit::singleline(&mut self.bis)
                            .hint_text("Ende")
                            .desired_width(54.),
                    );
                });
            }
        }
    }
}
#[derive(Copy, Clone)]
enum Entscheid {
    Ja,
    Nein,
    Ansicht,
    Korrektur,
    Auftrag,
    Teil {
        neu: bool,
        ebene: usize,
        wand: usize,
        oeffnung: Option<usize>,
    },
}
fn entscheidung(ui: &mut Ui, v: &mut Vorschlag, m: &Modell, edit: bool) -> Option<Entscheid> {
    let mut aktion = None;
    let [neu, anders, entfernt] = v.vergleich.zaehler;
    Frame::new()
        .fill(SOFT)
        .inner_margin(9)
        .corner_radius(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(bold("Vorschlag für das Modell", 14.));
            if v.neu.adresse != m.adresse || v.neu.ort != m.ort || v.neu.lage != m.lage {
                ui.label(bold(&v.neu.adresse, 13.).color(TEAL));
                if m.lage.is_some() && v.neu.lage.is_none() {
                    ui.label(txt("Die bisherige Kartenzuordnung wird gelöst.").color(WARNUNG));
                }
                if let Some(o) = &v.neu.ort {
                    ui.label(txt(format!(
                        "{} amtliche Umrisse · {} OSM · Höhenraster {}",
                        v.neu.gebaeude().len(),
                        o["osm"].as_array().map_or(0, Vec::len),
                        if o["hoehen"].is_object() {
                            "geladen"
                        } else {
                            "offen"
                        }
                    )));
                    if o["treffer"].is_null() {
                        ui.label(
                            txt(o["offen"][0].as_str().unwrap_or("Hausnummer offen"))
                                .color(WARNUNG),
                        );
                    }
                }
            }
            ui.label(txt(format!(
                "{} Ebenen · {} Wände · {} Öffnungen",
                v.neu.ebenen.len(),
                v.neu.waende.len(),
                v.neu
                    .waende
                    .iter()
                    .map(|w| w.oeffnungen.len())
                    .sum::<usize>()
            )));
            let neue=v.neu.alternativen.iter().skip(m.alternativen.len()).collect::<Vec<_>>();
            let ruht=neue.iter().map(|a|a.objekte.len()).sum::<usize>();
            let weg=entfernt.saturating_sub(ruht);
            ui.label(txt(format!("{neu} neu · {anders} geändert · {weg} entfernt")));
            if ruht>0{
                ui.label(bold(format!("{ruht} Öffnungen zurückstellen"),13.).color(WARNUNG));
                for a in neue{
                    for x in &a.objekte{ui.label(txt(format!("{} ruht · {} bleibt",x.oeffnung.id,x.stattdessen)));}
                    for d in &a.details{ui.label(txt(format!("Detail ausblenden · {}",d.name)));}
                    ui.label(txt(&a.beleg));
                }
                ui.label(txt("Die früheren Ansätze bleiben unter Eigenschaften → Zurückgestellte Öffnungen verfügbar."));
            }
            for k in v.neu.ausladungen.iter().skip(m.ausladungen.len()){
                let p=&k.auftrag;
                ui.label(bold(format!("Balkontiefe {:.3} → {:.3} m",p.bisher_m,p.tiefe_m),13.).color(TEAL));
                ui.label(txt(format!("Bildannahme ab Wandachse · {}",k.waende.join(", "))));
                ui.label(txt(format!("{} Flächen · {} Darstellungsdetails",p.flaechen.len(),p.details.len())));
                ui.label(txt(&p.beleg));
            }
            let auftraege=v.neu.sichtluecken.len().saturating_sub(m.sichtluecken.len());
            if auftraege>0 {
                ui.label(bold(format!("Nachaufnahme an {auftraege} Wänden"),13.).color(WARNUNG));
                ui.label(txt("Die Markierung ergänzt keine Öffnungen. Unter Fenster prüfen siehst du die betroffenen Flächen."));
            }
            if weg > 0 {
                ui.label(txt("Enthält Löschungen").color(RED));
            }
            if v.alt != *m {
                ui.label(txt("Projektstand geändert. Der Vorschlag ist gesperrt.").color(RED));
            }
            if !edit {
                ui.label(
                    txt(
                        "Für die Übernahme ein eigenes Aufmaß öffnen. Die Quelle bleibt geschützt.",
                    )
                    .color(WARNUNG),
                );
            }
            CollapsingHeader::new("Änderungen je Bauteil")
                .id_salt(("geometrie", &v.neu.lauf))
                .default_open(neu + anders + entfernt <= 4)
                .show(ui, |ui| {
                    if let Some(o) = v.vergleich.zeigen(ui, v.alt == *m) {
                        aktion = Some(o);
                    }
                });
            if !v.neu.hinweise.is_empty() {
                ui.collapsing("Belege und offene Punkte", |ui| {
                    for s in &v.neu.hinweise {
                        ui.label(txt(s));
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_value(&mut v.zeigen, false, "Vorher")
                    .clicked()
                    || ui
                        .selectable_value(&mut v.zeigen, true, "Vorschau")
                        .clicked()
                {
                    aktion = Some(Entscheid::Ansicht);
                }
                if ui
                    .button("Korrigieren")
                    .on_hover_text("Ergänzung für den sichtbaren Vorschlag schreiben")
                    .clicked()
                {
                    aktion = Some(Entscheid::Korrektur);
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        edit && v.alt == *m,
                        Button::new(RichText::new("Übernehmen").color(WHITE)).fill(TEAL),
                    )
                    .clicked()
                {
                    aktion = Some(Entscheid::Ja);
                }
                if ui.button("Verwerfen").clicked() {
                    aktion = Some(Entscheid::Nein);
                }
            });
            if ui
                .add(Button::new(txt("Auftrag ändern …").color(TEAL)).frame(false))
                .on_hover_text(
                    "Diese Vorschau schließen und den ursprünglichen Auftrag überarbeiten",
                )
                .clicked()
            {
                aktion = Some(Entscheid::Auftrag);
            }
        });
    aktion
}
impl App {
    pub(super) fn agent_panel(&mut self, ui: &mut Ui, m: &Modell, c: &Context) {
        let edit = self.stand.modell.is_some();
        let ki = &self.ki;
        let b = &self.platz.blatt;
        let a = &mut self.platz.agent;
        let ziel = a.vorschau(m).unwrap_or(m);
        let scope = if a.alle {
            "Gesamtes Modell".to_owned()
        } else {
            let ebene = ziel
                .ebenen
                .get(b.ebene)
                .map_or("Projekt", |e| e.name.as_str());
            if let Some(d) = b.detail.and_then(|k| ziel.ausbau.as_ref()?.details.get(k)) {
                format!("Darstellungsdetail · {}", d.name)
            } else if let Some(w) = b.objekt(ziel) {
                format!(
                    "{} · {ebene}",
                    b.loch
                        .and_then(|k| w.oeffnungen.get(k))
                        .map_or_else(|| w.id.clone(), |o| o.id.clone())
                )
            } else {
                ebene.into()
            }
        };
        if a.pruefen(c, m) {
            self.platz.blatt.fit();
            if let Some(p) = a.vorschau(m) {
                if m.waende.is_empty() && !p.waende.is_empty() {
                    self.platz
                        .blatt
                        .ebene(p.ebenen.iter().position(|e| e.z == Some(0.)).unwrap_or(0));
                    self.platz.blatt.sicht = crate::atelier::zeichnung::Sicht::Raum;
                }
                if let Some([az, el]) = p.ausbau.as_ref().and_then(|a| a.blick) {
                    self.platz.blatt.drehung = (az as f32).to_radians();
                    self.platz.blatt.blick = (el as f32).to_radians().clamp(0.03, 1.55);
                }
            }
        }
        let mut neu = false;
        let mut action = None;
        let mut kartenabruf = None;
        let mut adresse_merken = None;
        let mut bildwahl = None;
        let mut rundgang = false;
        let busy = a.job.is_some();
        if ki.aktiv() || busy || a.vorschlag.is_some() {
            ui.horizontal(|ui| {
                ui.label(
                    txt(if busy {
                        "●  Arbeitet"
                    } else if a.vorschlag.is_some() {
                        "●  Vorschlag"
                    } else if !ki.aktiv() {
                        "Ohne KI"
                    } else {
                        "Modell"
                    })
                    .color(if busy {
                        TEAL
                    } else if a.vorschlag.is_some() {
                        GUT
                    } else {
                        SUB
                    }),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let beschriftung = if ki.ist_chatgpt() {
                        format!("GPT-6.3 · {}", a.denkstufe.titel())
                    } else if ki.aktiv() {
                        let name = crate::ki::anzeigen(ki.modell());
                        if name.chars().count() > 18 {
                            format!("{}…", name.chars().take(17).collect::<String>())
                        } else {
                            name
                        }
                    } else {
                        "KI einrichten".to_owned()
                    };
                    ComboBox::from_id_salt("agent-denkstufe")
                        .width(ui.available_width().min(206.))
                        .selected_text(beschriftung)
                        .show_ui(ui, |ui| {
                            ui.set_max_width(235.);
                            if ki.ist_chatgpt() {
                                ui.label(bold("Denkstufe", 13.));
                                ui.add_enabled_ui(!busy, |ui| {
                                    for stufe in agentenlauf::Denkstufe::ALLE {
                                        if ui
                                            .selectable_value(
                                                &mut a.denkstufe,
                                                stufe,
                                                stufe.titel(),
                                            )
                                            .changed()
                                        {
                                            if let Err(e) = a.stufe_speichern() {
                                                a.fehler = e;
                                            }
                                            ui.close_menu();
                                        }
                                    }
                                });
                                ui.label(txt(if busy {
                                    "Der laufende Auftrag behält seine Stufe."
                                } else {
                                    "Höhere Stufen können mehr Zeit und Kontingent benötigen."
                                }));
                                ui.separator();
                            } else if ki.aktiv() {
                                ui.label(txt(ki.empfaenger()));
                            }
                            if ui
                                .add_enabled(!busy, Button::new("KI einrichten …"))
                                .clicked()
                            {
                                self.ki_oeffnen = true;
                                ui.close_menu();
                            }
                            if ui
                                .add_enabled(!busy, Button::new("Gespräch leeren"))
                                .clicked()
                            {
                                *a = Agent {
                                    denkstufe: a.denkstufe,
                                    ohne_web: a.ohne_web,
                                    ohne_bilder: a.ohne_bilder,
                                    ton_aus: !ki.ist_chatgpt(),
                                    ..Default::default()
                                };
                                ui.close_menu();
                            }
                        })
                        .response
                        .on_hover_text(format!(
                            "{} · KI einrichten und Gespräch verwalten",
                            ki.empfaenger()
                        ));
                });
            });
            ui.separator();
        }
        let h = (ui.available_height() - if ki.aktiv() { 138. } else { 0. }).max(63.);
        let scroll = ScrollArea::vertical()
            .id_salt("agent-projekt")
            .auto_shrink([false, false])
            .max_height(h);
        scroll.show(ui,|ui|{
        ui.set_width(ui.available_width());
        if !ki.aktiv(){
            ui.label(bold("Ohne KI arbeiten",15.));
            ui.label("Du kannst zeichnen und messen. Für Fragen zum Aufmaß oder eine Auswertung von Aufnahmen wählst du zuerst ein Modell.");
            ui.add_space(4.);
            if primary(ui,"KI einrichten …").clicked(){self.ki_oeffnen=true;}
            ui.add_space(4.);
            if ui.button("Lokalen Messassistenten öffnen").on_hover_text("Messungen, Kontrollpunkte und lokale Prüfungen").clicked(){self.platz.lokal=true;}
            if !edit&&ui.button("Neues Aufmaß").clicked(){neu=true;}
            if !a.text.trim().is_empty(){ui.label(txt("Deine noch nicht gesendete Eingabe bleibt erhalten."));}
            ui.separator();
        }else if !ki.ist_chatgpt(){
            ui.label(txt(ki.empfaenger()).color(TEAL));
            if !ki.bilder(){ui.label(txt("Nur Text · für Aufnahmen ein Bildmodell wählen."));}
        }
        if !busy && edit{
            if !a.begehungsbezug.is_empty(){
                if let Some(n)=a.vorschau(m).unwrap_or(m).begehungen.iter().position(|v|v.lauf==a.begehungsbezug){
                    ui.horizontal_wrapped(|ui|{
                        ui.label(txt(format!("Rückfrage · Begehung {}",n+1)).color(TEAL));
                        if ui.small_button("Bezug lösen").clicked(){a.begehungsbezug.clear();}
                    });
                }else{a.begehungsbezug.clear();}
            }
            if let Some(b)=a.vorschau(m).unwrap_or(m).begehungen.last(){
                if ui.button(bold("Begehung öffnen",14.).color(TEAL)).clicked(){rundgang=true;}
                ui.label(txt(b.titel()));
            }
            if ki.bilder() && (!m.quellen.is_empty()||!a.quellen.is_empty()) && ui.button("Stiegenhäuser prüfen …").clicked()
                && a.originale(&self.platz.belege,m,self.dateiname.as_deref()){
                a.begehung=true;
                a.bildabgleich=false;
                a.bildlupe=false;
                a.text="Wo liegen die Stiegenhäuser? Ordne die erkennbaren Zugänge den gezeichneten Treppen, Wänden und Öffnungen zu. Prüfe Podeste, Geschossversatz und Tonhinweise. Zeige Belege, Alternativen und notwendige Nachaufnahmen.".to_owned();
                a.fokus=true;a.neu=true;
            }
            let aktuell = a.vorschlag.as_ref().map_or(m, |v| &v.neu);
            ui.horizontal_wrapped(|ui|{
                let mut online=!a.ohne_web;
                if a.begehung {online=false;}
                if ui.add_enabled(!a.begehung,Checkbox::new(&mut online,if ki.ist_chatgpt(){"Internet"}else{"Kartendienste"})).on_hover_text(if ki.ist_chatgpt(){"Erlaubt Websuche und den Abruf öffentlicher Kartendaten für die Adresse."}else{"Adress- und Kartenabruf bei öffentlichen Geodiensten. Das Modell hat keinen Webzugriff."}).changed(){a.ohne_web=!online;}
                if ki.bilder(){
                ui.add_enabled(!a.begehung,Checkbox::new(&mut a.bildabgleich,"Bildabgleich")).on_hover_text("Der KI-Agent sucht Passpunkte, berechnet den Kamerastand und prüft projizierte Kanten. Für Korrekturen sind mehrere Blickwinkel erforderlich.");
                ui.add_enabled(!a.bildabgleich&&!a.begehung,Checkbox::new(&mut a.bildlupe,"Bildlupe")).on_hover_text("Ein zusätzlicher Prüfdurchgang wählt bis zu 16 Ausschnitte aus den angehängten Bildern. Danach prüft der Agent die Details in Farbe und mit verstärktem Kontrast.");
                let mut bilder=!a.ohne_bilder;
                if ui.add_enabled(!a.begehung,Checkbox::new(&mut bilder,"3D prüfen")).on_hover_text("Drei Modellansichten und bis zu sechs Überlagerungen mit den Originalen. Bei versetzten Gebäudeteilen zusätzlich zwei frontale Ansichten.").changed(){a.ohne_bilder=!bilder;}
                }
            });
            if a.bildabgleich {
                let wiederholbar=aktuell.kameralaeufe.last().is_some_and(|s|s.basis==s.stand &&
                    agentenlauf::belegnummern(&a.belegnummern).is_ok_and(|nr|nr.iter().copied().eq(s.bilder.iter().map(|b|b.bild))));
                if !wiederholbar{a.bildpunkte_behalten=false;}
                if wiederholbar {
                    ui.checkbox(&mut a.bildpunkte_behalten,"Gespeicherte Bildmarken verwenden")
                        .on_hover_text("Kameras und Bildspuren neu berechnen. Der KI-Agent prüft Originale und Überlagerungen, ohne vorher die Bauteile neu zuzuordnen.");
                }
            }else{a.bildpunkte_behalten=false;}
            let mut adresse=a.adresse.clone().unwrap_or_else(||aktuell.adresse.clone());
            let feld=ui.add(TextEdit::singleline(&mut adresse).hint_text("Straße Hausnummer, Ort").desired_width(ui.available_width()).char_limit(240));
            if std::mem::take(&mut a.ort_fokus){feld.request_focus();feld.scroll_to_me(Some(Align::Center));}
            if feld.changed(){a.adresse=Some(adresse.clone());}
            if a.vorschlag.is_none() && adresse.trim()!=aktuell.adresse && a.adresse.is_some(){
                ui.horizontal_wrapped(|ui|{
                    if ui.button(if adresse.trim().is_empty(){"Adresse lösen"}else{"Adresse übernehmen"}).on_hover_text("Ändert die Projektadresse lokal. Der bisherige Kartenbezug wird gelöst.").clicked(){
                        adresse_merken=Some(adresse.trim().to_owned());
                    }
                    if ui.small_button("Zurück").clicked(){a.adresse=None;}
                });
            }
            if !adresse.is_empty()&&!a.ohne_web && !a.begehung {
                ui.collapsing("Karten und Höhen",|ui|{
                    ui.label(txt("SURVEY fragt die Adresse beim Südtiroler Geodienst ab. Bei einem eindeutigen Treffer lädt es den Kartenausschnitt von OpenStreetMap oder OpenFreeMap. Für den Berghorizont gehen die geographischen Koordinaten an PVGIS. Gespeicherte Daten kannst du offline ansehen."));
                    ui.checkbox(&mut a.neu_abrufen,"Beim Senden neu abrufen");
                    if a.vorschlag.is_none() && ui.button("Karten abrufen · ohne KI").clicked(){kartenabruf=Some(adresse.clone());}
                    if let Some(ort)=aktuell.ort.as_ref().filter(|o|o["adresse"].as_str()==Some(adresse.as_str())){
                        ui.label(txt(format!("{} Gebäudeumrisse",ort["gebaeude"].as_array().map_or(0,Vec::len))));
                        if let Some(q)=ort["weitere_adresspunkte"].as_array().filter(|v|!v.is_empty()){
                            ui.label(txt(format!("Weitere Adresspunkte · {}",q.iter().filter_map(|p|p["nummer"].as_str()).collect::<Vec<_>>().join(", "))));
                        }
                        if let Some(d)=ort["hoehen"]["datensatz"].as_str(){ui.label(txt(format!("Höhenraster · {d}")));}
                        ui.hyperlink_to("© OpenStreetMap-Mitwirkende","https://www.openstreetmap.org/copyright");
                        ui.hyperlink_to("EU-Kommission · PVGIS","https://joint-research-centre.ec.europa.eu/photovoltaic-geographical-information-system-pvgis_en");
                        ui.hyperlink_to("Gemeindenverband und Land Südtirol","https://natur-raum.provinz.bz.it/de/geodienste-nutzen");
                    }
                });
            }
        }
        if a.nachrichten.is_empty() && !m.lauf.is_empty() {
            ui.add_space(6.);
            ui.label(bold("Letzter Entwurf",13.));
            if let Some(l)=m.protokoll.last(){
                if let Some(r)=l.aufrufe.last(){
                    ui.label(txt(format!("{} · {} · {:.0} s",r.anzeige(),if l.aufrufe.len()==1{"1 Aufruf".to_string()}else{format!("{} Aufrufe",l.aufrufe.len())},l.aufrufe.iter().map(|q|q.dauer_ms as f64/1000.).sum::<f64>())))
                     .on_hover_text(l.aufrufe.iter().map(|r|format!("{} · {} · {}",crate::ki::anzeigen(&r.schritt),r.anzeige(),crate::ki::anzeigen(&r.id))).collect::<Vec<_>>().join("\n"));
                }
            }
            let inhalt=m.begehungen.last().filter(|b|b.lauf==m.lauf&&!b.ergebnis.offen.iter().any(|v|v.starts_with("Quelle oder Zeitabschnitt"))).map(|b|b.ergebnis.befund.as_str())
                .unwrap_or_else(||m.protokoll.last().map_or(self.stand.notiz.as_str(),|p|p.antwort.as_str()));
            ui.label(crate::ki::anzeigen(inhalt));
            ui.label(txt(format!("{} Wände · {} Öffnungen",m.waende.len(),m.waende.iter().map(|w|w.oeffnungen.len()).sum::<usize>())));
            if let Some((s,lauf))=m.kameralaeufe.last().and_then(|s|Some((s,m.protokoll.iter().rev().find(|l|l.id==s.lauf)?))){
                if ki.bilder() && edit && !busy && !s.bilder.is_empty() && ui.button("Mit denselben Bildern vorbereiten")
                    .on_hover_text("Wählt die Originale und Zeitpunkte des letzten Bildabgleichs. Die Denkstufe kannst du oben umstellen. Das aktuelle Modell bleibt die Grundlage.")
                    .clicked() && a.originale(&self.platz.belege,m,self.dateiname.as_deref()){
                    a.bildpunkte_behalten=false;
                    a.belegnummern=s.bilder.iter().map(|q|q.bild.to_string()).collect::<Vec<_>>().join(", ");
                    a.text=crate::ki::anzeigen(&lauf.auftrag);
                    a.begehung=false;a.video=Videoweg::Bildfolge;
                    a.bildabgleich=true;
                    a.ohne_bilder=false;
                    a.alle=true;
                    a.neu=true;
                    a.fokus=true;
                }
            }
            if ki.bilder() && edit && !busy && !m.quellen.is_empty() && ui.button("Bildabgleich vorbereiten").clicked(){
                if a.originale(&self.platz.belege,m,self.dateiname.as_deref()){
                    a.begehung=false;a.video=Videoweg::Bildfolge;
                    a.bildabgleich=true;
                    a.ohne_bilder=false;
                    a.text="Vergleiche das Modell räumlich mit den Aufnahmen. Prüfe besonders die Brüstungen und schlage nur durch mehrere Bilder gestützte Korrekturen vor.".into();
                    a.neu=true;a.fokus=true;
                }
            }
            if ki.bilder() && edit && !busy && ui.button("3D-Prüfung vorbereiten")
                .on_hover_text("Hängt vorhandene Originale über ihre Prüfsumme an. Du kannst die Auswahl ändern und dann selbst senden.").clicked(){
                if m.quellen.is_empty() || a.originale(&self.platz.belege,m,self.dateiname.as_deref()){
                    a.ohne_bilder=false;
                    a.begehung=false;
                    a.bildabgleich=false;
                    a.text="Vergleiche die aktuellen 3D-Ansichten mit den verfügbaren Belegen. Korrigiere erkennbare räumliche Fehler und zeige die verbleibenden Unsicherheiten.".into();a.fokus=true;
                }
                a.neu=true;
            }
        }else if ki.aktiv() && a.nachrichten.is_empty(){
            if !edit{
                ui.label("Ein eigenes Aufmaß beginnt mit deinen Plänen, Fotos oder einem Video. Du prüfst die Geometrie im Modell.");
                if primary(ui,"Neues Aufmaß").clicked(){neu=true;}
            }else{
                ui.label(if ki.bilder(){"Was soll ich aus deinen Aufnahmen zeichnen oder an der Auswahl ändern? Du siehst zuerst den Vorschlag."}else{"Was möchtest du am Entwurf prüfen oder ändern? Du siehst zuerst den Vorschlag."});
            }
            ui.add_space(5.);
            ui.label(bold("Vorschläge für deine Frage",12.5));
            for t in [if ki.bilder(){"Rekonstruiere das Gebäude aus den angehängten Unterlagen. Zeige mir die unsicheren Stellen."}else{"Welche Angaben sind im aktuellen Entwurf noch offen?"},"Welche Aufnahme fehlt für diese Wand?"]{
                if ui.add(Button::new(RichText::new(t).color(TEAL)).wrap()).clicked(){a.text=t.into();a.fokus=true;}
            }
            ui.label(txt("„/“ zeigt Schnellbefehle. Mit Rechtsklick ein Bauteil als Bezug wählen."));
        }
        for [frage,antwort] in &a.nachrichten{
            Frame::new().fill(PAPER).corner_radius(8).inner_margin(9).show(ui,|ui|{ui.set_width(ui.available_width());ui.label(bold(frage,13.));});
            ui.label(crate::ki::anzeigen(antwort));
            ui.add_space(6.);
        }
        if let Some(j)=&a.job{
            ui.label(bold(&j.phase,13.).color(TEAL));
            ui.label(txt(&j.frage));ui.horizontal(|ui|{
                ui.spinner();ui.label(txt(format!("{} s",j.start.elapsed().as_secs())));
                if ui.button("Abbrechen").clicked(){j.stop.store(true,Ordering::Relaxed);}
            });
        }
        if !busy{
            bildwahl=super::belege::kameraauswahl(ui,a.vorschau(m).unwrap_or(m));
            if let Some(v)=&mut a.vorschlag{action=entscheidung(ui,v,m,edit);}
            if !a.fehler.is_empty(){
                ui.label(txt(&a.fehler).color(RED));
                if a.korrektur.is_some(){
                    ui.label(txt("Beim nächsten Senden erhält der Agent den abgelehnten Entwurf und den Prüfhinweis."));
                    if ui.button("Korrekturbezug lösen").clicked(){a.korrektur=None;}
                }
            }
            if edit{
                if ki.bilder() && !m.quellen.is_empty() && a.quellen.is_empty() && ui.button("Originale wieder anhängen").clicked(){
                    a.originale(&self.platz.belege,m,self.dateiname.as_deref());
                }
                a.dateien(ui,m,ki);
            }
            if ki.aktiv()&&a.text.starts_with('/'){
                for cmd in ["Welche Maße fehlen?","Überprüfe die Öffnungen dieser Wand.","Ergänze die ausgewählte Ebene anhand der angehängten Bilder."]{
                    if ui.button(cmd).clicked(){a.text=cmd.into();a.fokus=true;}
                }
            }
        }
        if a.neu{ui.scroll_to_cursor(Some(Align::BOTTOM));a.neu=false;}
    });
        let mut senden = false;
        if ki.aktiv() {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(txt("Bezug"));
                ui.add_sized(
                    [ui.available_width() - 94., 22.],
                    Label::new(bold(&scope, 12.5).color(TEAL)).truncate(),
                )
                .on_hover_text(&scope);
                ui.toggle_value(&mut a.alle, "Alles");
            });
            let id = ui.id().with("frage");
            if std::mem::take(&mut a.fokus) {
                ui.memory_mut(|s| s.request_focus(id));
            }
            let enter = self.einrichtung.is_none()
                && !self.suche.offen
                && !busy
                && ui.memory(|m| m.has_focus(id))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            ui.add_sized(
                [ui.available_width(), 45.],
                TextEdit::multiline(&mut a.text)
                    .id(id)
                    .char_limit(12000)
                    .hint_text("Was soll sich ändern?   „/“ für Befehle")
                    .desired_rows(2),
            );
            senden = enter;
            ui.horizontal(|ui|{
        let ziel=ki.anbieter.titel();
        let label=if a.quellen.iter().any(|p|agentenlauf::video(p)){
            if a.video==Videoweg::Original{"ChatGPT · Original + Ton".to_owned()}else{
                format!("{ziel} · {}{}",if a.video==Videoweg::Leser{"Leser"}else{"Bilder"},if ki.ton()&&!a.ton_aus&&a.belegnummern.trim().is_empty(){" + Ton"}else{""})
            }
        }else{
            let zusatz=if ki.ist_chatgpt(){if a.ohne_web||a.begehung{" · ohne Web"}else{" · Web"}}else if !a.ohne_web && !a.begehung{" · Karten"}else{""};
            format!("{ziel}{zusatz} · {} {}",a.quellen.len(),if a.quellen.len()==1{"Datei"}else{"Dateien"})
        };
        ui.add_sized([(ui.available_width()-96.).max(80.),26.],Label::new(txt(&label)).truncate()).on_hover_text(format!("{} erhält Modellkontext, Auftrag, Verlauf und ausgewählte Belege. Ein Direktvideo enthält die ganze Aufnahme mit Ton.",ki.empfaenger()));
            senden|=ui.add_enabled(!busy&&!a.text.trim().is_empty(),Button::new(bold("Senden",13.).color(WHITE)).fill(TEAL).min_size(vec2(82.,30.))).clicked();
    });
        }
        if rundgang {
            self.platz.belege.merken(&a.quellen);
            self.begehung_zeigen();
            return;
        }
        if let Some(n) = bildwahl {
            self.platz.belege.merken(&a.quellen);
            self.platz
                .belege
                .start(&mut self.platz.blatt, a.vorschau(m).unwrap_or(m), n, true);
        }
        if let Some(adresse) = adresse_merken {
            a.adresse_zuruecksetzen();
            let vorher = self.stand.clone();
            if let Some(m) = self.stand.modell.as_mut() {
                m.adresse = adresse;
                m.lage = None;
                m.ort = None;
                m.sonne = None;
                self.platz.blatt.zeit_setzen(None);
            }
            self.merke(vorher, "Projektadresse ändern");
            self.melden(
                "Adresse übernommen · Strg+S speichert den neuen Stand.",
                false,
            );
            return;
        }
        if let Some(adresse) = kartenabruf {
            a.kartenabruf(c, m, adresse);
        }
        if senden {
            a.senden(c, m, scope, ki);
        }
        if let Some(op) = action {
            match op {
                Entscheid::Ja => {
                    if let Some(v) = a
                        .vorschlag
                        .take()
                        .filter(|v| edit && v.alt == *m && v.neu.pruefen().is_ok())
                    {
                        let alt = self.stand.clone();
                        self.platz.belege.merken(&a.quellen);
                        self.stand.modell = Some(v.neu);
                        a.adresse = None;
                        self.platz.blatt.ebene(self.platz.blatt.ebene);
                        self.merke(alt, "KI-Agent · Modellvorschlag");
                        self.melden(
                            "Vorschlag übernommen · Strg+Z nimmt die Änderung zurück.",
                            false,
                        );
                    }
                }
                Entscheid::Nein | Entscheid::Auftrag => {
                    if let Some(v) = a.vorschlag.take() {
                        if matches!(op, Entscheid::Auftrag) {
                            a.text = if a.text.trim().is_empty() {
                                v.frage
                            } else {
                                format!("{}\n{}", v.frage, a.text)
                            };
                            a.fokus = true;
                        }
                    }
                    a.korrektur = None;
                    self.platz.blatt.wahl(None, None);
                    self.platz.blatt.fit();
                }
                Entscheid::Teil {
                    neu,
                    ebene,
                    wand,
                    oeffnung,
                } => {
                    if let Some(v) = a.vorschlag.as_mut().filter(|v| v.alt == *m) {
                        v.zeigen = neu;
                        self.platz.blatt.ebene(ebene);
                        self.platz.blatt.wahl(Some(wand), oeffnung);
                        self.platz.belege.zu(&mut self.platz.blatt);
                        self.platz.karte_schliessen();
                    }
                }
                Entscheid::Ansicht => {
                    self.platz.blatt.wahl(None, None);
                    self.platz.blatt.fit();
                }
                Entscheid::Korrektur => a.fokus = true,
            }
        }
        if neu {
            self.anfordern(Aktion::Neu, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Die Stufe wirklich im geöffneten Arbeitsfenster wechseln. Keine
    /// Konfigurationsdatei und kein Aufruf an ein Modell im Oberflächentest.
    #[test]
    fn denkstufen_im_agenten_waehlen() {
        let ctx = Context::default();
        let m = Modell::neu();
        let mut app = App::neu(&ctx, m.plan(), false, None);
        app.ki = Verbindung::chatgpt();
        app.lade_modell(m);
        assert_eq!(app.seite, Seite::Modell);
        let frame = |app: &mut App, events: Vec<Event>| {
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
                    events,
                    ..Default::default()
                },
                |ctx| app.zeichnen(ctx),
            );
            let mut labels = std::collections::BTreeMap::new();
            for shape in out.shapes {
                if let epaint::Shape::Text(t) = shape.shape {
                    labels.insert(t.galley.text().to_string(), t.pos + t.galley.size() * 0.5);
                }
            }
            labels
        };
        let click = |app: &mut App, p: Pos2| {
            frame(app, vec![Event::PointerMoved(p)]);
            for pressed in [true, false] {
                frame(
                    app,
                    vec![Event::PointerButton {
                        pos: p,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        };
        frame(&mut app, vec![]);
        for stufe in [
            agentenlauf::Denkstufe::Max,
            agentenlauf::Denkstufe::High,
            agentenlauf::Denkstufe::SehrHoch,
        ] {
            let labels = frame(&mut app, vec![]);
            let alt = app.platz.agent.denkstufe.titel();
            let pos = labels
                .iter()
                .find(|(t, _)| t.contains("GPT-6.3 · ") && t.ends_with(alt))
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("Denkstufe fehlt in {:?}", labels.keys()));
            click(&mut app, pos);
            let menue = frame(&mut app, vec![]);
            let ziel = *menue
                .get(stufe.titel())
                .unwrap_or_else(|| panic!("Auswahl fehlt in {:?}", menue.keys()));
            click(&mut app, ziel);
            assert_eq!(app.platz.agent.denkstufe, stufe);
            assert!(app.platz.agent.job.is_none());
            assert!(!app.offen());
        }
    }
}
