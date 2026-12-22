//! Gemeinsame Programmpfade für die Werkzeugprüfung und den Messlauf.
use std::{env, path::PathBuf};

#[cfg(windows)]
pub const INTERPRETER: &str = "Scripts/python.exe";
#[cfg(unix)]
pub const INTERPRETER: &str = "bin/python";

fn absolut(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

pub fn daten() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        absolut("LOCALAPPDATA")
    }
    #[cfg(target_os = "macos")]
    {
        Some(absolut("HOME")?.join("Library/Application Support"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        absolut("XDG_DATA_HOME").or_else(|| Some(absolut("HOME")?.join(".local/share")))
    }
}

pub fn uv_cache() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        Some(daten()?.join("uv/cache"))
    }
    #[cfg(unix)]
    {
        Some(
            absolut("XDG_CACHE_HOME")
                .or_else(|| Some(absolut("HOME")?.join(".cache")))?
                .join("uv"),
        )
    }
}

pub fn uv_laufzeiten() -> Option<PathBuf> {
    #[cfg(windows)]
    let basis = absolut("APPDATA")?;
    #[cfg(unix)]
    let basis = absolut("XDG_DATA_HOME").or_else(|| Some(absolut("HOME")?.join(".local/share")))?;
    Some(basis.join("uv/python"))
}

pub fn python() -> PathBuf {
    env::var_os("SURVEY_PYTHON")
        .map(PathBuf::from)
        .or_else(|| {
            let p = daten()?.join("KionovSurvey/tools312").join(INTERPRETER);
            p.is_file().then_some(p)
        })
        .unwrap_or_else(|| PathBuf::from("python3"))
}

/// Nur für Prozesse mit eigens angelegter Prozessgruppe. Die PID bleibt
/// bis zum anschließenden wait reserviert, auch wenn der Starter schon endet.
#[cfg(unix)]
pub fn gruppe_stoppen(child: &std::process::Child) {
    if let Ok(pid) = i32::try_from(child.id()) {
        if pid > 1 {
            // SAFETY: nur die Gruppe dieses noch nicht eingesammelten Kindes.
            unsafe {
                libc::killpg(pid, libc::SIGKILL);
            }
        }
    }
}
