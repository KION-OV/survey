//! Bereits registrierte Belege erneut genau so aufrufen, auch wenn sie
//! aus mehreren Durchgängen eines Films stammen. Keine neuen Bildnummern.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn nummern(s: &str) -> Result<Vec<usize>, String> {
    let mut ids = Vec::new();
    if s.trim().is_empty() {
        return Ok(ids);
    }
    let nr = |s: &str| {
        s.trim()
            .trim_start_matches('#')
            .parse::<usize>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or("Bildnummern ab 1, zum Beispiel 2, 5–9.")
    };
    for gruppe in s.split([',', ';']) {
        let (a, b) = if let Some((a, b)) = gruppe.split_once(['-', '–', '—']) {
            (nr(a)?, nr(b)?)
        } else {
            let a = nr(gruppe)?;
            (a, a)
        };
        if b < a || b - a >= MAX_BILDER || ids.len() + (b - a) >= MAX_BILDER {
            return Err("Aufsteigende Bereiche mit zusammen höchstens 48 Bildern angeben.".into());
        }
        for n in a..=b {
            if ids.contains(&n) {
                return Err(format!("Bild #{n} mehrfach ausgewählt."));
            }
            ids.push(n);
        }
    }
    Ok(ids)
}

pub(super) fn genau(
    t: &Temp,
    a: &Auftrag,
    basis: &Modell,
    stop: &AtomicBool,
) -> Result<(Vec<PathBuf>, Vec<String>, Vec<String>), String> {
    let ids = &a.belegnummern;
    if ids.is_empty()
        || ids.len() > MAX_BILDER
        || a.dateien.len() > MAX_BILDER
        || a.zwischenbilder
        || a.von != 0.
        || a.bis.is_some()
    {
        return Err("Für gespeicherte Bildnummern bis zu 48 Anhänge auswählen und die neue Zeitsuche ausschalten.".into());
    }
    let alle = bildbezug::bildfolge(&basis.quellen);
    let mut gesehen = BTreeSet::new();
    let mut gruppen = BTreeMap::<(&str, &str), Vec<(usize, Option<&str>)>>::new();
    let mut label = Vec::new();
    for (j, &k) in ids.iter().enumerate() {
        let bild = k
            .checked_sub(1)
            .and_then(|i| alle.get(i))
            .ok_or_else(|| format!("Bild #{k} fehlt im vorliegenden Stand."))?;
        if !gesehen.insert((&bild.sha, &bild.zeit)) {
            return Err(format!("Bild #{k} ist bereits in der Auswahl enthalten."));
        }
        gruppen
            .entry((&bild.name, &bild.sha))
            .or_default()
            .push((j, bild.zeit.as_deref()));
        label.push(format!(
            "#{k} · {}{}",
            bild.name,
            bild.zeit
                .as_ref()
                .map_or_else(String::new, |v| format!(" · {v}"))
        ));
    }
    let mut dateien = vec![PathBuf::new(); ids.len()];
    let mut qs = Vec::new();
    for ((name, sha), gruppe) in gruppen {
        let mut quelle = None;
        for p in &a.dateien {
            if p.file_name().is_some_and(|s| s == name)
                && fs::symlink_metadata(p).is_ok_and(|s| s.is_file())
                && hash(p, stop)?.eq_ignore_ascii_case(sha)
            {
                quelle = Some(p.canonicalize().map_err(|e| e.to_string())?);
                break;
            }
        }
        let src = quelle.ok_or_else(|| {
            format!("{name} · Original zu den Bildnummern fehlt oder Prüfwert geändert.")
        })?;
        let mut nachweis = format!("{name} · SHA256 {sha}");
        if video(&src) {
            let mut zeiten = vec![];
            let mut ziele = vec![];
            for (j, s) in gruppe {
                let s = s.ok_or("Zeitpunkt des Videobilds fehlt.")?;
                let zeit = s
                    .trim_end_matches(" s")
                    .parse::<f64>()
                    .map_err(|_| "Zeitpunkt ungültig.")?;
                ziele.push((j, zeit));
                dateien[j] = t.0.join(format!("wahl-{j}.jpg"));
                zeiten.push(s);
            }
            let mut cmd = befehl(&crate::pilot::python(), &t.0);
            cmd.args(["-X", "utf8", "-I", "-c", include_str!("../video.py")]);
            let (ok, out, _) = ausfuehren(
                cmd,
                json!({"name":src,"auswahl":ziele}).to_string().as_bytes(),
                stop,
                480,
            )?;
            let gelesen = serde_json::from_str::<Vec<f64>>(&out).unwrap_or_default();
            if !ok
                || gelesen.len() != ziele.len()
                || ziele
                    .iter()
                    .zip(gelesen)
                    .any(|((j, t), v)| (v - t).abs() > 0.001 || !dateien[*j].is_file())
            {
                return Err(format!("{name} · Die gespeicherten Zeitpunkte sind nicht mehr vollständig lesbar. Keine Ersatzbilder verwendet."));
            }
            if !hash(&src, stop)?.eq_ignore_ascii_case(sha) {
                return Err("Video während der Auswahl verändert.".into());
            }
            nachweis.push_str(&format!(" · {}", zeiten.join(", ")));
        } else {
            if gruppe.len() != 1
                || gruppe[0].1.is_some()
                || fs::metadata(&src).map_err(|e| e.to_string())?.len() > 40_000_000
            {
                return Err(format!("{name} · Bildbezug oder Größe prüfen."));
            }
            let j = gruppe[0].0;
            let ext = match image::ImageReader::open(&src)
                .and_then(|r| r.with_guessed_format())
                .map_err(|e| e.to_string())?
                .format()
            {
                Some(image::ImageFormat::Png) => "png",
                Some(image::ImageFormat::Jpeg) => "jpg",
                _ => return Err("Nur JPEG- oder PNG-Bildbelege verwenden.".into()),
            };
            dateien[j] = t.0.join(format!("wahl-{j}.{ext}"));
            fs::copy(&src, &dateien[j]).map_err(|e| e.to_string())?;
            if !hash(&dateien[j], stop)?.eq_ignore_ascii_case(sha) {
                return Err("Bild während der Auswahl verändert.".into());
            }
        }
        qs.push(nachweis);
    }
    Ok((dateien, qs, label))
}
