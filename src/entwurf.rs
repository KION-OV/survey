//! Lokale, an Projekt und Revisionsprüfwert gebundene Facharbeit.
use crate::{
    fach::Fach,
    plan::{Bezug, Plan},
    profil,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
const LIMIT: u64 = 32 * 1024 * 1024;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modell: Option<crate::atelier::Modell>,
    pub fach: Fach,
    pub notiz: String,
    pub markierung: Option<String>,
    pub vorschlag: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Datei {
    format: String,
    modul: String,
    quelle: Bezug,
    entwurf: Stand,
}
fn pruefen(p: &Plan, s: &Stand) -> Result<(), String> {
    if let Some(m) = &s.modell {
        m.pruefen()?;
        s.fach.survey.pruefe_mobilmasse(m)?;
        if p.bezug != m.quelle() {
            return Err("Entwurf und Projektbezug passen nicht zusammen.".into());
        }
    }
    if s.notiz.len() > 60_000 || s.vorschlag.as_ref().is_some_and(|s| s.len() > 60_000) {
        return Err("Der Text umfasst mehr als 60.000 Bytes.".into());
    }
    if s.markierung.as_ref().is_some_and(|k| p.index(k).is_none()) {
        return Err("Die Objektkennung fehlt im geladenen Modell.".into());
    }
    s.fach.survey.validate_mobile()?;
    if !s.fach.gueltig() {
        return Err("Fachwerte liegen außerhalb des unterstützten Bereichs.".into());
    }
    Ok(())
}
fn datei(path: &Path) -> Result<Datei, String> {
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    if !f.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Bitte eine reguläre Datei wählen.".into());
    }
    let mut b = Vec::new();
    f.take(LIMIT + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() as u64 > LIMIT {
        return Err("Der Fachentwurf ist größer als 32 MiB.".into());
    }
    let data: Datei = serde_json::from_slice(&b)
        .map_err(|_| format!("Kein gültiger {}-Entwurf.", profil::NAME))?;
    if data.format != "kionov.fach/1" || data.modul != profil::ID {
        return Err("Der Entwurf gehört zu einer anderen Anwendung oder Formatversion.".into());
    }
    Ok(data)
}
pub fn neu_zuordnen(path: &Path, p: &Plan) -> Result<(Bezug, Fach), String> {
    let data = datei(path)?;
    if p.bezug.beispiel
        || data.quelle.beispiel
        || p.bezug.projekt_id != data.quelle.projekt_id
        || p.bezug == data.quelle
    {
        return Err(
            "Für eine neue Zuordnung einen anderen Stand desselben realen Projekts wählen.".into(),
        );
    }
    Ok((data.quelle, data.entwurf.fach))
}
pub fn eigen(path: &Path) -> Result<Option<(Plan, Stand)>, String> {
    let d = datei(path)?;
    if let Some(m) = &d.entwurf.modell {
        if m.quelle() != d.quelle {
            return Err("Projektbezug verändert.".into());
        }
        let p = m.plan();
        pruefen(&p, &d.entwurf)?;
        return Ok(Some((p, d.entwurf)));
    }
    Ok(None)
}
/// Derselbe frei gezeichnete Stand wie im Windows-Paket, ohne lokale Pfade.
pub(crate) fn atelierhaus() -> Result<(Plan, Stand), String> {
    let d: Datei = serde_json::from_str(include_str!("../beispiele/Atelierhaus.survey.json"))
        .map_err(|e| e.to_string())?;
    let m = d
        .entwurf
        .modell
        .as_ref()
        .ok_or("Das Beispiel enthält kein Aufmaß.")?;
    if !d.quelle.beispiel
        || d.quelle != m.quelle()
        || d.format != "kionov.fach/1"
        || d.modul != profil::ID
        || !m.quellen.is_empty()
    {
        return Err("Das Beispiel braucht eine eigene Kennung ohne Aufnahmequellen.".into());
    }
    let p = m.plan();
    pruefen(&p, &d.entwurf)?;
    Ok((p, d.entwurf))
}
pub fn lesen(path: &Path, p: &Plan) -> Result<Stand, String> {
    let data = datei(path)?;
    if p.bezug != data.quelle {
        return Err(
            "Projekt oder Revision weichen ab. Öffne zuerst den zugehörigen PLAN-Stand.".into(),
        );
    }
    pruefen(p, &data.entwurf)?;
    Ok(data.entwurf)
}
pub fn speichern(path: &Path, p: &Plan, s: &Stand) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
    {
        return Err("Bitte einen neuen Dateinamen mit der Endung .json verwenden.".into());
    }
    pruefen(p, s)?;
    let data = Datei {
        format: "kionov.fach/1".into(),
        modul: profil::ID.into(),
        quelle: p.bezug.clone(),
        entwurf: s.clone(),
    };
    let b = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
    if b.len() as u64 > LIMIT {
        return Err("Der Entwurf ist zu groß.".into());
    }
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("Bitte einen neuen Namen wählen. {e}"))?;
    let result = f.write_all(&b).and_then(|_| f.sync_all());
    drop(f);
    result.map_err(|e| {
        format!("Speichern fehlgeschlagen. Die neue Datei kann unvollständig sein. {e}")
    })?;
    if &lesen(path, p)? != s {
        return Err("Beim Wiederlesen ist eine Abweichung aufgefallen.".into());
    }
    Ok(())
}
/// Nur einen zuvor in diesem Fenster geöffneten Fachentwurf fortschreiben.
/// Die Quelle und neu angelegte Kopien gehen weiterhin ausschließlich über
/// den lesenden bzw. create_new-Pfad.
pub fn fortschreiben(
    path: &Path,
    p: &Plan,
    vorher: &Stand,
    neu: &Stand,
) -> Result<Option<PathBuf>, String> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
        || !fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
    {
        return Err(
            "Diese Datei kann nicht fortgeschrieben werden. Bitte eine Kopie sichern.".into(),
        );
    }
    let pruefe_stand = || {
        if lesen(path, p).as_ref() != Ok(vorher) {
            return Err("Die gespeicherte Datei hat sich geändert. Den eigenen Stand als Kopie sichern oder die Datei erneut öffnen.".to_string());
        }
        Ok(())
    };
    pruefe_stand()?;
    if vorher == neu {
        return Ok(None);
    }
    let ordner = path.parent().ok_or("Dateiordner fehlt.")?;
    let name = path
        .file_stem()
        .and_then(|v| v.to_str())
        .ok_or("Dateiname fehlt.")?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let verlauf = ordner.join("SURVEY-Verlauf");
    fs::create_dir_all(&verlauf).map_err(|e| format!("Verlauf nicht beschreibbar. {e}"))?;
    let bak = verlauf.join(format!("{name}-{stamp}.json"));
    let temp = ordner.join(format!(".survey-{}-{stamp}.json", std::process::id()));
    speichern(&temp, p, neu)?;
    let eintragen = || -> Result<(), String> {
        speichern(&bak, p, vorher)?;
        pruefe_stand()?;
        fs::rename(&temp, path)
            .map_err(|e| format!("Datei konnte nicht aktualisiert werden. {e}"))?;
        if &lesen(path, p)? != neu {
            return Err(format!(
                "Stand beim Wiederlesen verändert. Der vorherige Entwurf liegt in {}.",
                bak.display()
            ));
        }
        Ok(())
    };
    if let Err(e) = eintragen() {
        let _ = fs::remove_file(temp);
        return Err(e);
    }
    Ok(Some(bak))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn getrennte_entwuerfe() {
        let mut p = Plan::beispiel();
        let file = std::env::temp_dir().join(format!(
            "{}-{}-{:?}.json",
            profil::ID,
            std::process::id(),
            std::thread::current().id()
        ));
        let mut s = Stand {
            notiz: "Außenwand – Handnotiz".into(),
            markierung: Some("UZ-04".into()),
            ..Default::default()
        };
        s.fach = s.fach.vorschlag();
        speichern(&file, &p, &s).unwrap();
        assert_eq!(lesen(&file, &p).unwrap(), s);
        assert!(speichern(&file, &p, &Stand::default()).is_err());
        let mut neu = s.clone();
        neu.notiz = "zweiter Stand".into();
        let bak = fortschreiben(&file, &p, &s, &neu).unwrap().unwrap();
        assert_eq!(lesen(&bak, &p).unwrap(), s);
        assert_eq!(lesen(&file, &p).unwrap(), neu);
        assert!(fortschreiben(&file, &p, &s, &Stand::default()).is_err());
        assert_eq!(lesen(&file, &p).unwrap(), neu);
        fs::remove_file(bak).unwrap();
        let mut bad = s.clone();
        bad.markierung = Some("fehlt".into());
        assert!(pruefen(&p, &bad).is_err());
        p.bezug.revision = "P28".into();
        assert!(lesen(&file, &p).is_err());
        fs::remove_file(file).unwrap()
    }
}
