//! Auf den belegten Ordnern läuft nie ein Paketmanager. Erst nach der
//! Funktionsprobe tauschen wir ganze Verzeichnisse auf demselben Laufwerk.
use super::{
    diagnose::{INTERPRETER, NAMEN},
    prozess::lokal,
};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MARKE: &str = ".survey-stand.json";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Marke {
    // Aus der Marke niemals einen freien Dateipfad übernehmen.
    nummer: u64,
    vorhanden: [bool; 2],
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Bestand {
    konfiguration: Option<SystemTime>,
    python: Option<SystemTime>,
    marke: Option<Marke>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Vorschau {
    pub basis: PathBuf,
    ordner: [Option<Bestand>; 2],
}

fn datei(p: &Path) -> Result<Option<fs::Metadata>, String> {
    let m = match fs::symlink_metadata(p) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{} prüfen. {e}", p.display())),
        Ok(m) => m,
    };
    #[cfg(windows)]
    let umleitung = {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let umleitung = m.is_symlink();
    if umleitung {
        return Err(format!(
            "{} ist eine Umleitung. Der Ordner bleibt geschützt.",
            p.display()
        ));
    }
    Ok(Some(m))
}

fn verzeichnis(p: &Path) -> Result<bool, String> {
    match datei(p)? {
        None => Ok(false),
        Some(m) if m.is_dir() => Ok(true),
        _ => Err(format!("{} ist kein Ordner.", p.display())),
    }
}

fn bestand(p: &Path) -> Result<Option<Bestand>, String> {
    if !verzeichnis(p)? {
        return Ok(None);
    }
    let marker = p.join(MARKE);
    let marke = match datei(&marker)? {
        None => None,
        Some(m) if m.is_file() && m.len() <= 512 => {
            let bytes = fs::read(&marker).map_err(|e| e.to_string())?;
            Some(
                serde_json::from_slice::<Marke>(&bytes)
                    .map_err(|_| "Ungültige Kennung der Rechenwerkzeuge.")?,
            )
        }
        _ => return Err("Die Kennung der Rechenwerkzeuge ist unlesbar.".into()),
    };
    let cfg = p.join("pyvenv.cfg");
    let konfiguration = match datei(&cfg)? {
        Some(m) if m.is_file() && m.len() <= 65536 && fs::read_to_string(&cfg)
            .is_ok_and(|s| s.lines().any(|z| z.split_once('=').is_some_and(|(k, v)| k.trim() == "home" && !v.trim().is_empty()))) => {
                Some(m.modified().map_err(|e| e.to_string())?)
            }
        _ if marke.is_some() => None, // Auch eine beschädigte eigene Umgebung ist reparierbar.
        _ => return Err(format!("{} ist keine erkennbare Python-Umgebung. Den Ordner zuerst unter anderem Namen sichern und erneut prüfen.", p.display())),
    };
    let exe = p.join(INTERPRETER);
    verzeichnis(exe.parent().ok_or("Python-Ordner fehlt.")?)?;
    #[cfg(windows)]
    let meta = datei(&exe)?;
    // uv legt bin/python unter Unix als Link an. Nur dessen Zeit erfassen,
    // ohne dem Link zu folgen. Verzeichnislinks bleiben ausgeschlossen.
    #[cfg(unix)]
    let meta = match fs::symlink_metadata(&exe) {
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{} prüfen. {e}", exe.display())),
        Ok(m) if m.is_symlink() || m.is_file() => Some(m),
        Ok(_) => return Err(format!("Ungültiger Python-Eintrag in {}", p.display())),
    };
    let python = meta
        .map(|m| m.modified())
        .transpose()
        .map_err(|e| e.to_string())?;
    Ok(Some(Bestand {
        konfiguration,
        python,
        marke,
    }))
}

fn pfade(basis: &Path, vorgaben: [Option<PathBuf>; 2]) -> Result<(), String> {
    if !lokal(basis) {
        return Err("Für die Einrichtung ist ein lokaler Benutzerordner erforderlich.".into());
    }
    for (i, pfad) in vorgaben.iter().enumerate() {
        if pfad
            .as_ref()
            .is_some_and(|p| *p != basis.join(NAMEN[i]).join(INTERPRETER))
        {
            let var = ["SURVEY_PYTHON", "SURVEY_SFM_PYTHON"][i];
            return Err(format!("{var} verweist auf eine eigene Umgebung. Sie bleibt unverändert. Für die Standardeinrichtung SURVEY ohne die eigenen Pfadvorgaben neu starten."));
        }
    }
    Ok(())
}

pub(super) fn vorschau() -> Result<Vorschau, String> {
    let root = crate::laufzeit::daten().ok_or("Lokaler Benutzerordner fehlt.")?;
    let basis = root.join("KionovSurvey");
    pfade(
        &basis,
        ["SURVEY_PYTHON", "SURVEY_SFM_PYTHON"].map(|v| env::var_os(v).map(PathBuf::from)),
    )?;
    let vorhanden = verzeichnis(&root)?;
    if !vorhanden && cfg!(windows) {
        return Err("Lokaler Benutzerordner fehlt.".into());
    }
    verzeichnis(&basis)?;
    let ordner = [
        bestand(&basis.join(NAMEN[0]))?,
        bestand(&basis.join(NAMEN[1]))?,
    ];
    Ok(Vorschau { basis, ordner })
}

fn stand(basis: &Path, nummer: u64) -> PathBuf {
    basis.join(format!("Werkzeuge-{nummer}"))
}

impl Vorschau {
    pub fn belegt(&self, i: usize) -> bool {
        self.ordner[i].is_some()
    }
    fn vorher(&self) -> Option<&Marke> {
        let a = self.ordner[0].as_ref()?.marke.as_ref()?;
        let b = self.ordner[1].as_ref()?.marke.as_ref()?;
        (a == b).then_some(a)
    }
    pub fn sicherung(&self) -> Option<PathBuf> {
        self.vorher()
            .map(|m| stand(&self.basis, m.nummer).join("vorher"))
    }
    fn aktuell(&self) -> Result<(), String> {
        if vorschau()? != *self {
            return Err("Die Ordner haben sich seit der Prüfung geändert. Erneut prüfen.".into());
        }
        Ok(())
    }
    fn sperren(&self) -> Result<fs::File, String> {
        self.aktuell()?;
        if !verzeichnis(&self.basis)? {
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                let root = self.basis.parent().ok_or("Lokaler Benutzerordner fehlt.")?;
                fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(root)
                    .map_err(|e| format!("Datenverzeichnis nicht anlegbar. {e}"))?;
                verzeichnis(root)?;
            }
            fs::create_dir(&self.basis)
                .map_err(|e| format!("Benutzerordner nicht anlegbar. {e}"))?;
        }
        let p = self.basis.join(".werkzeuge.lock");
        datei(&p)?;
        let sperre = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&p)
            .map_err(|e| format!("Werkzeugordner nicht zugänglich. {e}"))?;
        sperre
            .try_lock()
            .map_err(|_| "Ein anderer Vorgang benutzt den Werkzeugordner. Später erneut prüfen.")?;
        self.aktuell()?;
        Ok(sperre)
    }

    pub fn einrichten<T>(
        &self,
        vorbereiten: impl FnOnce(&Path) -> Result<(), String>,
        pruefen: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let _sperre = self.sperren()?;
        let nummer = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_micros() as u64;
        let ordner = stand(&self.basis, nummer);
        fs::create_dir(&ordner).map_err(|e| format!("Neuer Arbeitsordner nicht anlegbar. {e}"))?;
        let neu = ordner.join("neu");
        let alt = ordner.join("vorher");
        let marke = Marke {
            nummer,
            vorhanden: [self.belegt(0), self.belegt(1)],
        };
        let aufbau = || -> Result<(), String> {
            fs::create_dir(&neu).map_err(|e| e.to_string())?;
            fs::create_dir(&alt).map_err(|e| e.to_string())?;
            vorbereiten(&neu)?;
            let bytes = serde_json::to_vec(&marke).map_err(|e| e.to_string())?;
            for name in NAMEN {
                let p = neu.join(name);
                bestand(&p)?.ok_or("Die neue Umgebung fehlt.")?;
                let mut datei = fs::File::create_new(p.join(MARKE)).map_err(|e| e.to_string())?;
                datei
                    .write_all(&bytes)
                    .and_then(|_| datei.sync_all())
                    .map_err(|e| e.to_string())?;
            }
            self.aktuell()
        };
        // Nur den eigenen Arbeitsordner aufräumen. Bei einer fehlgeschlagenen
        // Rücknahme insbesondere die Sicherung und alle Teilstände erhalten.
        let aufraeumen = |fehler: String| {
            let leer = fs::read_dir(&alt).is_ok_and(|mut d| d.next().is_none())
                || verzeichnis(&alt) == Ok(false);
            let sicher = ordner.parent() == Some(self.basis.as_path())
                && verzeichnis(&ordner) == Ok(true)
                && ordner.canonicalize().is_ok_and(|p| {
                    self.basis
                        .canonicalize()
                        .is_ok_and(|basis| p.parent() == Some(basis.as_path()))
                });
            if sicher && leer && fs::remove_dir_all(&ordner).is_ok() {
                fehler
            } else {
                format!(
                    "{fehler} Arbeitsordner blieb erhalten · {}",
                    ordner.display()
                )
            }
        };
        aufbau().map_err(&aufraeumen)?;
        tauschen(&self.basis, &alt, &neu, marke.vorhanden, [true; 2], pruefen).map_err(|e| {
            let nur_neue = NAMEN.iter().all(|n| {
                bestand(&neu.join(n))
                    .is_ok_and(|b| b.is_some_and(|b| b.marke.as_ref() == Some(&marke)))
            });
            if nur_neue && self.aktuell().is_ok() {
                aufraeumen(e)
            } else {
                format!("{e} Arbeitsordner blieb erhalten · {}", ordner.display())
            }
        })
    }

    pub fn zurueck<T>(
        &self,
        kontrollieren: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let _sperre = self.sperren()?;
        let marke = self
            .vorher()
            .ok_or("Kein gemeinsamer vorheriger Stand gefunden.")?;
        let ordner = stand(&self.basis, marke.nummer);
        let vorher = ordner.join("vorher");
        if !verzeichnis(&ordner)? || !verzeichnis(&vorher)? {
            return Err("Sicherungsordner fehlt. Aktive Werkzeuge bleiben erhalten.".into());
        }
        for (i, name) in NAMEN.iter().enumerate() {
            if bestand(&vorher.join(name))?.is_some() != marke.vorhanden[i] {
                return Err("Die Sicherung ist unvollständig oder verändert.".into());
            }
        }
        let ablage = ordner.join("zurueckgenommen");
        fs::create_dir(&ablage)
            .map_err(|e| format!("Ablage für die Rücknahme nicht verfügbar. {e}"))?;
        let ergebnis = tauschen(
            &self.basis,
            &ablage,
            &vorher,
            [true; 2],
            marke.vorhanden,
            kontrollieren,
        );
        if ergebnis.is_err() {
            let _ = fs::remove_dir(&ablage);
        }
        ergebnis
    }
}

