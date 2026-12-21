//! Windows-Programmsymbol aus der gemeinsamen ICO-Datei. Ein einzelner
//! COFF-Abschnitt genügt auch bei der eigenständigen GNU-Toolchain ohne windres.
//! Aufbau: https://learn.microsoft.com/windows/win32/debug/pe-format#the-rsrc-section
use std::{env, fs, path::PathBuf};

const ICON: &str = "assets/KIONOV.survey.ico";
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

fn main() {
    println!("cargo:rerun-if-changed={ICON}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // IMAGE_FILE_MACHINE und der jeweilige Relokationstyp für eine 32-Bit-RVA.
    let (maschine, rva) = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "x86_64" => (0x8664, 0x0003),
        "x86" => (0x014c, 0x0007),
        "aarch64" => (0xaa64, 0x0002),
        "arm" => (0x01c4, 0x0002),
        arch => panic!("Unbekanntes Windows-Ziel für das Programmsymbol: {arch}"),
    };
    let ico = fs::read(ICON).expect("Programmsymbol lesen");
    let (daten, adressen) = ressourcen(&ico);
    let obj = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("survey-icon.obj");
    fs::write(&obj, objekt(maschine, rva, &daten, &adressen)).expect("Programmsymbol einbetten");
    println!("cargo:rustc-link-arg={}", obj.display());
}

fn setze(daten: &mut [u8], stelle: usize, wert: u32) {
    daten[stelle..stelle + 4].copy_from_slice(&wert.to_le_bytes());
}

// Die zurückgegebenen Positionen zeigen auf die noch einzutragenden Unterverzeichnisse.
fn verzeichnis(daten: &mut Vec<u8>, eltern: Option<usize>, ids: &[u16]) -> Vec<usize> {
    let anfang = daten.len();
    if let Some(stelle) = eltern {
        setze(daten, stelle, 0x8000_0000 | anfang as u32);
    }
    daten.resize(anfang + 16 + ids.len() * 8, 0);
    daten[anfang + 14..anfang + 16].copy_from_slice(&(ids.len() as u16).to_le_bytes());
    ids.iter()
        .enumerate()
        .map(|(i, &id)| {
            let eintrag = anfang + 16 + 8 * i;
            setze(daten, eintrag, id.into());
            eintrag + 4
        })
        .collect()
}

fn ressourcen(ico: &[u8]) -> (Vec<u8>, Vec<u32>) {
    assert!(
        ico.starts_with(&[0, 0, 1, 0]) && ico.len() >= 6,
        "ICO-Kopf fehlt"
    );
    let anzahl = u16::from_le_bytes([ico[4], ico[5]]);
    assert!(
        (1..=64).contains(&anzahl) && ico.len() <= 16 * 1024 * 1024,
        "Ungültige Symbolgröße"
    );
    let ende = 6 + 16 * anzahl as usize;
    let mut gruppe = ico[..6].to_vec();
    let mut bilder = Vec::new();
    let ids: Vec<_> = (1..=anzahl).collect();
    for (&id, eintrag) in ids.iter().zip(ico[6..ende].chunks_exact(16)) {
        let laenge = u32::from_le_bytes(eintrag[8..12].try_into().unwrap()) as usize;
        let start = u32::from_le_bytes(eintrag[12..16].try_into().unwrap()) as usize;
        assert!(start >= ende && start <= ico.len() && laenge > 0 && laenge <= ico.len() - start);
        bilder.push(&ico[start..start + laenge]);
        // In einer RT_GROUP_ICON steht anstelle der Dateiposition die Ressourcen-ID.
        gruppe.extend_from_slice(&eintrag[..12]);
        gruppe.extend_from_slice(&id.to_le_bytes());
    }
    bilder.push(&gruppe);

    // Typ → Kennung → Sprache (neutral) → Daten. Die erste Gruppe ist das EXE-Icon.
    let mut daten = Vec::new();
    let typen = verzeichnis(&mut daten, None, &[RT_ICON, RT_GROUP_ICON]);
    let mut eintraege = verzeichnis(&mut daten, Some(typen[0]), &ids);
    eintraege.extend(verzeichnis(&mut daten, Some(typen[1]), &[1]));
    let sprachen: Vec<_> = eintraege
        .into_iter()
        .map(|e| verzeichnis(&mut daten, Some(e), &[0])[0])
        .collect();
    let beschreibungen = daten.len();
    daten.resize(beschreibungen + 16 * bilder.len(), 0);
    let mut adressen = Vec::new();
    for (i, (&stelle, bild)) in sprachen.iter().zip(bilder).enumerate() {
        let beschreibung = beschreibungen + i * 16;
        setze(&mut daten, stelle, beschreibung as u32);
        let anfang = daten.len() as u32;
        setze(&mut daten, beschreibung, anfang);
        setze(&mut daten, beschreibung + 4, bild.len() as u32);
        adressen.push(beschreibung as u32);
        daten.extend_from_slice(bild);
        daten.resize(daten.len().next_multiple_of(4), 0);
    }
    (daten, adressen)
}

fn objekt(maschine: u16, rva: u16, daten: &[u8], adressen: &[u32]) -> Vec<u8> {
    const NAME: &[u8; 8] = b".rsrc\0\0\0";
    // 20 Bytes COFF-Kopf, 40 Bytes Abschnittskopf, Nutzdaten und Relokationen.
    let rel = 60 + daten.len() as u32;
    let mut obj = vec![0; 60];
    obj[0..2].copy_from_slice(&maschine.to_le_bytes());
    obj[2] = 1;
    setze(&mut obj, 8, rel + 10 * adressen.len() as u32);
    setze(&mut obj, 12, 1);
    obj[20..28].copy_from_slice(NAME);
    setze(&mut obj, 36, daten.len() as u32);
    setze(&mut obj, 40, 60);
    setze(&mut obj, 44, rel);
    obj[52..54].copy_from_slice(&(adressen.len() as u16).to_le_bytes());
    setze(&mut obj, 56, 0x4030_0040); // Lesbar, 4-Byte-Ausrichtung, initialisierte Daten.
    obj.extend_from_slice(daten);
    for stelle in adressen {
        obj.extend_from_slice(&stelle.to_le_bytes());
        obj.extend_from_slice(&0u32.to_le_bytes()); // Einziges Symbol ist der Abschnitt selbst.
        obj.extend_from_slice(&rva.to_le_bytes());
    }
    obj.extend_from_slice(NAME);
    obj.extend_from_slice(&[0, 0, 0, 0, 1, 0, 0, 0, 3, 0]); // Wert 0, Abschnitt 1, statisch.
    obj.extend_from_slice(&4u32.to_le_bytes()); // Leere Zeichenkettentabelle.
    obj
}
