//! Die einzigen Netzwerkaufrufe der Einrichtung liegen hinter der ausdrücklichen
//! Installationsbestätigung. Keine externen Skripte und kein Shell-Aufruf.
use super::{
    diagnose::{self, hilfsprogramm, pakete, Bericht, Programm, INTERPRETER, NAMEN, PYTHON},
    prozess::{ausfuehren, befehl, programm, weiter},
    wechsel::Vorschau,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
};
mod archiv;

const INDEX: &str = "https://pypi.org/simple";
pub(super) const UV_PAKET: &str = "uv==0.12.17";

#[derive(Clone)]
pub(super) enum Start {
    Uv(PathBuf, String),
    Windows,
    Python(PathBuf),
}

impl Start {
    pub fn waehlen(bericht: &Bericht) -> Option<Self> {
        if let Ok(uv) = &bericht.uv {
            return Some(Self::Uv(uv.pfad.clone(), uv.version.clone()));
        }
        if archiv::programme().is_some() {
            return Some(Self::Windows);
        }
        // Keine Windows-Store-Aliasse starten. Das vorhandene Python erzeugt
        // nur ein neues Hilfs-venv, es erhält selbst keine Pakete.
        [
            crate::pilot::python(),
            PathBuf::from("python"),
            PathBuf::from("python3"),
        ]
        .into_iter()
        .find_map(|p| programm(&p))
        .map(Self::Python)
    }

    fn vorbereiten(
        &self,
        neu: &Path,
        offline: bool,
        stop: &AtomicBool,
        melde: &dyn Fn(&str),
    ) -> Result<Programm, String> {
        match self {
            Self::Uv(p, version) => {
                let uv = hilfsprogramm("uv", p, stop)?;
                if uv.version != *version {
                    return Err("Die Version von uv hat sich geändert. Erneut prüfen.".into());
                }
                Ok(uv)
            }
            Self::Windows => {
                if offline {
                    return Err(
                        "Für die Offline-Einrichtung zuerst ein lokales uv auswählen.".into(),
                    );
                }
                archiv::bereitstellen(neu, stop, melde)
            }
            Self::Python(p) => {
                if offline {
                    return Err(
                        "Für die Offline-Einrichtung zuerst ein lokales uv auswählen.".into(),
                    );
                }
                melde("Eigenes Hilfsprogramm für die Einrichtung vorbereiten …");
                let hilfe = neu.join("Einrichtung");
                let mut cmd = isoliert(p, neu);
                cmd.args(["-I", "-B", "-m", "venv"]).arg(&hilfe);
                ausfuehren(&mut cmd, stop, 120)
                    .map_err(|e| format!("Hilfsumgebung nicht anlegbar. Python mit venv und ensurepip oder uv wählen. {e}"))?;
                eigene_umgebung(&hilfe, None, stop)?;
                let mut pip = isoliert(&hilfe.join(INTERPRETER), neu);
                pip.args([
                    "-I",
                    "-B",
                    "-m",
                    "pip",
                    "--isolated",
                    "--no-input",
                    "--disable-pip-version-check",
                    "--no-cache-dir",
                    "install",
                    "--no-deps",
                    "--only-binary=:all:",
                    "--index-url",
                    INDEX,
                    UV_PAKET,
                ]);
                ausfuehren(&mut pip, stop, 180)
                    .map_err(|e| format!("uv konnte nicht bereitgestellt werden. {e}"))?;
                let uv = hilfsprogramm(
                    "uv",
                    &hilfe.join(if cfg!(windows) {
                        "Scripts/uv.exe"
                    } else {
                        "bin/uv"
                    }),
                    stop,
                )?;
                if UV_PAKET.strip_prefix("uv==") != Some(uv.version.as_str()) {
                    return Err(
                        "Die installierte uv-Version weicht von der bestätigten Version ab.".into(),
                    );
                }
                Ok(uv)
            }
        }
    }
}

