//! Lokaler Exportnachweis für den persönlichen PLAN-Auftrag. Ein Eintrag
//! belegt nur das Wiederlesen einer Datei. Er verleiht keinerlei Rechte.
use super::*;
use crate::plan::Bezug;
use rueckgabe::Achse;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

pub(super) const DATEI: &str = "survey.candidates.json";
const BERICHT: &str = "Messbericht.txt";
const MAX: usize = 32 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Ausschnitt {
    pub id: String,
    #[serde(default)]
    pub target: String,
    pub kind: String,
    pub host: String,
    pub rect: [f64; 4],
    pub confirmed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Wand {
    pub id: String,
    pub level: String,
    pub target: String,
    pub geom: [f64; 7],
    pub run: String,
    pub holes: Vec<Ausschnitt>,
    #[serde(default)]
    pub storey: Option<String>,
    #[serde(default)]
    pub reversed: bool,
    #[serde(default)]
    pub belege: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Ausgabe {
    pub auftrag: Value,
    pub bezug: Bezug,
    pub waende: Vec<Wand>,
    pub inhalt: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Eintrag {
    pub ausgabe: Ausgabe,
    pub zeit: u64,
    pub bericht: String,
    pub grund: String,
    pub vorgaenger: Vec<String>,
}

impl Eintrag {
    pub fn zeitpunkt(&self) -> String {
        let minuten = self.zeit / 60_000;
        let mut tage = minuten / 1440;
        let mut jahr = 1970;
        let schaltjahr = |j| j % 4 == 0 && (j % 100 != 0 || j % 400 == 0);
        while jahr <= 9999 {
            let dauer = 365 + u64::from(schaltjahr(jahr));
            if tage < dauer {
                break;
            }
            tage -= dauer;
            jahr += 1;
        }
        let mut monat = 1;
        for zahl in [
            31,
            28 + u64::from(schaltjahr(jahr)),
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ] {
            if tage < zahl {
                break;
            }
            tage -= zahl;
            monat += 1;
        }
        if jahr > 9999 {
            return "Zeitpunkt ungültig".into();
        }
        format!(
            "{:02}.{monat:02}.{jahr} · {:02}:{:02} UTC",
            tage + 1,
            minuten / 60 % 24,
            minuten % 60
        )
    }
}
fn text<'a>(v: &'a Value, k: &str) -> Resultat<&'a str> {
    v[k].as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("PLAN-Rückgabe ohne {k}."))
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Ausgabe {
    pub fn op(&self) -> &str {
        self.auftrag["operationId"].as_str().unwrap_or("")
    }
    pub fn modell(&self) -> &str {
        self.auftrag["modelId"].as_str().unwrap_or("")
    }
    fn pruefen(&self, projekt: &str) -> Resultat<()> {
        let q = &self.auftrag;
        let b = &self.bezug;
        let hash_ok = |s: &str| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit());
        if b.beispiel
            || b.projekt_id != projekt
            || projekt.trim().is_empty()
            || !hash_ok(&b.digest)
            || !hash_ok(&self.inhalt)
            || q["schemaVersion"] != "kionov.plan-handoff/1"
            || q["source"] != "KIONOV.plan"
            || q["appId"] != "survey"
            || q["scope"] != "surveyArea"
            || q["tool"] != "proposeElements"
            || text(q, "projectId")? != projekt
            || text(q, "revisionId")? != b.revision
            || self.op().trim().is_empty()
            || q["snapshotHash"]
                != planauftrag::snapshot(projekt, text(q, "modelId")?, &b.revision, &b.digest)
            || !(1..=10_000).contains(&self.waende.len())
        {
            return Err("Projekt, Modul, Revision oder Prüfwert der Rückgabe passen nicht.".into());
        }
        let mut focus = BTreeSet::new();
        for token in q["focus"].as_array().ok_or("Auftragsbereich fehlt.")? {
            let k = token.as_str().ok_or("Ungültige Fokuskennung.")?;
            if k.trim().is_empty() || !focus.insert(k) {
                return Err("Fokuskennung leer oder doppelt.".into());
            }
        }
        let mut ids = BTreeSet::new();
        let mut ziele = BTreeSet::new();
        for w in &self.waende {
            if w.id.trim().is_empty()
                || !ids.insert(&w.id)
                || w.level.trim().is_empty()
                || !hash_ok(&w.run)
                || !hash_ok(&w.belege)
                || (!w.target.is_empty() && !ziele.insert(&w.target))
                || !w.geom.iter().all(|n| n.is_finite())
                || w.geom[4..].iter().any(|n| *n <= 0.)
            {
                return Err("Wandkennung, Maße oder Messbezug der Rückgabe ungültig.".into());
            }
            for o in &w.holes {
                let [x, z, b, h] = o.rect;
                if o.host != w.id
                    || o.id.trim().is_empty()
                    || !ids.insert(&o.id)
                    || (!o.target.is_empty() && (w.target.is_empty() || !ziele.insert(&o.target)))
                    || !o.confirmed
                    || !(o.kind == "Fenster" || o.kind == "Tür" && z == 0.)
                    || !o.rect.iter().all(|n| n.is_finite())
                    || x < 0.
                    || z < 0.
                    || b <= 0.
                    || h <= 0.
                    || x + b > w.geom[4] + 1e-8
                    || z + h > w.geom[5] + 1e-8
                {
                    return Err(format!("Öffnungsbezug oder Maße von {} ungültig.", o.id));
                }
            }
        }
        Ok(())
    }

    pub fn aus_paket(v: &Value, projekt: &str) -> Resultat<Self> {
        let q = &v["request"];
        let r = &v["result"];
        let p = &r["payload"];
        if r["type"] != "survey.candidates"
            || r["baseRevision"] != q["revisionId"]
            || r["undoRef"] != q["operationId"]
            || r["automaticApproval"] != false
            || r["automaticPublication"] != false
            || p["fixtureOnly"] != false
            || p["frame"] != "PLAN XYZ Z-up"
            || p["unit"] != "m"
            || p["project"] != projekt
        {
            return Err("Keine passende SURVEY-Rückgabe mit Entwurfsrechten.".into());
        }
        let bezug = serde_json::from_value(p["base"].clone()).map_err(|_| "Quellstand fehlt.")?;
        let mut waende = Vec::new();
        for item in p["items"].as_array().ok_or("Objektliste fehlt.")? {
            let run = text(item, "run")?;
            text(item, "witness")?;
            if item["kind"] != "Wand"
                || item["checked"] != true
                || item["accepted"] != true
                || p["runs"][run]["consent"] != true
            {
                return Err("Messlauf, Einwilligung oder Bestätigung fehlen.".into());
            }
            let mut w: Wand =
                serde_json::from_value(item.clone()).map_err(|_| "Wanddaten unvollständig.")?;
            w.storey = item["levelReference"]["storey"].as_str().map(str::to_owned);
            w.reversed = item["proof"]["reversed"] == true;
            w.belege = sha(&(run, &item["source"], &item["supplements"]));
            waende.push(w);
        }
        let out = Self {
            auftrag: q.clone(),
            bezug,
            waende,
            inhalt: sha(v),
        };
        out.pruefen(projekt)?;
        Ok(out)
    }

    /// Die Vorgangskennung bleibt global gesperrt. Ein neuer Auftrag darf
    /// frühere Entwürfe nur nach bewusster Abgrenzung ersetzen.
    pub fn konflikte(&self, alt: &[Eintrag]) -> Resultat<Vec<String>> {
        if let Some(e) = alt.iter().find(|e| e.ausgabe.op() == self.op()) {
            if e.ausgabe != *self {
                return Err("Vorgang bereits anders belegt. Für Korrekturen in PLAN einen neuen Auftrag erteilen und verknüpfen.".into());
            }
            return Ok(vec![]);
        }
        let mut treffer = BTreeSet::new();
        for vor in alt
            .iter()
            .map(|e| &e.ausgabe)
            .filter(|a| a.bezug.projekt_id == self.bezug.projekt_id && a.modell() == self.modell())
        {
            let gleicher_stand = self.bezug == vor.bezug;
            for neu in &self.waende {
                for w in &vor.waende {
                    let ebene = match (&w.storey, &neu.storey) {
                        (Some(a), Some(b)) => a == b,
                        _ => w.level == neu.level,
                    };
                    let achse = ebene && Achse::aufmass(w.geom).gleich(Achse::aufmass(neu.geom));
                    let ziel = !w.target.is_empty() && w.target == neu.target;
                    let gleich = w.id == neu.id;
                    if (gleich || ziel || achse)
                        && (gleicher_stand
                            || neu.target.is_empty()
                            || !w.target.is_empty() && !ziel)
                    {
                        treffer.insert(format!("{} · Wand {} → {}", vor.op(), w.id, neu.id));
                    }
                    if !gleich && !ziel && !achse {
                        continue;
                    }
                    for o in &neu.holes {
                        if w.holes.iter().any(|a| {
                            (a.id == o.id || a.rect == o.rect)
                                && (gleicher_stand
                                    || o.target.is_empty()
                                    || !a.target.is_empty() && a.target != o.target)
                        }) {
                            treffer.insert(format!("{} · {} {}", vor.op(), o.kind, o.id));
                        }
                    }
                }
            }
        }
        Ok(treffer.into_iter().collect())
    }
}

