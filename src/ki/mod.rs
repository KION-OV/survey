//! KI-Verbindung des Benutzers. Ein Projekt oder ein Modellvorschlag darf den Empfänger
//! eines Auftrags weder wählen noch ändern.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use url::{Host, Url};

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anbieter {
    ChatGpt,
    Lokal,
    Server,
    #[default]
    Aus,
}

impl Anbieter {
    pub fn titel(self) -> &'static str {
        match self {
            Self::ChatGpt => "ChatGPT",
            Self::Lokal => "Lokal",
            Self::Server => "Server",
            Self::Aus => "Ohne KI",
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Zugang {
    #[default]
    Frei,
    Sitzung,
    Umgebung,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verbindung {
    pub anbieter: Anbieter,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ziel: Option<Ziel>,
}

#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ziel {
    pub adresse: String,
    pub modell: String,
    pub zugang: Zugang,
    #[serde(skip)]
    pub schluessel: String,
    pub bilder: bool,
    pub ton: bool,
    pub werkzeuge: bool,
    pub http_erlaubt: bool,
    #[serde(default)]
    pub schema: bool,
    #[serde(default)]
    pub limit: u32,
}

impl Ziel {
    pub fn lokal() -> Self {
        let port = std::env::var("SURVEY_AI_PORT")
            .ok()
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|p| *p > 0)
            .unwrap_or(11434);
        let modell = std::env::var("SURVEY_AI_MODEL").unwrap_or_default();
        let grat = modell.eq_ignore_ascii_case("grat");
        Self {
            adresse: format!("http://127.0.0.1:{port}/v1"),
            modell,
            bilder: !grat,
            schema: grat,
            ..Default::default()
        }
    }
    pub fn adresswechsel(&mut self) {
        self.zugang = Zugang::Frei;
        self.schluessel.clear();
        self.http_erlaubt = false;
    }

    fn schluessel(&self) -> Result<Option<String>, String> {
        let s = match self.zugang {
            Zugang::Frei => return Ok(None),
            Zugang::Umgebung => std::env::var("SURVEY_AI_API_KEY")
                .map_err(|_| "SURVEY_AI_API_KEY fehlt. Variable setzen und SURVEY neu starten.")?,
            Zugang::Sitzung => self.schluessel.clone(),
        };
        let s = s.trim();
        if s.is_empty() || s.len() > 8192 || !s.bytes().all(|c| c.is_ascii_graphic()) {
            return Err("API-Schlüssel für diese Verbindung unter „KI einrichten“ eingeben oder den Zugang ändern.".into());
        }
        Ok(Some(s.to_owned()))
    }
}

impl Verbindung {
    pub fn chatgpt() -> Self {
        Self {
            anbieter: Anbieter::ChatGpt,
            ziel: None,
        }
    }
    pub fn ist_chatgpt(&self) -> bool {
        self.anbieter == Anbieter::ChatGpt
    }
    pub fn aktiv(&self) -> bool {
        self.anbieter != Anbieter::Aus
    }
    pub fn bilder(&self) -> bool {
        self.ist_chatgpt() || self.ziel.as_ref().is_some_and(|z| z.bilder)
    }
    pub fn ton(&self) -> bool {
        self.ist_chatgpt() || self.ziel.as_ref().is_some_and(|z| z.ton && z.bilder)
    }
    pub fn leser(&self) -> bool {
        self.ist_chatgpt() || self.ziel.as_ref().is_some_and(|z| z.werkzeuge && z.bilder)
    }
    pub fn modell(&self) -> &str {
        self.ziel
            .as_ref()
            .map_or(if self.ist_chatgpt() { "GPT-6.3" } else { "" }, |z| {
                z.modell.trim()
            })
    }
    pub fn name(&self) -> String {
        if self.aktiv() {
            format!("{} · {}", self.anbieter.titel(), anzeigen(self.modell()))
        } else {
            "Ohne KI".into()
        }
    }
    pub fn empfaenger(&self) -> String {
        self.ziel
            .as_ref()
            .map(|z| format!("{} · {}", self.name(), z.adresse))
            .unwrap_or_else(|| self.name())
    }
    pub fn nachweis(&self, id: &str) -> String {
        if self.ist_chatgpt() {
            format!("{} · {id}", crate::atelier::agentenlauf::MODEL)
        } else {
            format!("{} · {} · {id}", self.anbieter.titel(), self.modell())
        }
    }
    /// normalisiert nur den vom Benutzer bestätigten Endpunkt, nie die Projektdaten.
    pub fn normalisiert(&self, modell_noetig: bool) -> Result<Self, String> {
        let mut neu = self.clone();
        let lokal = self.anbieter == Anbieter::Lokal;
        if !matches!(self.anbieter, Anbieter::Lokal | Anbieter::Server) {
            if self.ziel.is_some() {
                return Err("Unerwartete Serverangaben in der KI-Einstellung.".into());
            }
            return Ok(neu);
        }
        let z = neu
            .ziel
            .as_mut()
            .ok_or("Bitte eine Modelladresse eingeben.")?;
        let (adresse, klar) = basis(&z.adresse, lokal)?;
        if klar && (!z.http_erlaubt || z.zugang != Zugang::Frei) {
            return Err("HTTP im eigenen Netz ausdrücklich bestätigen. API-Schlüssel außerhalb dieses Computers benötigen HTTPS.".into());
        }
        z.adresse = adresse;
        z.modell = z.modell.trim().to_owned();
        if modell_noetig && !modellname(&z.modell) {
            return Err("Modellkennung eingeben oder ein Modell aus der Liste wählen.".into());
        }
        if z.limit > 131072 {
            return Err("Ausgabelimit muss zwischen 0 und 131072 Token liegen.".into());
        }
        if z.zugang != Zugang::Sitzung {
            z.schluessel.clear();
        }
        if !z.bilder {
            z.ton = false;
            z.werkzeuge = false;
        }
        z.http_erlaubt = klar;
        Ok(neu)
    }
    pub fn bereit(&self) -> Result<(), String> {
        if !self.aktiv() {
            return Err(
                "KI ist ausgeschaltet. Über „KI einrichten“ eine Verbindung wählen.".into(),
            );
        }
        if let Some(z) = self.normalisiert(true)?.ziel {
            z.schluessel()?;
        }
        Ok(())
    }