// Keine Paketinstallation, solange der gestartete Interpreter seine Bibliotheken
// nicht in genau diesem neu angelegten Ordner ablegen würde.
fn eigene_umgebung(ordner: &Path, version: Option<&str>, stop: &AtomicBool) -> Result<(), String> {
    let exe = ordner.join(INTERPRETER);
    let mut cmd = isoliert(&exe, ordner);
    cmd.args([
        "-I",
        "-B",
        "-X",
        "utf8",
        "-c",
        r#"
import sys, sysconfig
from pathlib import Path
ziel = Path(sys.argv[1]).resolve(strict=True)
ok = (sys.prefix != sys.base_prefix and Path(sys.prefix).resolve() == ziel
      and sys.implementation.name == 'cpython' and sys.maxsize > 2**32
      and (not sys.argv[2] or '%d.%d' % sys.version_info[:2] == sys.argv[2])
      and all(ziel in Path(sysconfig.get_path(k)).resolve().parents
              for k in ('purelib', 'platlib', 'scripts')))
print('OK' if ok else 'STOP')
"#,
    ])
    .arg(ordner)
    .arg(version.unwrap_or_default());
    if ausfuehren(&mut cmd, stop, 30)?.trim() != "OK" {
        return Err("Python-Version oder Installationsziel weicht ab. Keine Pakete in diese Umgebung installiert.".into());
    }
    Ok(())
}

