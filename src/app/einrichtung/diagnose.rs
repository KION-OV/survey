//! Die interaktive und die programmatische Diagnose verwenden dieselben Proben.
use super::prozess::{ausfuehren, befehl, programm, weiter};
use serde::Deserialize;
use std::{
    env,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

pub(super) const NAMEN: [&str; 2] = ["tools312", "venv"];
pub(super) const PYTHON: [&str; 2] = ["3.12", "3.11"];
pub(super) const AUFGABE: [&str; 2] = [
    "Aufmaß, registrierte Quellen und IFC",
    "Räumliche Bildregistrierung",
];
pub(super) use crate::laufzeit::INTERPRETER;
const PAKETE: [&str; 2] = [
    include_str!("../../../requirements.txt"),
    "pycolmap==4.2.1\nnumpy==2.4.6",
];

pub(super) fn pakete(i: usize) -> impl Iterator<Item = &'static str> {
    PAKETE[i]
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
}

fn einsatz(name: &str) -> &'static str {
    match name {
        "pypcd4" => "PCD",
        "laspy" => "LAS und LAZ",
        "lazrs" => "LAZ entpacken",
        "plyfile" => "PLY-Punkte",
        "pillow-heif" => "HEIC- und HEIF-Fotos",
        "pye57" => "E57",
        "numpy" => "Punkte und Matrizen",
        "Pillow" => "Fotos und Ausrichtung",
        "scipy" => "Kamerapassung und Punktabgleich",
        "opencv-python-headless" => "Bildmerkmale, Projektion und Video",
        "av" => "Videobilder, Zeiten und Ton",
        "ifcopenshell" => "IFC4 schreiben und lesen",
        "jsonschema" => "Übergabeschema",
        "pycolmap" => "Kamerastandorte und 3D-Punkte",
        _ => "Fachwerkzeug",
    }
}

#[derive(Deserialize)]
struct Paket {
    name: String,
    version: Option<String>,
    fehler: Option<String>,
}

#[derive(Deserialize)]
struct Probe {
    python: [u32; 3],
    art: String,
    bits: u32,
    pfad: PathBuf,
    umgebung: PathBuf,
    sfm: Option<PathBuf>,
    pakete: Vec<Paket>,
}

pub(super) struct Gruppe {
    pub pfad: String,
    pub quelle: &'static str,
    pub zeilen: Vec<(bool, String)>,
    pub umgebung: Option<PathBuf>,
}