    // Ausschließlich für stdin des isolierten Modelladapters, niemals Teil eines Auftrags oder Berichts.
    pub fn transport(&self, modell_noetig: bool) -> Result<serde_json::Value, String> {
        let z = self
            .normalisiert(modell_noetig)?
            .ziel
            .ok_or("Kein Modellserver gewählt.")?;
        Ok(
            serde_json::json!({"adresse":z.adresse,"modell":z.modell,"token":z.schluessel()?,
            "bilder":z.bilder,"ton":z.ton,"werkzeuge":z.werkzeuge,"schema":z.schema,"limit":z.limit}),
        )
    }

    pub fn laden() -> Result<Option<Self>, String> {
        Self::lesen(&datei()?)
    }
    pub fn speichern(&self, vergessen: bool) -> Result<(), String> {
        self.schreiben(&datei()?, vergessen)
    }
    fn lesen(p: &Path) -> Result<Option<Self>, String> {
        Profile::lesen(p)?.map(|v| v.auswahl()).transpose()
    }
    fn schreiben(&self, p: &Path, vergessen: bool) -> Result<(), String> {
        use std::{fs, io::Write};
        let v = self.normalisiert(true)?;
        // Nur den bestätigten Reiter aktualisieren, nie ungesicherte Entwürfe der
        // anderen Reiter. Ein ausgeschalteter Agent hat keinen aktiven Empfänger.
        let mut profile = if vergessen && !v.aktiv() {
            Profile::default()
        } else {
            Profile::lesen(p).ok().flatten().unwrap_or_default()
        };
        profile.aktualisieren(v);
        let daten =
            serde_json::to_vec_pretty(&profile).map_err(|_| "KI-Einstellungen ungültig.")?;
        fs::create_dir_all(p.parent().ok_or("Einstellungsordner fehlt.")?)
            .map_err(|e| e.to_string())?;
        let temp = p.with_extension(format!("{}.tmp", std::process::id()));
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        let res = f.write_all(&daten).and_then(|_| f.sync_all());
        drop(f);
        if let Err(e) = res.and_then(|_| fs::rename(&temp, p)) {
            let _ = fs::remove_file(temp);
            return Err(format!("KI-Einstellung nicht gespeichert. {e}"));
        }
        Ok(())
    }
}

/// Eine bestätigte Auswahl pro Betriebsort. Das aktive Ziel wird für einen
/// Auftrag separat erzeugt. Ein Modell sieht keine weiteren Verbindungsdaten.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profile {
    anbieter: Anbieter,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lokal: Option<Ziel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<Ziel>,
}
impl Profile {
    pub fn vormerken() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        datei()
            .ok()
            .and_then(|p| Self::lesen(&p).ok().flatten())
            .unwrap_or_default()
    }
    fn aktualisieren(&mut self, v: Verbindung) {
        self.anbieter = v.anbieter;
        match v.anbieter {
            Anbieter::Lokal => self.lokal = v.ziel,
            Anbieter::Server => self.server = v.ziel,
            _ => {}
        }
    }
    fn auswahl(self) -> Result<Verbindung, String> {
        let ziel = match self.anbieter {
            Anbieter::Lokal => self.lokal,
            Anbieter::Server => self.server,
            _ => None,
        };
        Verbindung {
            anbieter: self.anbieter,
            ziel,
        }
        .normalisiert(true)
    }
    fn lesen(p: &Path) -> Result<Option<Self>, String> {
        let bytes = match std::fs::read(p) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => {
                return Err(
                    "KI-Einstellungen lassen sich nicht lesen. Bitte Zugriff prüfen.".into(),
                )
            }
        };
        if bytes.len() > 16384 {
            return Err("Unerwartete Größe der KI-Einstellungen.".into());
        }
        let mut profile = match serde_json::from_slice::<Self>(&bytes) {
            Ok(v) => v,
            Err(_) => {
                // Auch die frühere Einzelverbindung bleibt lesbar.
                let v: Verbindung = serde_json::from_slice(&bytes)
                    .map_err(|_| "KI-Einstellungen unlesbar. Bitte neu einrichten.")?;
                let mut neu = Self::default();
                neu.aktualisieren(v.normalisiert(true)?);
                neu
            }
        };
        for (anbieter, ziel) in [
            (Anbieter::Lokal, &mut profile.lokal),
            (Anbieter::Server, &mut profile.server),
        ] {
            if ziel.is_some() {
                *ziel = Verbindung {
                    anbieter,
                    ziel: ziel.take(),
                }
                .normalisiert(true)?
                .ziel;
            }
        }
        Ok(Some(profile))
    }
}