// Eine leere, eigene Heimat verhindert die Übernahme von Paketquellen,
// Anmeldungen, Proxy-Schlüsseln und Projektkonfigurationen. Der uv-Cache und
// bereits von uv verwaltete Python-Laufzeiten bleiben offline nutzbar.
fn isoliert(exe: &Path, neu: &Path) -> Command {
    let mut cmd = befehl(exe);
    cmd.current_dir(neu)
        .env("USERPROFILE", neu)
        .env("HOME", neu)
        .env("APPDATA", neu)
        .env("LOCALAPPDATA", neu)
        .env("TEMP", neu)
        .env("TMP", neu)
        .env(
            "PIP_CONFIG_FILE",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("NETRC", neu.join("ohne-anmeldung"))
        .env("UV_KEYRING_PROVIDER", "disabled")
        .env("UV_PYTHON_BIN_DIR", neu.join("bin"))
        .env("UV_HTTP_RETRIES", "1")
        .env("UV_HTTP_TIMEOUT", "45");
    if let Some(cache) = crate::laufzeit::uv_cache().filter(|p| super::prozess::lokal(p)) {
        cmd.env("UV_CACHE_DIR", cache);
    }
    if let Some(install) = crate::laufzeit::uv_laufzeiten().filter(|p| super::prozess::lokal(p)) {
        cmd.env("UV_PYTHON_INSTALL_DIR", install);
    }
    cmd
}

fn uv_befehl(uv: &Programm, neu: &Path, offline: bool) -> Command {
    let mut cmd = isoliert(&uv.pfad, neu);
    cmd.args(["--no-config", "--no-progress"]);
    if offline {
        cmd.args(["--offline", "--no-python-downloads"]);
    } else {
        cmd.env_remove("UV_OFFLINE");
    }
    cmd
}

fn installieren(
    uv: &Programm,
    neu: &Path,
    i: usize,
    offline: bool,
    stop: &AtomicBool,
    melde: &dyn Fn(&str),
) -> Result<(), String> {
    let ordner = neu.join(NAMEN[i]);
    let exe = ordner.join(INTERPRETER);
    let python = PYTHON[i];
    melde(&format!(
        "Python {python} in einem neuen Ordner einrichten …"
    ));
    let mut venv = uv_befehl(uv, neu, offline);
    venv.args(["venv", "--relocatable", "--python", python])
        .arg(&ordner);
    ausfuehren(&mut venv, stop, 480)
        .map_err(|e| format!("Python {python} konnte nicht eingerichtet werden. {e}"))?;
    eigene_umgebung(&ordner, Some(python), stop)?;
    melde(&format!("Pakete für Python {python} installieren …"));
    let mut pip = uv_befehl(uv, neu, offline);
    pip.args(["pip", "install", "--python"]).arg(&exe).args([
        "--only-binary",
        ":all:",
        "--index-url",
        INDEX,
    ]);
    for pin in pakete(i) {
        if !gueltig(pin) {
            return Err("Ungültige Paketvorgabe in der Anwendung.".into());
        }
        pip.arg(pin);
    }
    ausfuehren(&mut pip, stop, 900)
        .map_err(|e| format!("Pakete für Python {python} fehlen. {e}"))?;
    melde(&format!(
        "Abhängigkeiten und Funktionen von Python {python} prüfen …"
    ));
    let mut check = uv_befehl(uv, neu, true);
    check.args(["pip", "check", "--python"]).arg(&exe);
    ausfuehren(&mut check, stop, 90)
        .map_err(|e| format!("Abhängigkeiten für Python {python} sind unvollständig. {e}"))?;
    diagnose::umgebung(i, &ordner, stop)
}

fn gueltig(pin: &str) -> bool {
    pin.split_once("==").is_some_and(|(name, version)| {
        name.starts_with(|c: char| c.is_ascii_alphanumeric())
            && version.starts_with(|c: char| c.is_ascii_digit())
            && [name, version].iter().all(|s| {
                s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-._".contains(c))
            })
    })
}

pub(super) fn einrichten(
    ziel: &Vorschau,
    start: &Start,
    offline: bool,
    stop: &AtomicBool,
    melde: &dyn Fn(&str),
) -> Result<Bericht, String> {
    weiter(stop)?;
    ziel.einrichten(
        |neu| {
            let uv = start.vorbereiten(neu, offline, stop, melde)?;
            for i in 0..2 {
                installieren(&uv, neu, i, offline, stop, melde)?;
            }
            weiter(stop)?;
            melde("Bisherige Ordner sichern und neue Werkzeuge einsetzen …");
            Ok(())
        },
        || {
            weiter(stop)?;
            let wahl = match start {
                Start::Uv(p, _) => Some(p.as_path()),
                Start::Python(_) | Start::Windows => None,
            };
            let bericht = diagnose::pruefen(stop, wahl, melde)?;
            for (i, g) in bericht.gruppen.iter().enumerate() {
                let ordner = ziel.basis.join(NAMEN[i]);
                if !g.bereit() {
                    return Err(format!(
                        "Abschlussprüfung für Python {} fehlgeschlagen. {}",
                        PYTHON[i],
                        g.fehler()
                    ));
                }
                if Path::new(&g.pfad) != ordner.join(INTERPRETER)
                    || g.umgebung.as_deref() != Some(ordner.as_path())
                {
                    return Err(format!(
                        "Python {} verwendet nach dem Wechsel einen anderen Laufzeitpfad.",
                        PYTHON[i]
                    ));
                }
            }
            weiter(stop)?;
            Ok(bericht)
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nur_eingebettete_feste_pakete_keine_fremden_quellen() {
        assert!(pakete(0).chain(pakete(1)).chain([UV_PAKET]).all(gueltig));
        for eingabe in [
            "--index-url",
            "-r==3",
            "a>=2",
            "x==https://anders",
            "x==1 -r x",
        ] {
            assert!(!gueltig(eingabe));
        }
        let uv = Programm {
            pfad: PathBuf::from("uv.exe"),
            version: String::new(),
        };
        let cmd = uv_befehl(&uv, Path::new("neu"), true);
        assert!(cmd.get_args().any(|wert| wert == "--offline"));
        assert!(cmd.get_args().any(|wert| wert == "--no-python-downloads"));
        assert!(cmd
            .get_envs()
            .all(|(k, _)| k != "SURVEY_AI_API_KEY" && k != "PIP_INDEX_URL"));
    }
}