pub(super) fn lesen(path: &Path) -> Resultat<Vec<u8>> {
    let m = fs::symlink_metadata(path).map_err(|e| format!("{} · {e}", path.display()))?;
    if !m.is_file() || m.len() > MAX as u64 {
        return Err("Eine reguläre lokale Datei bis 32 MiB wählen.".into());
    }
    let mut b = Vec::new();
    File::open(path)
        .and_then(|f| f.take(MAX as u64 + 1).read_to_end(&mut b))
        .map_err(|e| e.to_string())?;
    if b.len() > MAX {
        return Err("Datei zu groß.".into());
    }
    Ok(b)
}

pub(super) fn neu(path: &Path, b: &[u8]) -> Resultat<()> {
    if b.len() > MAX {
        return Err("Datei größer als 32 MiB. Kleinere Teilmenge wählen.".into());
    }
    let mut f = File::create_new(path).map_err(|e| format!("{} · {e}", path.display()))?;
    f.write_all(b)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    drop(f);
    if lesen(path)? != b {
        return Err(format!("{} · Abweichung beim Wiederlesen.", path.display()));
    }
    Ok(())
}

pub(super) fn ort() -> Resultat<PathBuf> {
    Ok(planauftrag::register()?
        .parent()
        .ok_or("Registerpfad fehlt.")?
        .join("survey"))
}