fn datei() -> Result<PathBuf, String> {
    crate::app::einstellung()
        .map(|p| p.with_file_name("ki.json"))
        .ok_or_else(|| "Kein Benutzerordner für die KI-Einstellungen verfügbar.".into())
}

pub fn modellname(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.trim() == s
        && !s.contains("://")
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c, '?' | '#' | '@' | '\\'))
}

pub(crate) const ALTE_MARKE: &str = "Astra";
// Vergangene Aufrufkennungen und Belege bleiben für Vergleiche bytegleich gespeichert.
pub fn anzeigen(text: &str) -> String {
    let text = text
        .replace(crate::atelier::agentenlauf::MODEL, "GPT-6.3")
        .replace("GPT-6.3 Astra", "GPT-6.3")
        .replace("Video direkt an Astra", "Originalvideo an ChatGPT");
    let mut neu = String::with_capacity(text.len());
    for teil in text.split_inclusive(|c: char| !c.is_alphanumeric()) {
        let wort = teil.trim_end_matches(|c: char| !c.is_alphanumeric());
        neu.push_str(match wort {
            ALTE_MARKE => "KI-Agent",
            "Astras" => "des Agenten",
            _ => wort,
        });
        neu.push_str(&teil[wort.len()..]);
    }
    neu
}

