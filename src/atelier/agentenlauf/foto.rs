//! Der Nachweis bezieht sich immer auf die Originaldatei. Bei HEIC/HEIF
//! bekommt die Bildanzeige oder ein bestätigter Auftrag nur das Hauptbild.
use super::*;

pub(super) fn heif(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("heic") || ext.eq_ignore_ascii_case("heif"))
}

pub(super) fn kopie(
    t: &Temp,
    source: &Path,
    basename: &str,
    stop: &AtomicBool,
    known: Option<&str>,
) -> Result<(PathBuf, String), String> {
    let size = fs::metadata(source).map_err(|e| e.to_string())?.len();
    if size == 0 || size > 40_000_000 {
        return Err("Bildbeleg fehlt oder ist größer als 40 MB.".into());
    }
    let original = Temp::neu()?;
    let raw = original.0.join("original");
    let mut input = fs::File::open(source)
        .map_err(|e| e.to_string())?
        .take(size + 1);
    let mut output = fs::File::create_new(&raw).map_err(|e| e.to_string())?;
    if std::io::copy(&mut input, &mut output).map_err(|e| e.to_string())? != size {
        return Err("Bild während der Auswahl verändert.".into());
    }
    drop(output);
    let sum = hash(&raw, stop)?;
    if known.is_some_and(|s| !sum.eq_ignore_ascii_case(s)) {
        return Err("Bild während der Auswahl verändert.".into());
    }
    let dest = if heif(source) {
        let dest = t.0.join(format!("{basename}.png"));
        let mut cmd = befehl(&crate::pilot::python(), &original.0);
        cmd.args(["-X", "utf8", "-I", "-c", include_str!("foto.py")]);
        let args = json!({"ausgabe":dest});
        let (ok, _, _) = ausfuehren(cmd, args.to_string().as_bytes(), stop, 90)?;
        if !ok
            || !fs::metadata(&dest)
                .is_ok_and(|f| f.is_file() && f.len() > 0 && f.len() <= 256 * 1024 * 1024)
        {
            return Err(
                "HEIC/HEIF nicht lesbar. Hauptbild, Bildgröße und Rechenwerkzeuge prüfen.".into(),
            );
        }
        dest
    } else {
        let ext = match image::ImageReader::open(&raw)
            .and_then(|r| r.with_guessed_format())
            .map_err(|e| e.to_string())?
            .format()
        {
            Some(image::ImageFormat::Png) => "png",
            Some(image::ImageFormat::Jpeg) => "jpg",
            _ => return Err("JPEG, PNG oder HEIC/HEIF wählen.".into()),
        };
        let dest = t.0.join(format!("{basename}.{ext}"));
        fs::rename(&raw, &dest).map_err(|e| e.to_string())?;
        dest
    };
    if hash(source, stop)? != sum {
        return Err("Bild während der Auswahl verändert.".into());
    }
    Ok((dest, sum))
}

#[cfg(test)]
pub(crate) fn pruefen(source: &Path) {
    let temp = Temp::neu().unwrap();
    let stop = AtomicBool::new(false);
    let original = hash(source, &stop).unwrap();
    let mut job = Auftrag {
        dateien: vec![source.to_path_buf()],
        ..Default::default()
    };
    let mut m = Modell::default();
    let (work, refs, _) = bilder(&temp, &job, &m, &stop).unwrap();
    assert_eq!(refs, [format!("c.heic · SHA256 {original}")]);
    m.quellen = refs.clone();
    job.belegnummern = vec![1];
    let (same, proof, _) = auswahl::genau(&temp, &job, &m, &stop).unwrap();
    assert_eq!(proof, refs);
    let sha = hash(&work[0], &stop).unwrap();
    assert_ne!(sha, original);
    assert_eq!(sha, hash(&same[0], &stop).unwrap());
    let b = &bildbezug::bildfolge(&m.quellen)[0];
    let picture = belegbild(source, b, &stop).unwrap();
    let img = dekodieren(&work[0]).unwrap();
    assert_eq!(picture.size, [img.width() as usize, img.height() as usize]);
    assert!(kopie(&temp, source, "ungültig", &stop, Some(&sha)).is_err());
    assert_eq!(hash(source, &stop).unwrap(), original);
}