fn verschieben(von: &Path, nach: &Path) -> Result<(), String> {
    if !verzeichnis(von)? || datei(nach)?.is_some() {
        return Err(format!(
            "Ordnerwechsel gesperrt. {} oder {} hat sich geändert.",
            von.display(),
            nach.display()
        ));
    }
    fs::rename(von, nach).map_err(|e| {
        format!(
            "{} konnte nicht verschoben werden. Laufende Rechenaufträge schließen. {e}",
            von.display()
        )
    })
}

fn tauschen<T>(
    basis: &Path,
    ablage: &Path,
    eingang: &Path,
    alt: [bool; 2],
    neu: [bool; 2],
    abnahme: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let mut schritte = Vec::new();
    let ergebnis = (|| {
        for (von, nach, auswahl) in [(basis, ablage, alt), (eingang, basis, neu)] {
            for (i, name) in NAMEN.iter().enumerate() {
                if auswahl[i] {
                    let a = von.join(name);
                    let b = nach.join(name);
                    verschieben(&a, &b)?;
                    schritte.push((a, b));
                }
            }
        }
        abnahme()
    })();
    ergebnis.map_err(|grund: String| {
        let mut offen = vec![];
        for (a, b) in schritte.into_iter().rev() {
            if let Err(e) = verschieben(&b, &a) {
                offen.push(e);
            }
        }
        if offen.is_empty() {
            format!("{grund} Der bisherige Stand ist wieder aktiv.")
        } else {
            format!(
                "{grund} Rücknahme unvollständig. Ordner prüfen · {} · {}",
                ablage.display(),
                offen.join(" ")
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Ort(PathBuf);
    impl Ort {
        fn neu() -> Self {
            let nr = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let p = env::temp_dir().join(format!("survey-werkzeuge-{}-{nr}", std::process::id()));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Ort {
        fn drop(&mut self) {
            if self.0.parent() == Some(env::temp_dir().as_path())
                && verzeichnis(&self.0) == Ok(true)
            {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
    }
    fn satz(p: &Path, quelle: &str) {
        for name in NAMEN {
            let ziel = p.join(name);
            fs::create_dir_all(&ziel).unwrap();
            fs::write(ziel.join("herkunft"), quelle).unwrap();
        }
    }
    fn herkunft(p: &Path, erwartet: &str) {
        for name in NAMEN {
            assert_eq!(
                fs::read_to_string(p.join(name).join("herkunft")).unwrap(),
                erwartet
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn nur_der_interpreter_darf_ein_link_sein() {
        use std::os::unix::fs::symlink;
        let ort = Ort::neu();
        let basis = ort.0.join("Werkzeug");
        let bin = basis.join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(basis.join("pyvenv.cfg"), "home = /usr/bin\n").unwrap();
        let exe = basis.join(INTERPRETER);
        symlink("/usr/bin/python3", &exe).unwrap();
        assert!(bestand(&basis).unwrap().unwrap().python.is_some());
        fs::rename(&bin, basis.join("alt")).unwrap();
        symlink("alt", &bin).unwrap();
        assert!(bestand(&basis).is_err());
    }

    #[test]
    fn fremde_ordner_und_eigene_interpreter_bleiben_geschuetzt() {
        let ort = Ort::neu();
        let basis = &ort.0;
        assert!(pfade(basis, [None, Some(basis.join("ausserhalb/python.exe"))]).is_err());
        assert!(pfade(basis, [Some(basis.join(NAMEN[0]).join(INTERPRETER)), None]).is_ok());
        satz(basis, "eigene Dateien");
        let p = basis.join(NAMEN[0]);
        assert!(bestand(&p).is_err());
        fs::write(p.join("pyvenv.cfg"), "home = lokales-python\n").unwrap();
        assert!(bestand(&p).unwrap().unwrap().python.is_none());
        fs::write(
            p.join(MARKE),
            r#"{"nummer":"../fremd","vorhanden":[true,true]}"#,
        )
        .unwrap();
        assert!(bestand(&p).is_err());
        herkunft(basis, "eigene Dateien");
    }

    #[test]
    fn fehler_beim_zweiten_ordner_oder_bei_der_abnahme_rollt_beide_zurueck() {
        let ort = Ort::neu();
        let basis = &ort.0;
        let alt = basis.join("vorher");
        let neu = basis.join("neu");
        fs::create_dir(&alt).unwrap();
        satz(basis, "alt");
        satz(&neu, "neu");
        let wechsel = |fehler| {
            tauschen(basis, &alt, &neu, [true; 2], [true; 2], || {
                herkunft(basis, "neu");
                if fehler {
                    Err("Abgebrochen.".into())
                } else {
                    Ok(())
                }
            })
        };
        fs::create_dir(alt.join(NAMEN[1])).unwrap();
        assert!(wechsel(false).is_err());
        herkunft(basis, "alt");
        fs::remove_dir(alt.join(NAMEN[1])).unwrap();
        assert!(wechsel(true).is_err());
        herkunft(basis, "alt");
        herkunft(&neu, "neu");
        wechsel(false).unwrap();
        herkunft(basis, "neu");
        herkunft(&alt, "alt");
    }

    #[test]
    fn ruecknahme_der_ersteinrichtung_erhaelt_andere_daten() {
        let ort = Ort::neu();
        let basis = &ort.0;
        let sicherung = basis.join("vorher");
        let weg = basis.join("zurueckgenommen");
        fs::create_dir(&sicherung).unwrap();
        fs::create_dir(&weg).unwrap();
        fs::write(basis.join("unbeteiligt"), "behalten").unwrap();
        satz(basis, "neu");
        tauschen(basis, &weg, &sicherung, [true; 2], [false; 2], || Ok(())).unwrap();
        assert!(NAMEN.iter().all(|n| !basis.join(n).exists()));
        herkunft(&weg, "neu");
        assert_eq!(
            fs::read_to_string(basis.join("unbeteiligt")).unwrap(),
            "behalten"
        );
    }
}