/// OpenAI-kompatible Basis oder kompletter Chat-Endpunkt. Ein Präfix eines
/// eigenen Gateways bleibt erhalten. Der Transport folgt keinen Umleitungen.
pub fn basis(eingabe: &str, lokal: bool) -> Result<(String, bool), String> {
    let s = eingabe.trim().trim_end_matches('/');
    let fehler = "HTTP(S)-Adresse ohne Zugangsdaten, Abfrage oder Fragment eingeben.";
    if s.is_empty()
        || s.len() > 1024
        || s.contains(['\\', '@', '#', '?', '%'])
        || s.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(fehler.into());
    }
    let adr = if s.contains("://") {
        s.to_owned()
    } else {
        format!("{}://{s}", if lokal { "http" } else { "https" })
    };
    let (_, rest) = adr.split_once("://").ok_or(fehler)?;
    if rest.starts_with('/') || rest.split('/').any(|p| matches!(p, ".." | ".")) {
        return Err(fehler.into());
    }
    let u = Url::parse(&adr).map_err(|_| fehler)?;
    if !matches!(u.scheme(), "http" | "https")
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
        || u.port() == Some(0)
    {
        return Err(fehler.into());
    }
    let (auf_diesem_pc, privat) = match u.host().ok_or(fehler)? {
        Host::Domain("localhost") => (true, true),
        Host::Domain(d) => (
            false,
            !d.contains('.')
                || d.ends_with(".lan")
                || d.ends_with(".local")
                || d.ends_with(".home.arpa"),
        ),
        Host::Ipv4(ip) => (ip.is_loopback(), ip.is_private()),
        Host::Ipv6(ip) => (ip.is_loopback(), ip.segments()[0] & 0xfe00 == 0xfc00),
    };
    if lokal && !auf_diesem_pc {
        return Err("Lokal gilt für localhost, 127.0.0.1 oder [::1]. Für einen anderen Rechner „Server“ wählen.".into());
    }
    let klar = u.scheme() == "http" && !auf_diesem_pc;
    if klar && !privat {
        return Err("Für öffentliche Server HTTPS verwenden.".into());
    }
    let mut pfad = u.path().trim_end_matches('/');
    if let Some(prefix) = pfad
        .strip_suffix("/chat/completions")
        .or_else(|| pfad.strip_suffix("/models"))
    {
        pfad = prefix.trim_end_matches('/');
    } else if pfad.is_empty() {
        pfad = "/v1";
    }
    if pfad.is_empty()
        || !pfad
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/._~-:".contains(&c))
        || pfad.contains("//")
    {
        return Err("API-Basispfad prüfen, zum Beispiel /v1.".into());
    }
    Ok((format!("{}{pfad}", &u[..url::Position::BeforePath]), klar))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adressen_schluessel_und_benutzereinstellung() {
        assert_eq!(
            basis("127.0.0.1:1234", true).unwrap().0,
            "http://127.0.0.1:1234/v1"
        );
        assert_eq!(
            basis("http://[::1]:8000/v1/", true).unwrap().0,
            "http://[::1]:8000/v1"
        );
        assert_eq!(
            basis("https://server.example/gateway/v1/chat/completions", false)
                .unwrap()
                .0,
            "https://server.example/gateway/v1"
        );
        assert!(basis("https://server.example/v1", true).is_err());
        assert!(basis("http://server.example/v1", false).is_err());
        assert!(basis("https://user:pw@server.example/v1", false).is_err());
        assert!(basis("https://server.example/v1?token=beispiel", false).is_err());
        let mut v = Verbindung {
            anbieter: Anbieter::Server,
            ziel: Some(Ziel {
                adresse: "http://192.168.9.9:8080".into(),
                modell: "Test".into(),
                ..Default::default()
            }),
        };
        assert!(v.bereit().is_err());
        v.ziel.as_mut().unwrap().http_erlaubt = true;
        v.bereit().unwrap();
        v.ziel.as_mut().unwrap().zugang = Zugang::Sitzung;
        v.ziel.as_mut().unwrap().schluessel = "SynthetischeProbe".into();
        assert!(v.bereit().is_err());
        v.ziel.as_mut().unwrap().adresse = "https://server.example/v1".into();
        let p = std::env::temp_dir().join(format!(
            "ki-test-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(Verbindung::lesen(&p).unwrap().is_none());
        v.schreiben(&p, false).unwrap();
        let geladen = Verbindung::lesen(&p).unwrap().unwrap();
        assert_eq!(geladen.modell(), "Test");
        assert!(geladen.bereit().is_err());
        assert!(!std::fs::read_to_string(&p)
            .unwrap()
            .contains("SynthetischeProbe"));
        let a = crate::atelier::agentenlauf::Auftrag {
            ki: v,
            ..Default::default()
        };
        let eingabe = serde_json::to_string(&a).unwrap();
        assert!(!eingabe.contains("server.example") && !eingabe.contains("SynthetischeProbe"));
        assert!(
            serde_json::from_str::<crate::atelier::agentenlauf::Auftrag>(
                r#"{"ki":{"anbieter":"chat_gpt"}}"#
            )
            .is_err()
        );
        let lokal = Verbindung {
            anbieter: Anbieter::Lokal,
            ziel: Some(Ziel {
                adresse: "127.0.0.1:1234".into(),
                modell: "Zweites Modell".into(),
                ..Default::default()
            }),
        };
        lokal.schreiben(&p, false).unwrap();
        assert_eq!(
            Verbindung::lesen(&p).unwrap().unwrap().modell(),
            "Zweites Modell"
        );
        Verbindung::chatgpt().schreiben(&p, false).unwrap();
        let aktuell = Verbindung::lesen(&p).unwrap().unwrap();
        assert!(aktuell.ist_chatgpt() && aktuell.ziel.is_none());
        let erhalten = Profile::lesen(&p).unwrap().unwrap();
        assert_eq!(erhalten.lokal.unwrap().modell, "Zweites Modell");
        let vorher = erhalten.server.unwrap();
        assert_eq!(vorher.modell, "Test");
        assert!(vorher.schluessel.is_empty());
        Verbindung::default().schreiben(&p, true).unwrap();
        assert!(!Verbindung::lesen(&p).unwrap().unwrap().aktiv());
        let leer = Profile::lesen(&p).unwrap().unwrap();
        assert!(leer.lokal.is_none() && leer.server.is_none());
        std::fs::remove_file(p).unwrap();
    }
}
