//! Messbelege bleiben am ursprünglichen Flächenbezug. Die Anzeige verändert keinen Entwurf.
use super::*;
use crate::design::{SUB, TEAL, WARNUNG};

const RAND: [&str; 4] = ["Linke Laibung", "Rechte Laibung", "Unterkante", "Oberkante"];

fn liste(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn meter(v: &Value) -> String {
    v.as_f64()
        .map_or_else(|| "offen".into(), |x| format!("{x:.3} m"))
}

fn mm(v: &Value) -> String {
    v.as_f64()
        .map_or_else(|| "offen".into(), |x| format!("{:.1} mm", x * 1000.))
}

fn gruppe(v: &Value) -> String {
    v.as_u64()
        .and_then(|n| n.checked_add(1))
        .map_or_else(|| "Gruppe offen".into(), |n| format!("Gruppe {n}"))
}

fn bezug(q: &Value) -> String {
    let mut name = gruppe(q.get("jointGroup").unwrap_or(&q["group"]));
    if let Some(lauf) = q["run"].as_str() {
        if lauf == "new" {
            name.push_str(" · Nachaufnahme");
        } else {
            name.push_str(&format!(
                " · Lauf {}",
                lauf.chars().take(10).collect::<String>()
            ));
        }
        name.push_str(&format!(
            " · ursprünglich {}",
            gruppe(q.get("sourceGroup").unwrap_or(&q["group"]))
        ));
    }
    name
}

fn randnummer(v: &Value) -> Option<usize> {
    v.as_u64().filter(|n| *n < 4).map(|n| n as usize)
}

fn offene_masse(obs: &Value) -> [bool; 2] {
    let mut offen = [false; 2];
    for side in liste(&obs["openSides"]) {
        if let Some(k) = randnummer(side) {
            offen[k / 2] = true;
        }
    }
    // Ältere Befunde enthalten nur Abdeckung und konkurrierende Kanten.
    for (k, wert) in liste(&obs["support"]).iter().take(4).enumerate() {
        if wert.as_f64().is_none_or(|v| v < 0.6) {
            offen[k / 2] = true;
        }
    }
    for (k, rand) in liste(&obs["rims"]).iter().take(4).enumerate() {
        if rand["positionM"].as_f64().is_none()
            || rand["uncertaintyM"].as_f64().is_none_or(|v| v < 0.)
            || !matches!(
                rand["status"].as_str(),
                Some("single" | "consistent" | "complementary")
            )
        {
            offen[randnummer(&rand["side"]).unwrap_or(k) / 2] = true;
        }
    }
    for rand in liste(&obs["displacedRims"]) {
        if let Some(k) = randnummer(&rand["side"]) {
            offen[k / 2] = true;
        }
    }
    for kante in liste(&obs["secondaryEdges"]) {
        if kante["interior"] == true || kante["competingIndex"].as_u64().is_some() {
            match kante["axis"].as_u64() {
                Some(0) => offen[0] = true,
                Some(1) => offen[1] = true,
                _ => return [true; 2],
            }
        }
    }
    if obs["faceCoverage"].as_f64().is_some_and(|v| v > 0.05)
        || obs["depthCoverage"].as_f64().is_some_and(|v| v > 0.25)
        || liste(&obs["images"])
            .iter()
            .any(|v| v["contrary"].as_u64().is_some_and(|n| n > 0))
    {
        return [true; 2];
    }
    for grund in liste(&obs["issues"]) {
        match grund.as_str() {
            Some("conflict" | "openRim" | "sampling" | "multipleEdges")
                if offen.contains(&true) => {}
            _ => return [true; 2],
        }
    }
    if !offen.contains(&true) && liste(&obs["support"]).len() < 4 && liste(&obs["rims"]).len() < 4 {
        return [true; 2];
    }
    offen
}

/// Null ist bei Breite und Höhe die bestehende Kennzeichnung für ein offenes Maß.
/// Die ersten beiden Werte bleiben als Lage des Suchbereichs erhalten.
pub(super) fn luecken(obs: &Value, rect: &mut [f64; 4]) {
    for (achse, offen) in offene_masse(obs).into_iter().enumerate() {
        if offen {
            rect[2 + achse] = 0.;
        }
    }
}

fn ansichten(ui: &mut Ui, liste_der_bilder: &Value) {
    for bild in liste(liste_der_bilder) {
        let mut zeile = match (bild["file"].as_str(), bild["view"].as_str()) {
            (Some(datei), _) => datei.to_owned(),
            (_, Some(name)) => format!("Ansicht {name}"),
            _ => continue,
        };
        if let Some(s) = bild["seconds"].as_f64() {
            zeile.push_str(&format!(" · {s:.3} s"));
        } else if let Some(pts) = bild["pts"].as_i64() {
            zeile.push_str(&format!(" · Zeitstempel {pts}"));
        }
        if let Some(n) = bild["observations"].as_u64() {
            zeile.push_str(&format!(" · Bildpunkte {n}"));
        }
        ui.colored_label(SUB, zeile);
    }
}

fn randbeleg(ui: &mut Ui, rand: &Value, nr: usize) {
    let seite = randnummer(&rand["side"]).unwrap_or(nr);
    let zustand = match rand["status"].as_str() {
        Some("consistent") => "Quellen stimmen überein",
        Some("complementary") => "Teilansichten ergänzen sich",
        Some("single") => "Eine Quelle",
        Some("conflict") => "Widersprüchliche Lage",
        Some("planeConflict") => "Widersprüchliche Tiefe",
        Some("scattered") => "Zu große Streuung",
        Some("partial") => "Teilweise sichtbar",
        _ => "Rand offen",
    };
    let farbe = if rand["uncertaintyM"].is_number() {
        TEAL
    } else {
        WARNUNG
    };
    let titel = format!(
        "{} · {} · {zustand}",
        RAND[seite],
        meter(&rand["positionM"])
    );
    CollapsingHeader::new(RichText::new(titel).color(farbe))
        .id_salt(("messrand", nr))
        .show(ui, |ui| {
            ui.label(format!("Suchradius {}", mm(&rand["uncertaintyM"])));
            if rand["spreadM"].is_number() || rand["depthSpreadM"].is_number() {
                ui.label(format!(
                    "Unterschied der Quellen · Lage {} · Tiefe {}",
                    mm(&rand["spreadM"]),
                    mm(&rand["depthSpreadM"])
                ));
            }
            for messung in liste(&rand["sources"]) {
                ui.strong(format!(
                    "{} · {}",
                    bezug(messung),
                    meter(&messung["positionM"])
                ));
                if let Some(n) = messung["bins"].as_u64() {
                    ui.label(format!(
                        "{n} von 10 Streifen · Streuung {} · Abtastabstand {}",
                        mm(&messung["scatterM"]),
                        mm(&messung["samplingM"])
                    ));
                }
                ui.label(format!(
                    "Versatz zur Fläche {} · größte Messlaufabweichung {}",
                    mm(&messung["offsetM"]),
                    mm(&messung["residualM"])
                ));
                if let Some(winkel) = messung["minAngleDeg"].as_f64() {
                    ui.label(format!("Kleinste belegte Parallaxe {winkel:.2}°"));
                }
                let punkte = liste(&messung["indices"])
                    .iter()
                    .enumerate()
                    .filter_map(|(i, v)| {
                        let punkt = v.as_u64()?;
                        let streifen = messung["strips"][i].as_u64()?.checked_add(1)?;
                        Some(format!("{streifen} → {punkt}"))
                    })
                    .collect::<Vec<_>>();
                if !punkte.is_empty() {
                    ui.label(format!("Streifen → Originalpunkt · {}", punkte.join(", ")));
                } else if let Some(punkt) = messung["index"].as_u64() {
                    ui.label(format!("Originalpunkt {punkt}"));
                }
                ansichten(ui, &messung["views"]);
            }
        });
}

/// Die Hinweise und Zielkoordinaten beziehen sich auf die Aufnahme. Der
/// Messauftrag wird getrennt am aktuellen, gegebenenfalls gewendeten Bauteil angelegt.
pub(super) fn befund(ui: &mut Ui, obs: &Value) {
    if let Some(hint) = super::raum::hint(obs) {
        ui.strong(hint);
    }
    let auftrag = &obs["retake"];
    if let Some(grund) = auftrag["reason"].as_str() {
        ui.colored_label(WARNUNG, grund);
    }
    if let Some(aktion) = auftrag["action"].as_str() {
        ui.label(aktion);
    }
    if let [u, v] = liste(&auftrag["aimM"]) {
        ui.label(format!(
            "Suchziel im Messlauf · Station {} · Höhe {}",
            meter(u),
            meter(v)
        ));
    }
    let nachmessen = match offene_masse(obs) {
        [true, true] => Some("Breite und Höhe"),
        [true, false] => Some("Breite"),
        [false, true] => Some("Höhe"),
        _ => None,
    };
    if let Some(mass) = nachmessen {
        ui.colored_label(
            WARNUNG,
            format!("{mass} nachmessen. Abstand und Brüstung am Suchbereich prüfen."),
        );
    }
    if !liste(&obs["rims"]).is_empty() {
        ui.colored_label(SUB, "Station ab Wandanfang, Höhe ab Wandfuß. Der Suchradius beschreibt die Unsicherheit der Kante. Die Maßkontrolle bleibt separat.");
        for (k, rand) in liste(&obs["rims"]).iter().take(4).enumerate() {
            randbeleg(ui, rand, k);
        }
    } else {
        for (k, wert) in liste(&obs["support"]).iter().take(4).enumerate() {
            if let Some(v) = wert.as_f64() {
                ui.label(format!("{} · {:.0} % Randabdeckung", RAND[k], 100. * v));
            }
        }
    }
    for kante in liste(&obs["secondaryEdges"]) {
        let lage = if kante["axis"] == 0 {
            "Station"
        } else {
            "Höhe"
        };
        let mut zeile = format!(
            "Weitere Kante · {lage} {} · Versatz {} · {}",
            meter(&kante["positionM"]),
            mm(&kante["offsetM"]),
            gruppe(&kante["group"])
        );
        if let Some(n) = kante["index"].as_u64() {
            zeile.push_str(&format!(" · Originalpunkt {n}"));
        }
        ui.label(zeile);
    }
    for rand in liste(&obs["displacedRims"]) {
        if let Some(nr) = randnummer(&rand["side"]) {
            ui.label(format!(
                "{} · versetzte Fläche {} · {}",
                RAND[nr],
                mm(&rand["offsetM"]),
                gruppe(&rand["group"])
            ));
        }
    }
    for fund in liste(&obs["observations"]) {
        for (feld, typ) in [
            ("faceIndex", "in der Wandebene"),
            ("depthIndex", "auf anderer Tiefe"),
        ] {
            if let Some(punkt) = fund[feld].as_u64() {
                ui.label(format!(
                    "{} · Originalpunkt {punkt} {typ} im Suchbereich",
                    gruppe(&fund["group"])
                ));
            }
        }
    }
    for bild in liste(&obs["images"]) {
        let g = gruppe(&bild["group"]);
        if let Some(n) = bild["contrary"].as_u64().filter(|n| *n > 0) {
            ui.colored_label(
                WARNUNG,
                format!("{g} · {n} Bildpunkte in der Wandebene innerhalb der Öffnung"),
            );
            ansichten(ui, &bild["insideViews"]);
        }
        for (key, ort) in [("foreground", "vor"), ("through", "hinter")] {
            let sicht = &bild["sight"][key];
            if let Some(n) = sicht["points"].as_u64() {
                ui.label(format!(
                    "{g} · {n} Punkte {ort} der Wandebene aus Kamerasicht"
                ));
                ansichten(ui, &sicht["views"]);
            }
        }
    }
}

fn quelle(ui: &mut Ui, q: &Value) {
    let art = match q["kind"].as_str() {
        Some("images") => "Bildverband",
        Some("planes") => "Projizierte Ebenen",
        Some("scan") => "Scan",
        _ => "Messbeleg",
    };
    let mut titel = format!("{} · {art}", bezug(q));
    if let Some(n) = q["station"].as_u64().and_then(|n| n.checked_add(1)) {
        titel.push_str(&format!(" · Station {n}"));
    } else if let Some(id) = q["model"].as_u64() {
        titel.push_str(&format!(" · Modellkennung {id}"));
    }
    ui.strong(titel);
    if let Some(datei) = q["file"].as_str() {
        ui.label(datei);
    }
    if let Some(n) = q["points"].as_u64().or_else(|| q["count"].as_u64()) {
        let mut zeile = format!("Flächenpunkte {n}");
        if let Some(m) = q["context"].as_u64() {
            zeile.push_str(&format!(" · weitere Tiefenpunkte {m}"));
        }
        ui.label(zeile);
    }
    if let Some(n) = q["index"].as_u64().or_else(|| q["indices"][0].as_u64()) {
        ui.label(format!(
            "Originalpunkt {n} · Medianversatz der Gruppe {}",
            mm(&q["offsetM"])
        ));
    }
    if q["residual95M"].is_number() {
        ui.label(format!(
            "95 % der Flächenpunkte innerhalb {} · größte Messlaufabweichung {}",
            mm(&q["residual95M"]),
            mm(&q["residualM"])
        ));
    }
    if let Some(winkel) = q["medianAngleDeg"].as_f64() {
        ui.label(format!("Parallaxe im Median {winkel:.2}°"));
    }
    for ebene in liste(&q["planes"]) {
        if let Some(n) = ebene["fileIndex"].as_u64() {
            let datei = ebene["file"].as_str().unwrap_or("Lokale Ebene");
            ui.label(format!("{datei} · Punkt {n} in der Quelldatei"));
        }
    }
}

/// An einer Liste pro Fläche einen eigenen ui.push_id-Bereich verwenden.
pub(super) fn flaeche(ui: &mut Ui, d: &Detection) {
    let q = &d.quality;
    if let Some(kennung) = q["manual"]["reference"].as_str() {
        ui.label(format!(
            "Feldaufmaß · {kennung} · unabhängige Kontrolle prüfen"
        ));
        return;
    }
    let fusion = &q["fusion"];
    let aktuell = liste(&fusion["sources"]);
    let quellen = if aktuell.is_empty() {
        liste(&d.evidence)
    } else {
        aktuell
    };
    let offen = liste(&q["unresolved"]);
    let kanten = liste(&q["edges"]);
    let mut titel = match quellen.len() {
        0 => "Messbelege fehlen".to_string(),
        1 => "Messbelege · eine Gruppe".to_string(),
        n => format!("Messbelege · {n} Gruppen"),
    };
    if d.kind == "Wand" {
        titel.push_str(&format!(
            " · Vorschläge {} · Sichtlücken {}",
            d.holes.len(),
            offen.len()
        ));
    }
    let unsicher = quellen.is_empty()
        || !offen.is_empty()
        || q["sparse"] == true
        || q["x"]["weak"] == true
        || q["z"]["weak"] == true
        || !liste(&q["alternatives"]).is_empty();
    CollapsingHeader::new(RichText::new(titel).color(if unsicher { WARNUNG } else { TEAL }))
        .id_salt(("flaechenbeleg", d.geom.map(f64::to_bits)))
        .show(ui, |ui| {
            if d.geom[6] <= 0. {
                ui.label("Die Messfläche allein belegt keine Dicke. Gegenfläche oder separates Feldmaß prüfen.");
            }
            if let Some(auftrag) = fusion["retake"].as_str() {
                ui.colored_label(WARNUNG, auftrag);
            } else if q["sparse"] == true {
                ui.colored_label(WARNUNG, "Fläche nur teilweise erfasst. Weitere Standpunkte ergänzen.");
            }
            if q["x"]["weak"] == true || q["z"]["weak"] == true {
                ui.colored_label(WARNUNG, "Der Umriss ist uneinheitlich belegt. Abschlüsse nachmessen.");
            }
            for (name, ende) in ["Wandfuß", "Wandabschluss"].into_iter().zip(liste(&q["verticalEnds"])) {
                if let Some(n) = ende["bins"].as_u64().filter(|n| *n < 6) {
                    ui.colored_label(WARNUNG, format!("{name} nur in {n} von 10 Streifen erfasst. Höhe unabhängig messen."));
                }
            }
            if !liste(&q["alternatives"]).is_empty() {
                let andere = liste(&q["alternatives"]).iter().filter_map(Value::as_u64)
                    .filter_map(|v| v.checked_add(1)).map(|n| n.to_string())
                    .collect::<Vec<_>>().join(", ");
                ui.colored_label(WARNUNG, format!("Überlagerung mit folgenden Flächen im Messlauf prüfen · {andere}"));
            }
            if fusion["toleranceM"].is_number() {
                ui.label(format!("Ebenentoleranz {} · Tiefenvergleich beidseits bis {}",
                    mm(&fusion["toleranceM"]), mm(&fusion["depthWindowM"])));
            } else {
                ui.colored_label(SUB, "Einzelne Randunsicherheiten fehlen. Für den Quellenvergleich erneut einpassen.");
            }
            for (art, eintraege) in [("Sichtlücke", offen), ("Öffnungsvorschlag", kanten)] {
                for (i, obs) in eintraege.iter().enumerate() {
                    let mut name = format!("{art} {}", i + 1);
                    if let [x, z, _, _] = liste(&obs["rect"]) {
                        name.push_str(&format!(" · Station {} · Höhe {}", meter(x), meter(z)));
                    }
                    CollapsingHeader::new(name).id_salt((art, i)).show(ui, |ui| befund(ui, obs));
                }
            }
            for eintrag in quellen {
                ui.separator();
                quelle(ui, eintrag);
                let k = eintrag.get("jointGroup").unwrap_or(&eintrag["group"]);
                for bild in liste(&q["images"]).iter().filter(|b| &b["group"] == k) {
                    ansichten(ui, &bild["views"]);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offene_spannweiten_und_suchlage() {
        let original = [1.32, 0.85, 1.1, 1.65];
        for (obs, erwartet) in [
            (json!({"openSides":[0,1],"issues":["conflict"]}), [0., 1.65]),
            (json!({"support":[1.,1.,0.4,1.]}), [1.1, 0.]),
            (
                json!({"secondaryEdges":[{"axis":0,"competingIndex":0}]}),
                [0., 1.65],
            ),
            (json!({"issues":["foreground"]}), [0., 0.]),
            (json!({"rect":[1.32,0.85,1.1,1.65]}), [0., 0.]),
            (
                json!({"rims":[{"side":3,"status":"single","positionM":2.5,"uncertaintyM":null}]}),
                [1.1, 0.],
            ),
            (
                json!({"support":[0.6,1.,1.,1.],"openSides":[]}),
                [1.1, 1.65],
            ),
        ] {
            let mut rect = original;
            luecken(&obs, &mut rect);
            assert_eq!(rect[..2], original[..2]);
            assert_eq!(rect[2..], erwartet);
            let einmal = rect;
            luecken(&obs, &mut rect);
            assert_eq!(rect, einmal);
        }
    }
}
