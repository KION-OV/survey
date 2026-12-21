// Das Windows-x64-Paket ist über PyPI veröffentlicht. Sowohl die äußere
// Datei als auch der Programmeintrag in RECORD sind fest vorgegeben.
// https://pypi.org/pypi/uv/0.12.17/json
use super::{
    ausfuehren, hilfsprogramm, isoliert, programm, weiter, AtomicBool, Path, PathBuf, Programm,
};
use sha2::{Digest, Sha256};
use std::io::Read;

const URL:&str="https://files.pythonhosted.org/packages/54/19/1d5009571cecd0b1c4260823e95dc0c11ccc9429ad0a7cadebab855886cc/uv-0.12.17-py3-none-win_amd64.whl";
const WHEEL: &str = "7a14aafc5d5816cebfb8b61b8529fe6f9b99210363523fe2a9d441e757bd3cb7";
const UV: &str = "2019cdf564cb8f749262f5f021cedc75a99abb1c6081227ca340bbcda972611d";
const INHALT: &str = "uv-0.12.17.data/scripts/uv.exe";
const LAENGE: u64 = 18_001_212;

pub(super) fn programme() -> Option<(PathBuf, PathBuf)> {
    if !cfg!(all(windows, target_arch = "x86_64")) {
        return None;
    }
    let system = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32");
    Some((
        programm(&system.join("curl.exe"))?,
        programm(&system.join("tar.exe"))?,
    ))
}
fn pruefen(p: &Path, size: u64, hash: &str, stop: &AtomicBool) -> Result<(), String> {
    let f = std::fs::File::open(p).map_err(|e| format!("Hilfsdatei fehlt. {e}"))?;
    let meta = f.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() != size {
        return Err(
            "Die Größe der Hilfsdatei stimmt nicht. Die Einrichtung wurde gestoppt.".into(),
        );
    }
    let mut sha = Sha256::new();
    let mut input = f.take(size + 1);
    let mut block = [0u8; 32_768];
    loop {
        weiter(stop)?;
        let n = input.read(&mut block).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        sha.update(&block[..n]);
    }
    if format!("{:x}", sha.finalize()) != hash {
        return Err(
            "Der Prüfwert des Hilfsprogramms stimmt nicht. Kein Programm gestartet.".into(),
        );
    }
    Ok(())
}
pub(super) fn bereitstellen(
    neu: &Path,
    stop: &AtomicBool,
    melde: &dyn Fn(&str),
) -> Result<Programm, String> {
    let (curl, tar) = programme().ok_or(
        "Windows-Programme zum Herunterladen und Entpacken fehlen. Lokales uv.exe auswählen.",
    )?;
    weiter(stop)?;
    let dir = neu.join("Einrichtung");
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let wheel = dir.join("uv.whl");
    melde("uv für Windows x64 von PyPI laden und prüfen …");
    let mut cmd = isoliert(&curl, &dir);
    cmd.args([
        "--disable",
        "--proto",
        "=https",
        "--silent",
        "--show-error",
        "--fail",
        "--max-time",
        "180",
        "--connect-timeout",
        "15",
        "--max-filesize",
    ])
    .arg(LAENGE.to_string())
    .arg("--output")
    .arg(&wheel)
    .arg(URL);
    ausfuehren(&mut cmd, stop, 190).map_err(|e| {
        format!("uv konnte nicht geladen werden. Alternativ ein lokales uv.exe auswählen. {e}")
    })?;
    pruefen(&wheel, LAENGE, WHEEL, stop)?;
    let mut cmd = isoliert(&tar, &dir);
    cmd.arg("-xf").arg(&wheel).args([
        INHALT,
        "uv-0.12.17.dist-info/licenses/LICENSE-APACHE",
        "uv-0.12.17.dist-info/licenses/LICENSE-MIT",
    ]);
    ausfuehren(&mut cmd, stop, 45)?;
    let exe = dir.join(INHALT);
    pruefen(&exe, 42_286_384, UV, stop)?;
    let uv = hilfsprogramm("uv", &exe, stop)?;
    if super::UV_PAKET.strip_prefix("uv==") != Some(uv.version.as_str()) {
        return Err(
            "Die Programmversion stimmt nicht mit der freigegebenen Paketversion überein.".into(),
        );
    }
    Ok(uv)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archivabweichung_stoppt_vor_dem_entpacken() {
        let p = Path::new("Cargo.toml");
        let s = AtomicBool::new(false);
        assert!(pruefen(p, LAENGE, WHEEL, &s).is_err());
        assert!(pruefen(p, p.metadata().unwrap().len(), UV, &s).is_err());
        assert!(URL.starts_with("https://files.pythonhosted.org/"));
        assert!(URL.ends_with(&format!(
            "uv-{}-py3-none-win_amd64.whl",
            &super::super::UV_PAKET[4..]
        )));
    }
}
