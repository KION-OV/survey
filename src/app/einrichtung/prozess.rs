//! Ausschließlich lokale Programme. Keine Shell, keine Benutzereingabe als Befehl
//! und keine ungefilterten Ausgaben von Paketmanagern im Dialog.
use std::{
    env,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub(super) fn weiter(stop: &AtomicBool) -> Result<(), String> {
    if stop.load(Ordering::Acquire) {
        Err("Vorgang abgebrochen.".into())
    } else {
        Ok(())
    }
}

pub(super) fn lokal(p: &Path) -> bool {
    if !p.is_absolute() || p.components().any(|c| c == std::path::Component::ParentDir) {
        return false;
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        return matches!(p.components().next(), Some(Component::Prefix(n)) if matches!(n.kind(), Prefix::Disk(_)))
            && !p
                .components()
                .any(|c| c.as_os_str().eq_ignore_ascii_case("WindowsApps"));
    }
    #[cfg(not(windows))]
    true
}

/// Relative Ordner im Suchpfad könnten aus der geöffneten Projektablage stammen.
pub(super) fn programm(name: &Path) -> Option<PathBuf> {
    let finde = |p: PathBuf| {
        #[cfg(windows)]
        let p = if p.extension().is_none() {
            p.with_extension("exe")
        } else {
            p
        };
        #[cfg(windows)]
        if !p.extension().is_some_and(|s| s.eq_ignore_ascii_case("exe")) {
            return None;
        }
        if !lokal(&p) || !p.is_file() {
            return None;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if p.metadata().ok()?.permissions().mode() & 0o111 == 0 {
                return None;
            }
        }
        Some(p)
    };
    if name.is_absolute() {
        return finde(name.to_path_buf());
    }
    if name.components().count() != 1 {
        return None;
    }
    env::split_paths(&env::var_os("PATH")?).find_map(|dir| finde(dir.join(name)))
}

pub(super) fn befehl(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .current_dir(exe.parent().unwrap_or(exe))
        .env("OPENBLAS_NUM_THREADS", "1")
        .env("OMP_NUM_THREADS", "1")
        .env("UV_OFFLINE", "1")
        .env("UV_NO_CONFIG", "1");
    for key in ["SystemRoot", "WINDIR", "TEMP", "TMP", "LANG", "LC_ALL"] {
        if let Some(value) = env::var_os(key) {
            cmd.env(key, value);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
        if let Some(root) = env::var_os("SystemRoot").map(PathBuf::from) {
            cmd.env("PATH", root.join("System32"));
        }
    }
    #[cfg(not(windows))]
    cmd.env("PATH", "/usr/bin:/bin");
    cmd
}

// Auch eine fehlerhafte Python-Installation kann beide Ausgabekanäle füllen.
fn lesen(mut quelle: impl Read + Send + 'static) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = vec![];
        let mut buf = [0; 8192];
        while let Ok(n) = quelle.read(&mut buf) {
            if n == 0 {
                break;
            }
            if bytes.len() < 64 * 1024 {
                bytes.extend_from_slice(&buf[..n]);
            }
        }
        let _ = tx.send(bytes);
    });
    rx
}

fn beenden(child: &mut Child) {
    // Ein Windows-venv startet ein weiteres python.exe. Den ganzen Zweig
    // stoppen, bevor die temporäre Umgebung entfernt oder zurückbenannt wird.
    #[cfg(windows)]
    if let Some(root) = env::var_os("SystemRoot").map(PathBuf::from) {
        let exe = root.join("System32/taskkill.exe");
        if let Ok(mut ende) = befehl(&exe)
            .args(["/T", "/F", "/PID"])
            .arg(child.id().to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            let start = Instant::now();
            while matches!(ende.try_wait(), Ok(None)) {
                if start.elapsed() >= Duration::from_secs(4) {
                    let _ = ende.kill();
                    let _ = ende.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(40));
            }
        }
    }
    #[cfg(unix)]
    crate::laufzeit::gruppe_stoppen(child);
    let _ = child.kill();
    let _ = child.wait();
}