fn ordner(root: &Path, projekt: &str) -> PathBuf {
    root.join("verlauf").join(sha(&projekt))
}

fn marke(root: &Path, a: &Ausgabe) -> PathBuf {
    // Kompatibel zu den bisher gespeicherten einfachen Fingerabdrücken.
    root.join(sha(&a.auftrag["operationId"]))
}

// Eine abgebrochene Schreiboperation darf keine leere Vorgangsmarke
// hinterlassen. Die vollständige Marke wird exklusiv verknüpft.
fn reservieren(root: &Path, a: &Ausgabe) -> Resultat<()> {
    let zeit = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let temp = root.join(format!("{}-{}-{zeit}.neu", a.inhalt, std::process::id()));
    neu(&temp, a.inhalt.as_bytes())?;
    let gespeichert = fs::hard_link(&temp, marke(root, a));
    let _ = fs::remove_file(&temp);
    if gespeichert.is_err() && !abgelegt(root, a)? {
        // Auch auf Dateisystemen ohne Hardlinks gilt create_new. Eine
        // bereits vorhandene Marke wird unter keinen Umständen ersetzt.
        let pfad = marke(root, a);
        let mut f = File::create_new(&pfad)
            .map_err(|e| format!("Der lokale Vorgang konnte nicht reserviert werden. {e}"))?;
        if let Err(e) = f.write_all(a.inhalt.as_bytes()).and_then(|_| f.sync_all()) {
            drop(f);
            let _ = fs::remove_file(pfad);
            return Err(e.to_string());
        }
    }
    if !abgelegt(root, a)? {
        return Err("Vorgangsprüfwert fehlt nach dem Schreiben.".into());
    }
    Ok(())
}