impl Gruppe {
    pub fn bereit(&self) -> bool {
        !self.zeilen.is_empty() && self.zeilen.iter().all(|z| z.0)
    }
    pub fn fehler(&self) -> String {
        self.zeilen
            .iter()
            .filter(|z| !z.0)
            .map(|z| z.1.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

pub(super) struct Programm {
    pub pfad: PathBuf,
    pub version: String,
}

pub(super) struct Bericht {
    pub gruppen: [Gruppe; 2],
    pub uv: Result<Programm, String>,
    pub ffplay: Result<Programm, String>,
}

pub(super) fn zusatz(name: &str, result: &Result<Programm, String>) -> String {
    match result {
        Ok(p) => format!("{name} {} · {}", p.version, p.pfad.display()),
        Err(e) => format!("{name} · {e}"),
    }
}

impl Bericht {
    pub fn bereit(&self) -> bool {
        self.gruppen.iter().all(Gruppe::bereit)
    }
    pub fn text(&self) -> String {
        let mut zeilen = vec![];
        for (i, g) in self.gruppen.iter().enumerate() {
            zeilen.push(format!("{} · {} · {}", AUFGABE[i], g.quelle, g.pfad));
            for (ok, text) in &g.zeilen {
                zeilen.push(format!("{} · {text}", if *ok { "OK" } else { "Offen" }));
            }
        }
        zeilen.push(zusatz("Einrichtung mit uv (optional)", &self.uv));
        zeilen.push(zusatz("Wiedergabe mit ffplay (optional)", &self.ffplay));
        zeilen.join("\n")
    }
}

fn probe(i: usize, exe: &Path, stop: &AtomicBool) -> Result<Probe, String> {
    let mut cmd = befehl(exe);
    cmd.args(["-I", "-B", "-X", "utf8", "-c", include_str!("diagnose.py")]);
    for pin in pakete(i) {
        let (name, _) = pin.split_once("==").ok_or("Ungültige Paketvorgabe.")?;
        cmd.arg(name);
    }
    let json = ausfuehren(&mut cmd, stop, 75)?;
    serde_json::from_str(json.trim()).map_err(|_| "Die Python-Diagnose hat keinen vollständigen Bericht geliefert. Interpreter und Installation prüfen.".into())
}

fn auswerten(i: usize, p: &Probe) -> Vec<(bool, String)> {
    let [a, b, c] = p.python;
    let passt = format!("{a}.{b}") == PYTHON[i] && p.art == "cpython" && p.bits == 64;
    let mut zeilen = vec![(
        passt,
        format!(
            "Python {a}.{b}.{c} · {} Bit · benötigt CPython {} mit 64 Bit",
            p.bits, PYTHON[i]
        ),
    )];
    for pin in pakete(i) {
        let (name, soll) = pin.split_once("==").unwrap_or((pin, ""));
        let mut treffer = p.pakete.iter().filter(|z| z.name == name);
        let (ok, status) = match (treffer.next(), treffer.next()) {
            (Some(paket), None) => {
                let version = paket.version.as_deref().unwrap_or("fehlt");
                let ok = paket.fehler.is_none() && version == soll;
                let mut status = if version == soll {
                    version.to_string()
                } else {
                    format!("{version} · benötigt {soll}")
                };
                if let Some(e) = &paket.fehler {
                    status.push_str(&format!(" · {e}"));
                }
                (ok, status)
            }
            _ => (false, "Keine eindeutige Funktionsprobe".into()),
        };
        zeilen.push((ok, format!("{} · {name} {status}", einsatz(name))));
    }
    zeilen
}

fn untersuchen(
    i: usize,
    ort: &Path,
    quelle: &'static str,
    ziel: Option<&Path>,
    stop: &AtomicBool,
) -> (Gruppe, Option<PathBuf>) {
    let exe = programm(ort);
    let pfad = exe.as_deref().unwrap_or(ort);
    let mut g = Gruppe {
        pfad: if super::prozess::lokal(pfad) || pfad == Path::new("python3") {
            pfad.display().to_string()
        } else {
            "Kein gültiger lokaler Programmpfad".into()
        },
        quelle,
        zeilen: vec![],
        umgebung: None,
    };
    let Some(exe) = exe else {
        g.zeilen.push((
            false,
            format!(
                "Python {} fehlt oder der Pfad ist kein lokales Programm. {quelle} prüfen.",
                PYTHON[i]
            ),
        ));
        return (g, None);
    };
    match probe(i, &exe, stop) {
        Ok(p) => {
            g.zeilen = auswerten(i, &p);
            if p.pfad != exe {
                g.zeilen.push((
                    false,
                    format!(
                        "Der Aufruf startet einen anderen Interpreter · {}",
                        p.pfad.display()
                    ),
                ));
            }
            if ziel.is_some_and(|z| z != p.umgebung.as_path()) {
                g.zeilen.push((
                    false,
                    "Python verwendet nicht die neu eingerichtete Umgebung.".into(),
                ));
            }
            g.umgebung = Some(p.umgebung);
            (g, p.sfm)
        }
        Err(e) => {
            g.zeilen.push((false, e));
            (g, None)
        }
    }
}

/// Für die Abnahme vor dem Wechsel muss der Interpreter genau diese Umgebung
/// verwenden. Ein erfolgreicher Import aus einem System-Python genügt nicht.
pub(super) fn umgebung(i: usize, ordner: &Path, stop: &AtomicBool) -> Result<(), String> {
    let (gruppe, _) = untersuchen(
        i,
        &ordner.join(INTERPRETER),
        "Arbeitsordner",
        Some(ordner),
        stop,
    );
    if gruppe.bereit() {
        Ok(())
    } else {
        Err(gruppe.fehler())
    }
}

pub(super) fn hilfsprogramm(
    name: &str,
    pfad: &Path,
    stop: &AtomicBool,
) -> Result<Programm, String> {
    let exe = programm(pfad).ok_or("Kein lokales Programm im Suchpfad gefunden.")?;
    let mut cmd = befehl(&exe);
    cmd.arg(if name == "uv" {
        "--version"
    } else {
        "-version"
    });
    let text = ausfuehren(&mut cmd, stop, 10)?;
    let kopf = if name == "uv" {
        "uv "
    } else {
        "ffplay version "
    };
    let version = text
        .trim()
        .strip_prefix(kopf)
        .and_then(|s| s.split_whitespace().next())
        .filter(|s| {
            s.len() <= 80
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-_+".contains(c))
        })
        .ok_or("Programmversion nicht eindeutig lesbar.")?;
    Ok(Programm {
        pfad: exe,
        version: version.into(),
    })
}

fn uv_pfad() -> PathBuf {
    programm(Path::new("uv"))
        .or_else(|| {
            let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
            programm(&PathBuf::from(home).join(".local/bin/uv"))
        })
        .unwrap_or_else(|| PathBuf::from("uv"))
}

pub(super) fn pruefen(
    stop: &AtomicBool,
    wahl: Option<&Path>,
    melde: &dyn Fn(&str),
) -> Result<Bericht, String> {
    melde("Aufmaß, registrierte Quellen und IFC prüfen …");
    let python = crate::pilot::python();
    let quelle = if env::var_os("SURVEY_PYTHON").is_some() {
        "SURVEY_PYTHON"
    } else if python.is_absolute() {
        "SURVEY-Standardordner"
    } else {
        "Suchpfad"
    };
    let (basis, abgeleitet) = untersuchen(0, &python, quelle, None, stop);
    weiter(stop)?;
    melde("Räumliche Bildregistrierung prüfen …");
    // spatial.py leitet das zweite Programm von sys.executable ab, auch wenn
    // SURVEY_PYTHON oder ein Interpreter im Suchpfad verwendet wird.
    let sfm = match (env::var_os("SURVEY_SFM_PYTHON"), abgeleitet) {
        (Some(p), _) => untersuchen(1, Path::new(&p), "SURVEY_SFM_PYTHON", None, stop).0,
        (_, Some(p)) => untersuchen(1, &p, "Vom ersten Python abgeleitet", None, stop).0,
        _ => {
            // Bei einem kaputten ersten Interpreter den Standardbestand separat
            // prüfen, aber keinesfalls als tatsächlich aufgerufenen Pfad ausgeben.
            let mut g = if let Some(basis) =
                crate::laufzeit::daten().filter(|p| super::prozess::lokal(p))
            {
                let ziel = basis.join("KionovSurvey").join(NAMEN[1]).join(INTERPRETER);
                untersuchen(1, &ziel, "Nur Standardordner geprüft", None, stop).0
            } else {
                Gruppe {
                    pfad: "Pfad offen".into(),
                    quelle: "SURVEY_SFM_PYTHON",
                    zeilen: vec![],
                    umgebung: None,
                }
            };
            g.zeilen.insert(0,(false, "Der aktive zweite Pfad ist ohne erstes Python unklar. Beide Umgebungen einrichten oder beide Pfade angeben.".into()));
            g
        }
    };
    weiter(stop)?;
    melde("Einrichtung und optionale Wiedergabe prüfen …");
    let uv = hilfsprogramm(
        "uv",
        &wahl.map(Path::to_path_buf).unwrap_or_else(uv_pfad),
        stop,
    );
    let ffplay = hilfsprogramm("ffplay", Path::new("ffplay"), stop);
    weiter(stop)?;
    Ok(Bericht {
        gruppen: [basis, sfm],
        uv,
        ffplay,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versionsangabe_allein_genuegt_nicht() {
        let mut p = Probe {
            python: [3, 11, 8],
            art: "cpython".into(),
            bits: 64,
            pfad: PathBuf::new(),
            umgebung: PathBuf::new(),
            sfm: None,
            pakete: vec![],
        };
        for pin in pakete(1) {
            let (name, version) = pin.split_once("==").unwrap();
            p.pakete.push(Paket {
                name: name.into(),
                version: Some(version.into()),
                fehler: None,
            });
        }
        assert!(auswerten(1, &p).iter().all(|z| z.0));
        p.pakete[0].fehler = Some("Schnittstelle fehlt".into());
        p.pakete[1].version = Some("0.0".into());
        p.python[1] = 12;
        assert!(auswerten(1, &p).iter().all(|z| !z.0));
        assert!(auswerten(0, &p)
            .iter()
            .any(|z| !z.0 && z.1.contains("Bildmerkmale")));
    }
}
