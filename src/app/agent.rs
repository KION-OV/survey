//! Vorschau und Bestätigung in derselben Zeichnung. Projektwechsel beendet die laufende Anfrage.
mod bedienung;
mod karte;
mod vergleich;
use super::*;
use crate::atelier::{
    agentenlauf::{
        self,
        kontrolle::{self, Art, Pruefung},
        Antwort, Auftrag, Fehler,
    },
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
    zwischen: Option<Box<Modell>>,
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
    pruefung: Pruefung,
    befund: usize,
    bestaetigt: bool,
    vorher: Option<Box<Vorschlag>>,
    dialogstand: usize,
}
impl Vorschlag {
    fn neu(alt: &Modell, neu: Modell, frage: &str) -> Self {
        Self {
            vergleich: Vergleich::neu(alt, &neu),
            pruefung: Pruefung::neu(alt, &neu),
            befund: 0,
            bestaetigt: false,
            vorher: None,
            dialogstand: 0,
            alt: alt.clone(),
            neu,
            zeigen: true,
            frage: frage.into(),
        }
    }
    fn konflikt(&self) -> bool {
        self.pruefung
            .befunde
            .iter()
            .any(|b| b.art == Art::Widerspruch)
    }
    fn bereit(&self, m: &Modell) -> Result<(), String> {
        if self.alt != *m {
            return Err(
                "Der Projektstand hat sich geändert. Bitte den Auftrag neu stellen.".into(),
            );
        }
        if let Some(s) = &self.pruefung.sperre {
            return Err(s.clone());
        }
        if self.konflikt() && !self.bestaetigt {
            return Err("Zuerst die Widersprüche und mögliche Löschungen prüfen.".into());
        }
        Ok(())
    }
}
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Bereich {
    #[default]
    Dialog,
    Quellen,
    Werkzeuge,
    Ort,
    Verlauf,
}
struct Folge {
    id: String,
    entwurf: String,
    mit_quellen: bool,
    quellen: Vec<PathBuf>,
    nummern: String,
    video: Videoweg,
    bereich: [String; 2],
    anzahl: usize,
    zwischenbilder: bool,
    ton_aus: bool,
    begehung: bool,
    ohne_bilder: bool,
    bildabgleich: bool,
    bildpunkte_behalten: bool,
    bildlupe: bool,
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
    bereich: Bereich,
    folge: Option<Folge>,
    quellseite: usize,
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
        self.folge_beenden();
        self.bereich = Bereich::Dialog;
        self.nachrichten.clear();
        self.korrektur = None;
        self.fehler.clear();
        self.ohne_web = true;
        self.neu_abrufen = false;
        self.ton_aus = true;
        self.ohne_bilder = true;
        if !ki.bilder() {
            self.bildabgleich = false;
            self.bildpunkte_behalten = false;
            self.bildlupe = false;
            self.begehung = false;
        }
        self.video = Videoweg::Bildfolge;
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
            ohne_web: true,
            ohne_bilder: true,
            ton_aus: true,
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
        self.bereich = Bereich::Quellen;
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
        self.ton_aus = true;
        self.bildabgleich = false;
        self.bildlupe = false;
        if let Some(f) = &mut self.folge {
            f.mit_quellen = false;
        }
    }
    pub(super) fn zur_begehung(&mut self, lauf: String, frage: String) {
        self.folge_beenden();
        self.bereich = Bereich::Dialog;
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
            zwischen: None,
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
        if let Some(zwischen) = self
            .job
            .as_ref()
            .filter(|j| &j.basis == m)
            .and_then(|j| j.zwischen.as_deref())
        {
            return Some(zwischen);
        }
        self.vorschlag
            .as_ref()
            .filter(|v| v.zeigen && &v.alt == m)
            .map(|p| &p.neu)
    }
    fn folge_beenden(&mut self) {
        if let Some(f) = self.folge.take() {
            self.text = f.entwurf;
            self.quellen = f.quellen;
            self.belegnummern = f.nummern;
            self.video = f.video;
            [self.von, self.bis] = f.bereich;
            self.anzahl = f.anzahl;
            self.zwischenbilder = f.zwischenbilder;
            self.ton_aus = f.ton_aus;
            self.begehung = f.begehung;
            self.ohne_bilder = f.ohne_bilder;
            self.bildabgleich = f.bildabgleich;
            self.bildpunkte_behalten = f.bildpunkte_behalten;
            self.bildlupe = f.bildlupe;
            self.korrektur = None;
            self.fehler.clear();
        }
    }
    fn nachpruefen(&mut self, id: String, mut frage: String) {
        if self.job.is_some() || self.folge.is_some() || self.vorschlag.is_none() {
            return;
        }
        if let Some(v) = &self.vorschlag {
            frage.push_str(&v.vergleich.unterschied(&id));
        }
        self.folge = Some(Folge {
            id,
            entwurf: std::mem::replace(&mut self.text, frage),
            mit_quellen: false,
            quellen: self.quellen.clone(),
            nummern: self.belegnummern.clone(),
            video: self.video,
            bereich: [self.von.clone(), self.bis.clone()],
            anzahl: self.anzahl,
            zwischenbilder: self.zwischenbilder,
            ton_aus: self.ton_aus,
            begehung: self.begehung,
            ohne_bilder: self.ohne_bilder,
            bildabgleich: self.bildabgleich,
            bildpunkte_behalten: self.bildpunkte_behalten,
            bildlupe: self.bildlupe,
        });
        self.ohne_bilder = true;
        self.video = Videoweg::Bildfolge;
        self.ton_aus = true;
        self.bereich = Bereich::Dialog;
        self.korrektur = None;
        self.fehler.clear();
        self.fokus = true;
        self.neu = true;
    }
    fn mit_quellen(&self) -> bool {
        self.folge.as_ref().is_none_or(|f| f.mit_quellen)
    }
    fn uebernehmen(&mut self, m: &Modell) -> Result<Modell, String> {
        if self.job.is_some() || self.folge.is_some() {
            return Err("Erst die Nachprüfung abschließen oder abbrechen.".into());
        }
        let v = self.vorschlag.as_ref().ok_or("Kein Vorschlag vorhanden.")?;
        v.bereit(m)?;
        v.neu.pruefen()?;
        self.korrektur = None;
        self.fehler.clear();
        self.adresse = None;
        Ok(self.vorschlag.take().unwrap().neu)
    }
    fn vorige_fassung(&mut self) {
        if let Some(v) = self.vorschlag.as_mut().and_then(|v| v.vorher.take()) {
            self.nachrichten.truncate(v.dialogstand);
            self.vorschlag = Some(*v);
            self.korrektur = None;
            self.fehler.clear();
            self.neu = true;
        }
    }
    fn mass_offen(&mut self, m: &Modell, id: &str, mass: kontrolle::Mass) -> Result<(), String> {
        let v = self
            .vorschlag
            .as_ref()
            .filter(|v| v.alt == *m && self.job.is_none() && self.folge.is_none())
            .ok_or("Bitte die Vorschau am aktuellen Stand erneut öffnen.")?;
        let neu = mass.offen_lassen(m, &v.neu, id)?;
        let mut aktualisiert = Vorschlag::neu(m, neu, &v.frage);
        aktualisiert.vergleich.seite = v.vergleich.seite;
        aktualisiert.befund = aktualisiert
            .pruefung
            .befunde
            .iter()
            .position(|b| b.id == id)
            .unwrap_or(0);
        aktualisiert.dialogstand = self.nachrichten.len();
        if let Some(mut alt) = self.vorschlag.take() {
            alt.vorher = None;
            aktualisiert.vorher = Some(Box::new(alt));
        }
        self.vorschlag = Some(aktualisiert);
        self.korrektur = None;
        self.fehler.clear();
        self.neu = true;
        Ok(())
    }
    /// Vorprüfung ohne Zugriff auf Dateien, Konto oder Modellserver.
    fn vorbereiten<'a>(
        &'a self,
        m: &'a Modell,
        bezug: String,
        ki: &Verbindung,
    ) -> Result<(Auftrag, &'a Modell), String> {
        let basis = if let Some(v) = &self.vorschlag {
            if m != &v.alt {
                return Err(
                    "Entwurf inzwischen geändert. Den alten Vorschlag zuerst verwerfen.".into(),
                );
            }
            &v.neu
        } else {
            if self.folge.is_some() {
                return Err("Für die Nachprüfung fehlt die Vorschau.".into());
            }
            m
        };
        let normal = self.folge.is_none();
        let dateien = if self.mit_quellen() {
            self.quellen.clone()
        } else {
            Vec::new()
        };
        let belegnummern = if self.mit_quellen() {
            agentenlauf::belegnummern(&self.belegnummern)?
        } else {
            Vec::new()
        };
        let exakt = !belegnummern.is_empty();
        let film = dateien.iter().any(|p| agentenlauf::video(p));
        let begehung = normal && self.begehung;
        let video = if normal && film {
            self.video
        } else {
            Videoweg::Bildfolge
        };
        if !ki.bilder() && (!dateien.is_empty() || exakt) {
            return Err(
                "Dieses Modell verarbeitet Text. Anhänge lösen oder ein Bildmodell wählen.".into(),
            );
        }
        if (exakt || begehung || (normal && (self.bildabgleich || self.bildlupe)))
            && dateien.is_empty()
        {
            return Err("Unter Quellen die benötigten Originale auswählen.".into());
        }
        if exakt {
            let folge = crate::atelier::bildbezug::bildfolge(&basis.quellen);
            for &n in &belegnummern {
                let b = folge
                    .get(n - 1)
                    .ok_or_else(|| format!("Bild #{n} fehlt in diesem Stand."))?;
                if !dateien
                    .iter()
                    .any(|p| p.file_name().is_some_and(|s| s == b.name.as_str()))
                {
                    return Err(format!(
                        "Bild #{n} · {} fehlt in der Auswahl. Bitte das Original anhängen.",
                        b.name
                    ));
                }
            }
        }
        if video == Videoweg::Original
            && (exakt
                || !self.von.trim().is_empty()
                || !self.bis.trim().is_empty()
                || self.zwischenbilder
                || dateien.len() != 1)
        {
            return Err("Für das Originalvideo genau einen ganzen Film auswählen.".into());
        }
        if video == Videoweg::Leser && exakt {
            return Err("Für gespeicherte Bildnummern die Bildfolge wählen.".into());
        }
        let zeit = |s: &str| -> Result<Option<f64>, String> {
            if !film || exakt || s.trim().is_empty() {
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
        let von = zeit(&self.von)?.unwrap_or(0.);
        let bis = zeit(&self.bis)?;
        if bis.is_some_and(|b| b <= von) {
            return Err("Das Ende des Ausschnitts muss nach dem Start liegen.".into());
        }
        let bildabgleich = normal && self.bildabgleich && !begehung;
        let internet = normal && !self.ohne_web && !begehung;
        let a = Auftrag {
            ki: ki.clone(),
            nachpruefung: self.folge.as_ref().map(|f| f.id.clone()),
            video,
            ton: normal
                && ki.ton()
                && film
                && !exakt
                && (!self.ton_aus || video == Videoweg::Original),
            begehung,
            begehungsbezug: if normal {
                self.begehungsbezug.clone()
            } else {
                String::new()
            },
            denkstufe: self.denkstufe,
            bildabgleich,
            bildpunkte_behalten: bildabgleich && self.bildpunkte_behalten,
            frage: self.text.trim().to_owned(),
            adresse: if normal {
                self.adresse
                    .clone()
                    .unwrap_or_else(|| basis.adresse.clone())
            } else {
                basis.adresse.clone()
            },
            internet,
            selbstpruefung: ki.bilder() && !self.ohne_bilder && !begehung,
            bildlupe: normal && self.bildlupe && !bildabgleich && !begehung,
            neu_abrufen: internet && self.neu_abrufen,
            dateien,
            bezug: self.folge.as_ref().map_or(bezug, |f| {
                format!("Nachprüfung · {} · aktuelle Vorschau", f.id)
            }),
            verlauf: self
                .nachrichten
                .iter()
                .skip(self.nachrichten.len().saturating_sub(6))
                .cloned()
                .collect(),
            einzelbilder: self.anzahl,
            belegnummern,
            zwischenbilder: !exakt && self.zwischenbilder && film,
            von,
            bis,
            korrektur: self.korrektur.clone(),
        };
        Ok((a, basis))
    }
    fn senden(&mut self, ctx: &Context, m: &Modell, bezug: String, ki: &Verbindung) {
        if self.job.is_some() || self.text.trim().is_empty() {
            return;
        }
        if let Err(e) = ki.bereit() {
            self.fehler = e;
            return;
        }
        let (a, q) = match self.vorbereiten(m, bezug, ki) {
            Ok((a, basis)) => (a, basis.clone()),
            Err(e) => {
                self.fehler = e;
                self.neu = true;
                return;
            }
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
            zwischen: None,
            ort: false,
            start: std::time::Instant::now(),
        });
        self.text.clear();
        self.bereich = Bereich::Dialog;
        self.neu = true;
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
                agentenlauf::Phase::Pruefung(modell)
                    if &j.basis == m && !j.stop.load(Ordering::Relaxed) =>
                {
                    j.zwischen = Some(modell);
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
        self.neu = true;
        if j.stop.load(Ordering::Relaxed) {
            self.fehler = "Abgebrochen. Der vorherige Stand bleibt erhalten.".into();
            if !j.ort && self.text.is_empty() {
                self.text = j.frage.clone();
            }
            return j.zwischen.is_some();
        }
        if &j.basis != m {
            self.fehler="Während des Auftrags wurde weitergezeichnet. Bitte für den aktuellen Stand erneut senden.".into();
            if !j.ort && self.text.is_empty() {
                self.text = j.frage.clone();
            }
            return false;
        }
        let mut fit = j.zwischen.is_some();
        match result {
            Ok(r) => {
                self.folge_beenden();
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
                    let mut v = Vorschlag::neu(m, neu, &j.frage);
                    v.dialogstand = self.nachrichten.len();
                    if let Some(mut alt) = self.vorschlag.take() {
                        v.frage.clone_from(&alt.frage);
                        alt.vorher = None;
                        v.vorher = Some(Box::new(alt));
                    }
                    self.vorschlag = Some(v);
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
            if ki.bilder()
                && (if self.quellen.is_empty() {
                    primary(ui, crate::sprache::t("Aufnahmen auswählen"))
                } else {
                    ui.button(crate::sprache::t("Weitere anhängen"))
                })
                .clicked()
            {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter(
                        crate::sprache::t("Pläne, Fotos oder Video"),
                        &[
                            "jpg", "jpeg", "png", "heic", "heif", "mp4", "mov", "avi", "mkv",
                            "m4v", "webm",
                        ],
                    )
                    .pick_files()
                {
                    if let Err(e) = self.anhaengen(&files) {
                        self.fehler = e;
                    }
                }
            }
            if !self.quellen.is_empty() && ui.button(crate::sprache::t("Alle lösen")).clicked() {
                self.anhaenge_loesen();
            }
        });
        if !self.quellen.is_empty() {
            CollapsingHeader::new(crate::sprache::satz!(
                "{} Anhänge · Auswahl prüfen",
                self.quellen.len()
            ))
            .id_salt("anhangliste")
            .default_open(true)
            .show(ui, |ui| {
                self.quellen.retain(|p| {
                    ui.horizontal(|ui| {
                        let weg = ui.small_button("×").clicked();
                        ui.add(
                            Label::new(txt(p.file_name().unwrap_or_default().to_string_lossy()))
                                .truncate(),
                        )
                        .on_hover_text(p.to_string_lossy());
                        !weg
                    })
                    .inner
                });
            });
            if self.quellen.is_empty() {
                self.anhaenge_loesen();
                return;
            }
            if !ki.bilder() {
                ui.label(txt("Die Anhänge bleiben lokal. Für die Auswertung ein Modell mit Bildeingabe wählen.").color(WARNUNG));
                return;
            }
            let video = self.quellen.iter().any(|p| agentenlauf::video(p));
            if let Some(f) = &mut self.folge {
                ui.checkbox(
                    &mut f.mit_quellen,
                    crate::sprache::t("Auswahl für die Nachprüfung verwenden"),
                );
                if video {
                    ui.label(txt("Nur Einzelbilder · kein Ton und kein Originalvideo."));
                }
            } else {
                ui.checkbox(&mut self.begehung,crate::sprache::t("Nur Begehung und Stiegenhäuser"))
                .on_hover_text(crate::sprache::t("Der KI-Agent untersucht die Aufnahmen und verortet mögliche Erschließungen an bestehenden Bauteilen. Die Geometrie bleibt unverändert."));
            }
            if video && self.folge.is_none() {
                ComboBox::from_id_salt("agent-videoweg")
                    .width(ui.available_width() - 12.)
                    .selected_text(self.video.titel())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.video,
                            Videoweg::Bildfolge,
                            crate::sprache::t("Bildfolge"),
                        );
                        if ki.leser() {
                            ui.selectable_value(
                                &mut self.video,
                                Videoweg::Leser,
                                crate::sprache::t("Lokaler Videoleser"),
                            );
                        }
                        if ki.ist_chatgpt() {
                            ui.selectable_value(
                                &mut self.video,
                                Videoweg::Original,
                                crate::sprache::t("Originalvideo an ChatGPT"),
                            );
                        }
                    });
                match self.video {
                    Videoweg::Original => {
                        ui.label(txt("Senden überträgt das vollständige Original mit Ton an OpenAI Video Understanding. Eine MP4- oder WebM-Datei auswählen.").color(WARNUNG));
                        if !self.belegnummern.is_empty()
                            || !self.von.is_empty()
                            || !self.bis.is_empty()
                            || self.zwischenbilder
                        {
                            if ui
                                .button(crate::sprache::t(
                                    "Bildauswahl lösen und ganzen Film verwenden",
                                ))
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
                            if ui
                                .checkbox(&mut ton, crate::sprache::t("Tonspur auswerten"))
                                .changed()
                            {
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
                && (!video || self.video == Videoweg::Bildfolge || self.folge.is_some())
            {
                ui.horizontal(|ui|{
                    ui.label(txt("Bildnummern"));
                    ui.add(TextEdit::singleline(&mut self.belegnummern).hint_text("z. B. 1, 4–9").desired_width(110.).char_limit(450))
                        .on_hover_text(crate::sprache::t("Leer für eine neue Auswahl. Mit Nummern werden nur diese gespeicherten Originalbilder und Filmzeitpunkte verwendet. Bis 48 pro Auftrag."));
                    if !self.belegnummern.is_empty()&&ui.small_button("×").clicked(){self.belegnummern.clear();}
                });
                if !self.belegnummern.trim().is_empty() {
                    let alle = crate::atelier::bildbezug::bildfolge(&m.quellen);
                    match agentenlauf::belegnummern(&self.belegnummern) {
                        Ok(n) => {
                            if let Some(k) = n.iter().find(|k| **k > alle.len()) {
                                ui.label(
                                    txt(crate::sprache::satz!(
                                        "Bild #{k} fehlt im aktuellen Projekt."
                                    ))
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
                                    txt(crate::sprache::satz!(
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
                if self.folge.is_some() || !self.begehung || self.video == Videoweg::Bildfolge {
                    let text = if self.video == Videoweg::Bildfolge {
                        "Bilder je Video"
                    } else {
                        "Für Geometrie"
                    };
                    ui.add(Slider::new(&mut self.anzahl, 1..=agentenlauf::MAX_BILDER).text(text));
                }
                if self.video == Videoweg::Original && self.folge.is_none() {
                    return;
                }
                if self.folge.is_none()
                    && self.video == Videoweg::Leser
                    && !self.belegnummern.trim().is_empty()
                    && ui
                        .button(crate::sprache::t("Bisherige Bildnummern lösen"))
                        .clicked()
                {
                    self.belegnummern.clear();
                }
                if self.folge.is_none() && self.begehung && self.video == Videoweg::Leser {
                    self.zwischenbilder = false;
                } else {
                    ui.checkbox(&mut self.zwischenbilder,crate::sprache::t("Ergänzende Videobilder suchen"))
                        .on_hover_text(crate::sprache::t("Wählt im selben Video neue Zeitpunkte zwischen bereits verwendeten Bildern. Die bisherigen Bildnummern bleiben erhalten."));
                }
                ui.horizontal(|ui| {
                    ui.label(txt("Sekunden"));
                    ui.add(
                        TextEdit::singleline(&mut self.von)
                            .hint_text(crate::sprache::t("Start"))
                            .desired_width(54.),
                    );
                    ui.add(
                        TextEdit::singleline(&mut self.bis)
                            .hint_text(crate::sprache::t("Ende"))
                            .desired_width(54.),
                    );
                });
            }
        }
    }
}
enum Entscheid {
    Ja,
    Nein,
    Ansicht,
    Korrektur,
    Auftrag,
    Zurueck,
    Nachpruefung(String, String),
    MassOffen(String, kontrolle::Mass),
    Teil {
        neu: bool,
        ebene: usize,
        wand: usize,
        oeffnung: Option<usize>,
    },
}

impl App {
    pub(super) fn agent_panel(&mut self, ui: &mut Ui, m: &Modell, c: &Context) {
        let edit = self.stand.modell.is_some();
        if edit
            && self.platz.agent.job.is_none()
            && self.platz.agent.vorschlag.is_none()
            && self.platz.agent.folge.is_none()
            && self.platz.agent.bereich == Bereich::Dialog
        {
            let mode = ui.id().with(("messgespraech", &m.id));
            let mut field = ui.data(|d| d.get_temp::<bool>(mode)).unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut field, false, crate::sprache::t("Modell"));
                ui.selectable_value(&mut field, true, crate::sprache::t("Aufnahme und Maße"));
            });
            ui.data_mut(|d| d.insert_temp(mode, field));
            if field {
                ScrollArea::vertical().id_salt("messdialog").auto_shrink([false,false]).show(ui,|ui|{
                    ui.set_width(ui.available_width());
                    ui.label(txt("Beschreibe, was am Aufnahmeort fehlt oder welches Fenster du nachmessen willst. Eine Kennung oder die Auswahl im Modell genügt."));
                    self.aufmass_dialog(ui,Some(m));
                });
                return;
            }
        }
        let ki = &self.ki;
        let a = &mut self.platz.agent;
        let alte_wahl = if a.job.is_some() {
            let alt = a.vorschau(m).unwrap_or(m);
            let b = &self.platz.blatt;
            b.objekt(alt).map(|w| {
                b.loch
                    .and_then(|k| w.oeffnungen.get(k))
                    .map_or(&w.id, |o| &o.id)
                    .clone()
            })
        } else {
            None
        };
        if a.pruefen(c, m) {
            self.platz.blatt.fit();
            if let Some(p) = a.vorschau(m) {
                if m.waende.is_empty() && !p.waende.is_empty() {
                    self.platz
                        .blatt
                        .ebene(p.ebenen.iter().position(|e| e.z == Some(0.)).unwrap_or(0));
                    self.platz
                        .blatt
                        .ansicht(crate::atelier::zeichnung::Sicht::Raum);
                }
                if let Some([az, el]) = p.ausbau.as_ref().and_then(|a| a.blick) {
                    self.platz.blatt.drehung = (az as f32).to_radians();
                    self.platz.blatt.blick = (el as f32).to_radians().clamp(0.03, 1.55);
                }
            }

            let jetzt = a.vorschau(m).unwrap_or(m);
            if let Some(Entscheid::Teil {
                ebene,
                wand,
                oeffnung,
                ..
            }) = alte_wahl
                .as_deref()
                .and_then(|id| vergleich::sprung(jetzt, id, true))
            {
                self.platz.blatt.ebene(ebene);
                self.platz.blatt.wahl(Some(wand), oeffnung);
            } else {
                self.platz.blatt.wahl(None, None);
            }
        }
        let busy = a.job.is_some();
        if a.ort_fokus && edit && !busy && a.folge.is_none() {
            a.bereich = Bereich::Ort;
            a.fokus = false;
        }
        a.menue(ui, ki, &mut self.ki_oeffnen, edit);
        let ziel = a.vorschau(m).unwrap_or(m);
        let bezug = bedienung::Bezug::neu(
            ziel,
            &self.platz.blatt,
            a.alle,
            a.folge.as_ref().map(|f| f.id.as_str()),
        );
        let mut neu = false;
        let mut action = None;
        let mut kartenabruf = None;
        let mut adresse_merken = None;
        let mut bildwahl = None;
        let mut rundgang = false;
        let platz = if !ki.aktiv() {
            0.
        } else if edit {
            158.
        } else {
            125.
        };
        let h = (ui.available_height() - platz).max(64.);
        let mut scroll = ScrollArea::vertical()
            .id_salt(("agent-projekt", a.bereich as u8))
            .auto_shrink([false, false])
            .max_height(h);
        if std::mem::take(&mut a.neu) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(ui,|ui|{
            ui.set_width(ui.available_width());
            if let Some(j)=&a.job{
                ui.label(bold(&j.phase,13.).color(TEAL));
                ui.horizontal(|ui|{
                    ui.spinner();
                    ui.label(txt(format!("{} s",j.start.elapsed().as_secs())));
                    if j.stop.load(Ordering::Relaxed) {
                        ui.label(txt("Wird abgebrochen …"));
                    } else if ui.button(crate::sprache::t("Abbrechen")).clicked(){
                        j.stop.store(true,Ordering::Relaxed);
                    }
                });
                if j.zwischen.is_some(){ui.label(txt("Zwischenstand · Die Prüfung läuft noch.").color(WARNUNG));}
                ui.label(txt(&j.frage));
                return;
            }
            if !a.fehler.is_empty() {
                ui.label(txt(crate::ki::anzeigen(&a.fehler)).color(RED));
                if a.korrektur.is_some(){
                    ui.label(txt("Beim nächsten Senden erhält der Agent den abgelehnten Entwurf und den Prüfhinweis."));
                    if ui.button(crate::sprache::t("Korrekturbezug lösen")).clicked(){a.korrektur=None;}
                }
                ui.separator();
            }
            if a.bereich!=Bereich::Dialog {
                let name=match a.bereich {
                    Bereich::Quellen=>"Quellen und Video",
                    Bereich::Werkzeuge=>"Bildprüfung und Begehung",
                    Bereich::Ort=>"Adresse und Internet",
                    Bereich::Verlauf=>"Gespräch",
                    Bereich::Dialog=>unreachable!(),
                };
                if ui.link(crate::sprache::t("‹ Zum Auftrag")).clicked(){a.bereich=Bereich::Dialog;a.neu=true;return;}
                ui.label(bold(name,15.));
                match a.bereich {
                    Bereich::Quellen | Bereich::Werkzeuge=>{
                        // Die Quellen des noch nicht angenommenen Entwurfs sind
                        // bereits nummeriert. Kein Klonen aller Medien je Frame.
                        let v=a.vorschlag.take();
                        let aktuell=v.as_ref().filter(|v|v.alt==*m).map_or(m,|v|&v.neu);
                        if a.bereich==Bereich::Quellen {
                            bildwahl=a.quellenwahl(ui,ki,aktuell,&bezug,&self.platz.belege,self.dateiname.as_deref());
                        }else{
                            rundgang=bedienung::werkzeuge(ui,a,aktuell,ki,&self.platz.belege,self.dateiname.as_deref());
                        }
                        a.vorschlag=v;
                    }
                    Bereich::Ort=>(adresse_merken,kartenabruf)=bedienung::ort(ui,a,m,ki),
                    Bereich::Verlauf=>bedienung::verlauf(ui,a,m,&self.stand.notiz),
                    Bereich::Dialog=>{}
                }
                return;
            }
            if a.text.starts_with('/') && ki.aktiv() {
                for cmd in ["Welche Maße fehlen?","Welche Belege widersprechen sich?","Was muss ich von welchem Standpunkt nachaufnehmen?"]{
                    if ui.add(Button::new(cmd).wrap()).clicked(){a.vorlage(cmd);}
                }
            }
            if let Some(f)=&mut a.folge {
                ui.label(bold(crate::sprache::satz!("Nachprüfung · {}",f.id),15.));
                ui.label(txt("Prüfe die Frage unten. Der Auftrag ist auf dieses Bauteil beschränkt. Keine Kartenabfrage und kein Ton."));
                if !a.quellen.is_empty() && ki.bilder() {
                    ui.checkbox(&mut f.mit_quellen,crate::sprache::t("Ausgewählte Anhänge verwenden"));
                }
                if ki.bilder(){
                    let mut bilder=!a.ohne_bilder;
                    if ui.checkbox(&mut bilder,crate::sprache::t("3D-Ansichten einbeziehen")).changed(){a.ohne_bilder=!bilder;}
                }
                if ui.button(crate::sprache::t("Zurück zur Vorschau")).clicked(){a.folge_beenden();a.neu=true;}
                if let Some(v)=a.vorschlag.as_ref(){
                    if v.alt!=*m {ui.label(txt("Der Projektstand hat sich geändert.").color(RED));}
                    bezug.kontext(ui,&v.neu);
                }
                return;
            }
            if let Some(v)=&mut a.vorschlag {
                if a.nachrichten.len() > v.dialogstand {
                    if let Some([_,antwort])=a.nachrichten.last(){
                        ui.label(bold("Rückmeldung zum Vorschlag",13.));
                        ui.label(crate::ki::anzeigen(antwort));
                    }
                }
                action=karte::zeigen(ui,v,m,edit,ki.aktiv(),bezug.id.as_deref());
                if !v.zeigen {ui.label(txt("Korrekturen beziehen sich auf die Nachher-Fassung.").color(WARNUNG));}
                if let Some([frage,antwort])=a.nachrichten.last().filter(|_|a.nachrichten.len()==v.dialogstand){
                    ui.label(bold(crate::ki::anzeigen(frage),13.));
                    ui.label(crate::ki::anzeigen(antwort));
                }
                bildwahl=super::belege::kameraauswahl(ui,if v.zeigen && v.alt==*m{&v.neu}else{m});
                if !a.begehungsbezug.is_empty() || v.neu.begehungen.len()>m.begehungen.len(){
                    if ui.button(crate::sprache::t("Begehung öffnen")).clicked(){rundgang=true;}
                }
                return;
            }
            if !ki.aktiv() {
                ui.label(bold("Ohne KI arbeiten",15.));
                ui.label(crate::sprache::t("Du kannst zeichnen und messen. Für eine Auswertung mit dem Agenten wählst du zuerst ein Modell."));
                if primary(ui,crate::sprache::t("KI einrichten …")).clicked(){self.ki_oeffnen=true;}
                if ui.button(crate::sprache::t("Lokalen Messassistenten öffnen")).clicked(){self.platz.lokal=true;}
                if !edit&&ui.button(crate::sprache::t("Neues Aufmaß")).clicked(){neu=true;}
                if !a.text.trim().is_empty(){ui.label(txt("Deine noch nicht gesendete Eingabe bleibt erhalten."));}
                return;
            }
            if !a.begehungsbezug.is_empty(){
                if let Some(n)=m.begehungen.iter().position(|v|v.lauf==a.begehungsbezug){
                    ui.horizontal_wrapped(|ui|{
                        ui.label(txt(crate::sprache::satz!("Rückfrage · Begehung {}",n+1)).color(TEAL));
                        if ui.small_button(crate::sprache::t("Bezug lösen")).clicked(){a.begehungsbezug.clear();}
                    });
                }else{a.begehungsbezug.clear();}
            }
            if let Some((letzte,fruehere))=a.nachrichten.split_last(){
                if !fruehere.is_empty() && ui.link(crate::sprache::satz!("Gespräch · {} Beiträge",a.nachrichten.len())).clicked(){
                    a.bereich=Bereich::Verlauf;
                }
                ui.label(bold(crate::ki::anzeigen(&letzte[0]),13.));
                ui.label(crate::ki::anzeigen(&letzte[1]));
                ui.separator();
            }
            if !edit {
                ui.label(bold("Eigenes Aufmaß beginnen",15.));
                ui.label(txt("Der PLAN-Stand ist schreibgeschützt. Für Änderungen brauchst du einen eigenen Entwurf."));
                if primary(ui,crate::sprache::t("Neues Aufmaß")).clicked(){neu=true;}
            } else if m.waende.is_empty() && a.quellen.is_empty() && ki.bilder() {
                ui.label(bold("Was möchtest du aufnehmen?",15.));
                ui.label(crate::sprache::t("Ziehe Pläne, Fotos oder ein Video auf die Zeichnung. Prüfe die Auswahl vor dem Senden."));
                if m.quellen.is_empty(){a.dateien(ui,m,ki);}
                else if primary(ui,crate::sprache::t("Aufnahmen auswählen")).clicked(){a.bereich=Bereich::Quellen;}
            } else {
                bezug.kontext(ui,m);
                if !ki.bilder(){ui.label(txt("Nur Text · für Aufnahmen ein Bildmodell wählen."));}
                if !a.quellen.is_empty() {
                    let namen=a.quellen.iter().take(3).filter_map(|p|p.file_name()).map(|n|n.to_string_lossy()).collect::<Vec<_>>().join(", ");
                    let mehr=a.quellen.len().saturating_sub(3);
                    ui.label(txt(if mehr>0{crate::sprache::satz!("{namen} · {mehr} weitere")}else{namen}));
                }
                ui.add_space(4.);
                ui.label(bold("Nächste Frage",13.));
                let frage=if a.begehung {"Welche Zugänge, Treppen und Podeste sind in den gewählten Aufnahmen erkennbar?"}
                    else if m.waende.is_empty() && !ki.bilder() {"Welche Maße muss ich für die erste Wand vor Ort erfassen?"}
                    else {&bezug.frage};
                let frage=crate::sprache::t(frage);
                if ui.add(Button::new(RichText::new(frage).color(TEAL)).wrap().frame(false))
                    .on_hover_text(crate::sprache::t("In die Eingabe übernehmen und bearbeiten")).clicked(){a.vorlage(frage);}
                if !m.lauf.is_empty() && a.nachrichten.is_empty(){
                    ui.collapsing(crate::sprache::t("Letzter Entwurf"),|ui|bedienung::verlauf(ui,a,m,&self.stand.notiz));
                }
            }
            bildwahl=super::belege::kameraauswahl(ui,m);
        });
        let senden = ki.aktiv()
            && a.eingabe(
                ui,
                ki,
                &bezug,
                edit,
                self.einrichtung.is_none() && !self.suche.offen,
            );
        if rundgang {
            self.platz.belege.merken(&a.quellen);
            self.begehung_zeigen();
            return;
        }
        if let Some(n) = bildwahl {
            self.platz.belege.merken(&a.quellen);
            if let Some(v) = a.vorschlag.as_mut().filter(|v| v.alt == *m) {
                if n > crate::atelier::bildbezug::bildfolge(&m.quellen).len() {
                    v.zeigen = true;
                }
            }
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
                crate::sprache::t("Adresse übernommen · Strg+S speichert den neuen Stand."),
                false,
            );
            return;
        }
        if let Some(adresse) = kartenabruf {
            a.bereich = Bereich::Dialog;
            a.kartenabruf(c, m, adresse);
        }
        if senden && action.is_none() {
            if a.mit_quellen() {
                self.platz.belege.merken(&a.quellen);
            }
            a.senden(c, m, bezug.titel, ki);
        }
        if let Some(op) = action {
            match op {
                Entscheid::Ja if edit => match a.uebernehmen(m) {
                    Ok(modell) => {
                        let alt = self.stand.clone();
                        self.platz.belege.merken(&a.quellen);
                        self.stand.modell = Some(modell);
                        self.platz.blatt.ebene(self.platz.blatt.ebene);
                        self.merke(alt, "KI-Agent · Modellvorschlag");
                        self.melden(
                            crate::sprache::t(
                                "Vorschlag übernommen · Strg+Z nimmt die Änderung zurück.",
                            ),
                            false,
                        );
                    }
                    Err(e) => a.fehler = e,
                },
                Entscheid::Ja => {}
                Entscheid::Nein | Entscheid::Auftrag => {
                    if let Some(v) = a.vorschlag.take() {
                        if matches!(op, Entscheid::Auftrag) {
                            let text = v
                                .vorher
                                .as_ref()
                                .map_or_else(|| v.frage.clone(), |p| p.frage.clone());
                            if a.text.trim().is_empty() {
                                a.text = text;
                            } else if a.text != text {
                                a.text = format!("{text}\n{}", a.text);
                            }
                            a.fokus = true;
                        }
                    }
                    a.korrektur = None;
                    a.fehler.clear();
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
                        a.alle = false;
                        self.platz.blatt.ebene(ebene);
                        self.platz.blatt.wahl(Some(wand), oeffnung);
                        self.platz.belege.zu(&mut self.platz.blatt);
                        self.platz.karte_schliessen();
                    }
                }
                Entscheid::Ansicht => {
                    self.platz.blatt.wahl(None, None);
                    self.platz.belege.zu(&mut self.platz.blatt);
                }
                Entscheid::Korrektur => a.fokus = true,
                Entscheid::Zurueck => {
                    a.vorige_fassung();
                    self.platz.blatt.wahl(None, None);
                    self.platz.belege.zu(&mut self.platz.blatt);
                }
                Entscheid::MassOffen(id, mass) => {
                    if edit {
                        match a.mass_offen(m, &id, mass) {
                            Ok(()) => {
                                self.platz.blatt.wahl(None, None);
                                self.platz.belege.zu(&mut self.platz.blatt);
                            }
                            Err(e) => {
                                a.fehler = e;
                                a.neu = true;
                            }
                        }
                    }
                }
                Entscheid::Nachpruefung(id, frage) => {
                    if let Some(v) = a.vorschlag.as_mut().filter(|v| v.alt == *m) {
                        let ziel = vergleich::sprung(&v.neu, &id, true)
                            .or_else(|| vergleich::sprung(&v.alt, &id, false));
                        if let Some(Entscheid::Teil {
                            neu,
                            ebene,
                            wand,
                            oeffnung,
                        }) = ziel
                        {
                            v.zeigen = neu;
                            self.platz.blatt.ebene(ebene);
                            self.platz.blatt.wahl(Some(wand), oeffnung);
                            self.platz.belege.zu(&mut self.platz.blatt);
                        }
                        a.nachpruefen(id, frage);
                    }
                }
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
    use crate::atelier::{zeichnung::Blatt, Oeffnung, Wand};

    fn stand() -> Modell {
        let mut m = Modell::neu();
        m.waende.push(Wand {
            id: "West".into(),
            a: [1., 0.],
            b: [7., 0.],
            hoehe: Some(3.),
            oeffnungen: vec![Oeffnung {
                id: "F-9".into(),
                art: "Fenster".into(),
                ab: 1.,
                breite: 1.2,
                quelle: "Bild #1".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        m.quellen.push(format!(
            "Rundgang.mp4 · SHA256 {} · 4.500 s",
            "a".repeat(64)
        ));
        m
    }

    #[test]
    fn nachpruefung_startet_ohne_medien_und_erhaelt_den_entwurf() {
        let m = stand();
        let mut blatt = Blatt::default();
        blatt.wahl(Some(0), Some(0));
        let bezug = bedienung::Bezug::neu(&m, &blatt, false, None);
        assert!(bezug.frage.contains("Brüstung"));
        assert_eq!(bezug.bilder, vec![1]);
        let mut v = m.clone();
        v.waende[0].oeffnungen[0].hoehe = Some(1.3);
        let mut a = Agent {
            text: "Mein noch offener Auftrag".into(),
            quellen: vec![PathBuf::from("Rundgang.mp4")],
            video: Videoweg::Original,
            vorschlag: Some(Vorschlag::neu(&m, v.clone(), "Erste Frage")),
            ..Default::default()
        };
        let ki = Verbindung::chatgpt();
        a.nachpruefen("F-9".into(), bezug.frage);
        assert!(a.job.is_none());
        assert!(a.uebernehmen(&m).is_err());
        let (auftrag, basis) = a.vorbereiten(&m, "Alles".into(), &ki).unwrap();
        assert!(auftrag.frage.contains("Höhe offen → 1.3 m"));
        assert_eq!(basis, &v);
        assert_eq!(auftrag.nachpruefung.as_deref(), Some("F-9"));
        assert!(auftrag.dateien.is_empty() && !auftrag.internet && !auftrag.ton);
        a.folge.as_mut().unwrap().mit_quellen = true;
        a.belegnummern = "#1".into();
        let (auftrag, _) = a.vorbereiten(&m, "Alles".into(), &ki).unwrap();
        assert_eq!(auftrag.belegnummern, vec![1]);
        assert_eq!(auftrag.video, Videoweg::Bildfolge);
        assert!(!auftrag.ton);
        a.belegnummern = "#2".into();
        assert!(a.vorbereiten(&m, "Alles".into(), &ki).is_err());
        a.folge_beenden();
        assert_eq!(a.text, "Mein noch offener Auftrag");
        assert_eq!(a.vorschau(&m), Some(&v));
    }

    #[test]
    fn zwischenstand_abbrechen_mass_zuruecknehmen_und_revision_pruefen() {
        let m = stand();
        let mut v = m.clone();
        v.waende[0].dicke = Some(0.27);
        let mut a = Agent {
            vorschlag: Some(Vorschlag::neu(&m, v.clone(), "Erster Auftrag")),
            ..Default::default()
        };
        let (tx, rx) = mpsc::channel();
        let (_, fortschritt) = mpsc::channel();
        let mut zwischen = v.clone();
        zwischen.waende[0].dicke = Some(0.39);
        a.job = Some(Job {
            rx,
            fortschritt,
            phase: String::new(),
            frage: "Korrektur".into(),
            basis: m.clone(),
            zwischen: Some(Box::new(zwischen)),
            stop: Arc::new(AtomicBool::new(true)),
            ort: false,
            start: std::time::Instant::now(),
        });
        tx.send(Err("Abgebrochen".into())).unwrap();
        a.pruefen(&Context::default(), &m);
        assert_eq!(a.vorschau(&m), Some(&v));
        a.mass_offen(&m, "West", kontrolle::Mass::Dicke).unwrap();
        assert_eq!(a.vorschau(&m).unwrap().waende[0].dicke, None);
        a.vorige_fassung();
        assert_eq!(a.vorschau(&m), Some(&v));
        let mut bearbeitet = m.clone();
        bearbeitet.name = "Neuere Revision".into();
        assert!(a.uebernehmen(&bearbeitet).is_err());
        assert!(a.vorschlag.is_some());
        assert_eq!(a.uebernehmen(&m).unwrap(), v);
        assert_eq!(m.waende[0].dicke, None);
    }

    #[test]
    fn entfernung_nur_nach_pruefung_und_auswahl_nach_kennung() {
        let m = stand();
        let mut v = m.clone();
        v.waende[0].oeffnungen.clear();
        let mut a = Agent {
            vorschlag: Some(Vorschlag::neu(&m, v.clone(), "Änderung")),
            ..Default::default()
        };
        assert!(a.uebernehmen(&m).is_err());
        assert!(matches!(
            vergleich::sprung(&m, "F-9", false),
            Some(Entscheid::Teil {
                neu: false,
                oeffnung: Some(0),
                ..
            })
        ));
        assert!(vergleich::sprung(&v, "F-9", true).is_none());
        a.vorschlag.as_mut().unwrap().bestaetigt = true;
        assert_eq!(a.uebernehmen(&m).unwrap(), v);
    }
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
        let leiste = frame(&mut app, vec![]);
        click(&mut app, leiste["Agent"]);
        frame(&mut app, vec![]);
        for stufe in [
            agentenlauf::Denkstufe::Max,
            agentenlauf::Denkstufe::High,
            agentenlauf::Denkstufe::SehrHoch,
        ] {
            let labels = frame(&mut app, vec![]);
            let pos = *labels
                .get("ChatGPT")
                .unwrap_or_else(|| panic!("Modellmenü fehlt in {:?}", labels.keys()));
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