fn ursache(text: &str, code: Option<i32>) -> String {
    let s = text.to_ascii_lowercase();
    let hat = |begriffe: &[&str]| begriffe.iter().any(|wort| s.contains(wort));
    let grund = if hat(&["no space left", "disk full", "os error 112", "winerror 112"]) {
        "Der lokale Speicherplatz reicht nicht aus."
    } else if hat(&[
        "permission denied",
        "access is denied",
        "os error 5)",
        "winerror 5",
    ]) {
        "Zugriff verweigert. Ordnerrechte und laufende Programme prüfen."
    } else if hat(&["certificate", "tls error", "ssl error"]) {
        "Die sichere Verbindung zur Paketquelle ist fehlgeschlagen. Zertifikate prüfen."
    } else if hat(&["offline", "not in the cache"]) {
        "Im lokalen Cache fehlen Python oder Pakete. Online-Einrichtung separat bestätigen."
    } else if hat(&[
        "failed to download",
        "failed to fetch",
        "network",
        "dns",
        "connect error",
        "timed out",
        "connection",
        "request failed",
    ]) {
        "Die Paketquelle ist nicht erreichbar. Internetzugang oder Offline-Cache prüfen."
    } else if hat(&[
        "no solution",
        "no matching distribution",
        "no compatible",
        "no interpreter",
        "not found in",
        "no python",
    ]) {
        "Keine passende Python- oder Paketversion verfügbar. Plattform und Paketbestand prüfen."
    } else if hat(&[
        "unexpected argument",
        "unrecognized option",
        "unknown option",
    ]) {
        "Die Werkzeugversion unterstützt den benötigten Aufruf nicht. Aktuelles uv wählen."
    } else if hat(&[
        "dll load failed",
        "shared libraries",
        "no python at",
        "failed to locate",
    ]) {
        "Python oder eine benötigte Laufzeitbibliothek fehlt. Umgebung reparieren."
    } else {
        "Programmfehler. Pfad, Version und verfügbare Laufzeitbibliotheken prüfen."
    };
    format!(
        "{grund} (Prozessende {})",
        code.map_or_else(|| "ohne Code".into(), |n| n.to_string())
    )
}

pub(super) fn ausfuehren(
    cmd: &mut Command,
    stop: &AtomicBool,
    sekunden: u64,
) -> Result<String, String> {
    weiter(stop)?;
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut kind = cmd
        .spawn()
        .map_err(|e| format!("Programm konnte nicht starten. {e}"))?;
    let aus = lesen(kind.stdout.take().unwrap());
    let err = lesen(kind.stderr.take().unwrap());
    let start = Instant::now();
    let status = loop {
        if stop.load(Ordering::Acquire) || start.elapsed() >= Duration::from_secs(sekunden) {
            beenden(&mut kind);
            weiter(stop)?;
            return Err(format!(
                "Zeitlimit von {sekunden} s erreicht. Vorgang beendet."
            ));
        }
        match kind.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => thread::sleep(Duration::from_millis(70)),
            Err(e) => {
                beenden(&mut kind);
                return Err(format!("Prozessstatus nicht lesbar. {e}"));
            }
        }
    };
    let lese = |rx: mpsc::Receiver<Vec<u8>>| {
        rx.recv_timeout(Duration::from_secs(2))
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .map_err(|_| "Programmausgabe unvollständig.".to_owned())
    };
    let out = lese(aus)?;
    let fehler = lese(err)?;
    weiter(stop)?;
    if status.success() {
        Ok(out)
    } else {
        Err(ursache(&format!("{out}\n{fehler}"), status.code()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kein_aufruf_aus_dem_projekt_oder_mit_schluesseln() {
        assert!(programm(Path::new("lokal/python.exe")).is_none());
        let detail = "Failed to download https://name:geheim@beispiel.invalid/?token=test";
        let text = ursache(detail, Some(1));
        assert!(text.contains("erreichbar") && !text.contains("geheim") && !text.contains("token"));
        assert!(ursache("offline mode", Some(2)).contains("Cache"));
        assert!(ursache("os error 112", Some(1)).contains("Speicherplatz"));
    }
}