fn abgelegt(root: &Path, a: &Ausgabe) -> Resultat<bool> {
    let pfad = marke(root, a);
    if !pfad.try_exists().map_err(|e| e.to_string())? {
        return Ok(false);
    }
    if lesen(&pfad)? != a.inhalt.as_bytes() {
        return Err("Vorgang bereits anders belegt. Neuen Auftrag in PLAN verknüpfen.".into());
    }
    Ok(true)
}

fn dateiname(a: &Ausgabe) -> String {
    format!("{}.json", sha(&a.auftrag["operationId"]))
}

fn eintrag(root: &Path, projekt: &str, path: &Path) -> Resultat<Eintrag> {
    let datei: Value =
        serde_json::from_slice(&lesen(path)?).map_err(|_| "Verlaufseintrag unlesbar.")?;
    let e: Eintrag = serde_json::from_value(datei["eintrag"].clone())
        .map_err(|_| "Verlaufseintrag unvollständig.")?;
    e.ausgabe.pruefen(projekt)?;
    if datei["pruefwert"] != sha(&e)
        || path.file_name() != Some(std::ffi::OsStr::new(&dateiname(&e.ausgabe)))
        || !abgelegt(root, &e.ausgabe)?
    {
        return Err("Verlauf und lokaler Vorgangsprüfwert widersprechen sich.".into());
    }
    Ok(e)
}

pub(super) fn laden(root: &Path, projekt: &str) -> Resultat<Vec<Eintrag>> {
    let dir = ordner(root, projekt);
    if !dir.try_exists().map_err(|e| e.to_string())? {
        return Ok(vec![]);
    }
    let mut liste = Vec::new();
    for file in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = file.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|s| s == "json") {
            liste.push(eintrag(root, projekt, &path)?);
        }
    }
    liste.sort_by(|a, b| b.zeit.cmp(&a.zeit).then(a.ausgabe.op().cmp(b.ausgabe.op())));
    Ok(liste)
}

/// Auch bei erloschenem Auftrag lesbar. Keine automatische Übernahme von
/// Dateipfaden, Messdaten, Zieltoken oder Rechten aus einer Rückgabe.
pub(super) fn erneut_lesen(root: &Path, projekt: &str, path: &Path) -> Resultat<(Ausgabe, bool)> {
    let data: Value =
        serde_json::from_slice(&lesen(path)?).map_err(|_| "PLAN-Entwurf unlesbar.")?;
    let a = Ausgabe::aus_paket(&data, projekt)?;
    if !abgelegt(root, &a)? {
        return Err("Kein passender lokaler Vorgangsprüfwert. Keine Zuordnung.".into());
    }
    let pfad = ordner(root, projekt).join(dateiname(&a));
    let vorhanden = pfad.try_exists().map_err(|e| e.to_string())?;
    if vorhanden {
        let alt = eintrag(root, projekt, &pfad)?;
        if alt.ausgabe != a {
            return Err("Abweichende Objektzuordnung im Verlauf.".into());
        }
        let report = path.with_file_name(BERICHT);
        if hash(&lesen(&report)?) != alt.bericht {
            return Err("Messbericht stimmt nicht mit dem lokalen Export überein.".into());
        }
    }
    Ok((a, vorhanden))
}

#[derive(Clone, Debug)]
pub(super) struct Pruefung {
    pub inhalt: String,
    pub vorgaenger: Vec<String>,
    pub grund: String,
    pub bekannt: bool,
}

impl Pruefung {
    pub fn bereit(&self) -> bool {
        self.vorgaenger.is_empty() || !self.grund.trim().is_empty()
    }
}

pub(super) fn vorbereiten(root: &Path, a: &Ausgabe, historie: &[Eintrag]) -> Resultat<Pruefung> {
    let bekannt = abgelegt(root, a)?;
    let vorgaenger = a.konflikte(historie)?;
    Ok(Pruefung {
        inhalt: a.inhalt.clone(),
        vorgaenger,
        grund: String::new(),
        bekannt,
    })
}

fn eintragen(root: &Path, e: &Eintrag) -> Resultat<()> {
    let projekt = &e.ausgabe.bezug.projekt_id;
    let dir = ordner(root, projekt);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ziel = dir.join(dateiname(&e.ausgabe));
    if ziel.try_exists().map_err(|e| e.to_string())? {
        return Err("Es gibt bereits einen Eintrag für diesen Vorgang.".into());
    }
    // Erst vollständig geschriebene Einträge sind für andere Fenster sichtbar.
    let bytes =
        serde_json::to_vec(&json!({"eintrag":e,"pruefwert":sha(e)})).map_err(|e| e.to_string())?;
    let temp = dir.join(format!(
        "{}-{}-{}.neu",
        dateiname(&e.ausgabe),
        std::process::id(),
        e.zeit
    ));
    neu(&temp, &bytes)?;
    fs::rename(&temp, &ziel).map_err(|e| e.to_string())?;
    if eintrag(root, projekt, &ziel)? != *e {
        return Err("Fehler beim Wiederlesen des Verlaufs.".into());
    }
    Ok(())
}

/// Die Sperre gilt nur für die lokale Ausgabedatei und deren Verlauf.
/// PLAN-Auftragsregister und Modell bleiben immer schreibgeschützt.
pub(super) fn schreiben(
    root: &Path,
    dir: &Path,
    projekt: &str,
    data: &Value,
    vorschau: &Pruefung,
    mut bericht: String,
    aktuell: impl Fn() -> Resultat<()>,
) -> Resultat<String> {
    let a = Ausgabe::aus_paket(data, projekt)?;
    if a.inhalt != vorschau.inhalt || !vorschau.bereit() {
        return Err("Auswahl, Prüfwerte oder Begründung geändert. Vorschau erneut prüfen.".into());
    }
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let sperre = File::options()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(root.join("ausgabe.lock"))
        .map_err(|e| e.to_string())?;
    sperre
        .try_lock()
        .map_err(|_| "Eine andere Ausgabe läuft. Bitte erneut prüfen.")?;
    let liste = laden(root, projekt)?;
    let frisch = vorbereiten(root, &a, &liste)?;
    if frisch.vorgaenger != vorschau.vorgaenger || frisch.bekannt != vorschau.bekannt {
        return Err("Der Verlauf hat sich geändert. Auswahl erneut prüfen.".into());
    }
    let vorhanden = liste.iter().find(|e| e.ausgabe.op() == a.op());
    let (grund, vorgaenger) = if let Some(e) = vorhanden {
        (e.grund.clone(), e.vorgaenger.clone())
    } else {
        (
            vorschau.grund.trim().to_owned(),
            vorschau.vorgaenger.clone(),
        )
    };
    bericht.push_str(&format!(
        "\nPLAN-Entwurf · {} · Modell {}\nPrüfwert {}\n",
        a.op(),
        a.modell(),
        a.inhalt
    ));
    if !vorgaenger.is_empty() {
        bericht.push_str(&format!(
            "Abgleich mit früheren Entwürfen\n{}\nBegründung · {grund}\n",
            vorgaenger.join("\n")
        ));
    }
    bericht.push_str("Nur lokaler Entwurf. Empfang und Übernahme in PLAN sind offen.\n");
    let bytes = serde_json::to_vec_pretty(data).map_err(|e| e.to_string())?;
    if bytes.len() > MAX || bericht.len() > MAX {
        return Err("Ausgabe größer als 32 MiB. Kleinere Teilmenge wählen.".into());
    }
    let bericht_hash = hash(bericht.as_bytes());
    if vorhanden.is_some_and(|e| e.bericht != bericht_hash) {
        return Err(
            "Messbericht abweichend. Frühere Ausgabe erneut lesen oder neuen Auftrag verwenden."
                .into(),
        );
    }
    let pfad = dir.join(DATEI);
    let protokoll = dir.join(BERICHT);
    let da = pfad.try_exists().map_err(|e| e.to_string())?;
    if da || protokoll.try_exists().map_err(|e| e.to_string())? {
        if !da
            || !frisch.bekannt
            || lesen(&pfad)? != bytes
            || lesen(&protokoll)? != bericht.as_bytes()
        {
            return Err("Im Ordner liegt bereits eine andere oder unvollständige Ausgabe. Einen freien Ordner wählen.".into());
        }
        aktuell()?;
    } else {
        aktuell()?;
        neu(&protokoll, bericht.as_bytes())?;
        aktuell()?;
        if !frisch.bekannt {
            reservieren(root, &a)?;
        }
        neu(&pfad,&bytes).map_err(|e| format!("Datei unvollständig. Vorgang nur mit identischem Inhalt in einem freien Ordner wiederholen. {e}"))?;
    }
    let (kontrolle, protokolliert) = erneut_lesen(root, projekt, &pfad)?;
    if kontrolle != a || hash(&lesen(&protokoll)?) != bericht_hash {
        return Err("Ausgabe beim Wiederlesen verändert.".into());
    }
    if !protokolliert {
        let zeit = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_millis() as u64;
        let e = Eintrag {
            ausgabe: a,
            zeit,
            bericht: bericht_hash,
            grund,
            vorgaenger,
        };
        eintragen(root, &e).map_err(|e| {
            format!("Datei geschrieben, Verlauf noch offen. Identische Ausgabe erneut prüfen. {e}")
        })?;
    }
    let status = if da {
        "Identische Ausgabe erneut gelesen"
    } else if frisch.bekannt {
        "Identische Kopie gespeichert"
    } else {
        "PLAN-Entwurf gespeichert und wieder gelesen"
    };
    Ok(format!(
        "{status} · {} · Übernahme in PLAN offen.",
        pfad.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paket(op: &str) -> Value {
        let digest = "a".repeat(64);
        let run = "b".repeat(64);
        let snapshot = planauftrag::snapshot("Test", "Modell", "R", &digest);
        json!({"request":{"schemaVersion":"kionov.plan-handoff/1","source":"KIONOV.plan",
            "appId":"survey","scope":"surveyArea","tool":"proposeElements","projectId":"Test","modelId":"Modell",
            "operationId":op,"snapshotHash":snapshot,"revisionId":"R","focus":[]},
            "result":{"type":"survey.candidates","baseRevision":"R","undoRef":op,
            "automaticApproval":false,"automaticPublication":false,
            "payload":{"base":{"projekt_id":"Test","revision":"R","beispiel":false,"digest":digest},
                "fixtureOnly":false,"unit":"m","frame":"PLAN XYZ Z-up","project":"Test",
                "runs":{(run.clone()):{"consent":true}},
                "items":[{"kind":"Wand","id":"W","target":"","level":"EG","run":run,
                    "source":{"geom":[0.,0.,0.,0.,6.,3.,null]},"supplements":{},
                    "accepted":true,"checked":true,"witness":"synthetisch","geom":[0.,0.,0.,0.,6.,3.,0.2],
                    "holes":[{"id":"F","host":"W","kind":"Fenster","confirmed":true,"rect":[1.,1.,1.,1.]}]}]}}})
    }

    #[test]
    fn lokales_protokoll_wiederholen_aendern_und_erneut_lesen() {
        let basis = std::env::temp_dir().join(format!(
            "survey-protokoll-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&basis).unwrap();
        let root = basis.join("persoenlich");
        let dir = basis.join("ausgabe");
        fs::create_dir(&dir).unwrap();
        let data = paket("1");
        let a = Ausgabe::aus_paket(&data, "Test").unwrap();
        let v = vorbereiten(&root, &a, &[]).unwrap();
        let schreibe =
            |v: &Pruefung| schreiben(&root, &dir, "Test", &data, v, "Test".into(), || Ok(()));
        assert!(
            schreiben(&root, &dir, "Test", &data, &v, "Test".into(), || Err(
                "Widerrufen".into()
            ))
            .is_err()
        );
        assert!(!dir.join(DATEI).exists() && !marke(&root, &a).exists());
        schreibe(&v).unwrap();
        let liste = laden(&root, "Test").unwrap();
        assert_eq!(liste.len(), 1);
        assert!(laden(&root, "Anderes Projekt").unwrap().is_empty());
        let erneut = vorbereiten(&root, &a, &liste).unwrap();
        assert!(erneut.bekannt);
        schreibe(&erneut).unwrap();
        assert_eq!(liste, laden(&root, "Test").unwrap());
        let pfad = dir.join(DATEI);
        assert_eq!(
            erneut_lesen(&root, "Test", &pfad).unwrap(),
            (a.clone(), true)
        );
        let mut s = Survey::default();
        let mut model = Plan::beispiel();
        model.raumkennung = "Modell".into();
        model.bezug.projekt_id = "Test".into();
        let blob = include_bytes!("../../beispiele/Synthetisch/survey.receipt.json");
        let fixture: Value = serde_json::from_slice(include_bytes!(
            "../../beispiele/Synthetisch/survey.candidates.json"
        ))
        .unwrap();
        assert_eq!(fixture, data);
        s.zuordnen(&a, blob, &model).unwrap();
        s.zuordnen(&a, blob, &model).unwrap();
        assert_eq!(s.empfang.len(), 1);
        let mut b: Value = serde_json::from_slice(blob).unwrap();
        b["objects"][1]["state"] = json!("changed");
        assert!(s
            .zuordnen(&a, &serde_json::to_vec(&b).unwrap(), &model)
            .is_err());
        for (rev, state) in [("R3", "changed"), ("R4", "missing"), ("R5", "undone")] {
            b["currentRevisionId"] = json!(rev);
            b["currentSnapshotHash"] = json!(planauftrag::snapshot(
                "Test",
                "Modell",
                rev,
                &"e".repeat(64)
            ));
            b["objects"][1]["state"] = json!(state);
            s.zuordnen(&a, &serde_json::to_vec(&b).unwrap(), &model)
                .unwrap();
        }
        let s2: Survey = serde_json::from_value(json!(s)).unwrap();
        assert_eq!(s2.empfang.len(), 4);
        for (k, v) in [
            ("operationId", "2"),
            ("candidateHash", "falsch"),
            ("projectId", "Test-B"),
        ] {
            let mut bad = b.clone();
            bad[k] = json!(v);
            assert!(s
                .zuordnen(&a, &serde_json::to_vec(&bad).unwrap(), &model)
                .is_err());
        }
        b["objects"][1]["token"] = b["objects"][0]["token"].clone();
        assert!(s
            .zuordnen(&a, &serde_json::to_vec(&b).unwrap(), &model)
            .is_err());
        let mut neu = data.clone();
        neu["result"]["payload"]["items"][0]["holes"][0]["rect"][0] = json!(1.1);
        assert!(vorbereiten(&root, &Ausgabe::aus_paket(&neu, "Test").unwrap(), &liste).is_err());
        let korr = Ausgabe::aus_paket(&paket("2"), "Test").unwrap();
        let mut neue_pruefung = vorbereiten(&root, &korr, &liste).unwrap();
        assert!(!neue_pruefung.bereit());
        neue_pruefung.grund = "Erster Entwurf verworfen".into();
        assert!(neue_pruefung.bereit());
        let mut falsch = data.clone();
        falsch["result"]["automaticApproval"] = json!(true);
        assert!(Ausgabe::aus_paket(&falsch, "Test").is_err());
        falsch = data.clone();
        falsch["result"]["payload"]["base"]["digest"] = json!("c".repeat(64));
        assert!(Ausgabe::aus_paket(&falsch, "Test").is_err());
        falsch = data.clone();
        falsch["result"]["payload"]["items"][0]["holes"][0]["host"] = json!("andere Wand");
        assert!(Ausgabe::aus_paket(&falsch, "Test").is_err());
        fs::write(&pfad, serde_json::to_vec(&neu).unwrap()).unwrap();
        assert!(erneut_lesen(&root, "Test", &pfad).is_err());
        assert!(schreibe(&erneut).is_err());
        fs::write(&pfad, serde_json::to_vec(&data).unwrap()).unwrap();
        fs::write(dir.join(BERICHT), "verändert").unwrap();
        assert!(erneut_lesen(&root, "Test", &pfad).is_err());
        fs::remove_dir_all(&basis).unwrap();
    }
}
