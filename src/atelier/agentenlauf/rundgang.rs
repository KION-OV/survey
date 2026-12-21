//! Getrennte Sichtung über das gewählte Modell. Der Agent kann
//! Belege und Ortsbezüge vorschlagen, aber keine Bauteile erzeugen.
use super::*;
use crate::atelier::begehung::{Befund, Begehung, Quelle, Videoweg};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bereitstellung {
    lauf: String,
    verbrauch: Value,
    dauer_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ergebnis {
    vorbereitung: Option<Bereitstellung>,
    lauf: String,
    verbrauch: Value,
    ergebnis: Befund,
    quellen: Vec<Quelle>,
}

pub(super) fn bezug<'b>(a: &Auftrag, m: &'b Modell) -> Result<Option<&'b Begehung>, String> {
    if a.begehungsbezug.is_empty() {
        return Ok(m.begehungen.last());
    }
    m.begehungen
        .iter()
        .find(|b| b.lauf == a.begehungsbezug)
        .map(Some)
        .ok_or_else(|| "Gewählte Begehung fehlt in diesem Stand. Bezug neu wählen.".to_owned())
}

fn kontext(a: &Auftrag, m: &Modell, vorher: Option<&Begehung>) -> Value {
    let rund = |p: Punkt| p.map(|v| (v * 1000.).round() / 1000.);
    let bezug = m
        .waende
        .iter()
        .map(|w| {
            let o = w
                .oeffnungen
                .iter()
                .map(|o| {
                    json!([
                        o.id,
                        o.art,
                        rund(w.punkt(o.ab + 0.5 * o.breite)),
                        o.breite,
                        o.bruestung,
                        o.hoehe
                    ])
                })
                .collect::<Vec<_>>();
            json!([
                w.id,
                w.ebene,
                w.staffel,
                rund(w.a),
                rund(w.b),
                m.wandfuss(w),
                o
            ])
        })
        .collect::<Vec<_>>();
    json!({"frage":a.frage,"auswahl":a.bezug,"dialog":a.verlauf,
        "adresse":if a.adresse.is_empty(){&m.adresse}else{&a.adresse},
        "einheit":m.einheit,"ebenen_ab_null":m.ebenen.iter().map(|e|json!([e.name,e.z,e.hoehe])).collect::<Vec<_>>(),
        "gliederung":m.staffeln,"vorhandene_treppen":m.treppen.iter().enumerate().map(|(i,t)|
            json!({"nummer":i+1,"von":m.ebenen[t.ebene].name,"bis":m.ebenen[t.ebene+1].name,"entwurf":t})).collect::<Vec<_>>(),
        "registerformat":"Wandkennung, Ebene ab 0, Flügel, A-XY, B-XY, Fuß-Z, Öffnungen [Kennung, Art, Mitte XY, Breite, Brüstung, Höhe]. Ungeprüfter Modellstand, kein Messbeleg.",
        "register":bezug,"vorige_auswertung":vorher.map(|b|json!({
            "jetzt":b.stand==kamerabild::stand(m),"befund":b.ergebnis.befund,
            "stiegen":b.ergebnis.stiegen,"zuordnung":b.zuordnung,
            "hinweis":"Nur Kontext. Aktualität und Korrekturen beachten. Ausschließlich neu angehängte Belege als Nachweis verwenden."}))})
}

fn eingabe(
    a: &Auftrag,
    m: &mut Modell,
    t: &Temp,
    stop: &AtomicBool,
) -> Result<(Vec<Value>, Vec<String>, Vec<usize>), String> {
    let genau = !a.belegnummern.is_empty();
    let film = a.dateien.iter().filter(|p| video(p)).count();
    if a.dateien.is_empty() || a.dateien.len() > MAX_BILDER {
        return Err("Für die Begehung Originalbilder oder einen Film anhängen.".into());
    }
    if a.video == Videoweg::Original
        && (film != 1
            || a.dateien.len() != 1
            || !a.ton
            || genau
            || a.von != 0.
            || a.bis.is_some()
            || a.zwischenbilder)
    {
        return Err("Für das Direktvideo genau ein ganzes MP4- oder WebM-Original mit Ton wählen. Bildnummern und Zeitgrenzen entfernen.".into());
    }
    if film > 0 && genau && (a.ton || a.video != Videoweg::Bildfolge) {
        return Err("Die Bildnummern begrenzen die Auswahl. Für Video oder Ton die Nummern entfernen und den gewünschten Zeitraum wählen.".into());
    }
    // Beim Direktweg keine vorselektierte Serie decodieren oder senden.
    // Lokale Bildnummern entstehen aus den Zeitmarken des Videowerkzeugs.
    let leser = a.video != Videoweg::Bildfolge;
    if leser && (film == 0 || a.von < 0. || a.bis.is_some_and(|b| b <= a.von)) {
        return Err(
            "Für den Videoleser mindestens ein Video und einen gültigen Zeitabschnitt wählen."
                .into(),
        );
    }
    let mut fotos = a.clone();
    if leser {
        fotos.dateien.retain(|p| !video(p));
    }
    let (paths, mut qs, _) = if genau {
        auswahl::genau(t, a, m, stop)?
    } else {
        bilder(t, &fotos, m, stop)?
    };
    let mut nummern = a.belegnummern.clone();
    if !genau {
        for q in &qs {
            if !m.quellen.contains(q) {
                m.quellen.push(q.clone());
            }
            let alle = bildbezug::bildfolge(&m.quellen);
            for b in bildbezug::bildfolge(std::slice::from_ref(q)) {
                let i = alle
                    .iter()
                    .position(|u| u.name == b.name && u.sha == b.sha && u.zeit == b.zeit)
                    .ok_or("Bestehende Bildfolge prüfen.")?;
                nummern.push(i + 1);
            }
        }
    }
    if paths.len() != nummern.len() {
        return Err("Bilder und Originalbezüge stimmen nicht überein.".into());
    }
    let alle = bildbezug::bildfolge(&m.quellen);
    let mut gesehen = BTreeSet::new();
    let mut dateien = Vec::new();
    for datei in &a.dateien {
        let pfad = datei.canonicalize().map_err(|e| e.to_string())?;
        let name = pfad.file_name().unwrap_or_default().to_string_lossy();
        let sha = hash(&pfad, stop)?;
        let mut bilder = Vec::new();
        for (f, n) in paths.iter().zip(&nummern) {
            let b = n
                .checked_sub(1)
                .and_then(|i| alle.get(i))
                .ok_or("Bildkennung fehlt.")?;
            if b.sha != sha || b.name != name {
                continue;
            }
            let zeit = b
                .zeit
                .as_ref()
                .and_then(|t| t.strip_suffix(" s")?.parse::<f64>().ok());
            bilder.push(json!({"nr":n,"pfad":f,"zeit":zeit}));
        }
        if bilder.is_empty() && genau {
            continue;
        }
        let als_film = leser && video(&pfad);
        if als_film {
            let typ = if a.video == Videoweg::Original {
                "ganzes Video"
            } else {
                "lokaler Videoleser"
            };
            qs.push(format!("{name} · SHA256 {sha} · {typ}"));
        }
        if bilder.is_empty() && !als_film || !gesehen.insert(sha.clone()) {
            return Err("Für jede Quelle einen eindeutigen Beleg wählen. Mehrfach angehängte Originale entfernen.".into());
        }
        dateien.push(json!({"pfad":pfad,"name":name,"sha":sha,"film":video(&pfad),"von":a.von,"bis":a.bis,"bilder":bilder}));
    }
    if dateien.is_empty() {
        return Err("Keine der gewählten Aufnahmen verfügbar.".into());
    }
    Ok((dateien, qs, nummern))
}

// Belege werden immer an das Ende angefügt. Schon nummerierte Aufnahmen
// behalten auch nach einer erneuten Begehung ihren Platz.
fn videobelege(m: &mut Modell, q: &mut Quelle) -> Result<(), String> {
    let alle = bildbezug::bildfolge(&m.quellen);
    let mut neu = Vec::new();
    let mut zeiten = if q.weg == "original" {
        q.lokalzeiten.iter().map(|z| z[1]).collect()
    } else {
        q.bildzeiten.clone()
    };
    zeiten.sort_by(f64::total_cmp);
    q.bilder.clear();
    for zeit in zeiten {
        let t = format!("{zeit:.3} s");
        let nr = if let Some(i) = alle
            .iter()
            .position(|v| v.sha == q.sha && v.name == q.name && v.zeit.as_ref() == Some(&t))
        {
            i + 1
        } else {
            if neu.contains(&t) {
                continue;
            }
            neu.push(t);
            alle.len() + neu.len()
        };
        if !q.bilder.contains(&nr) {
            q.bilder.push(nr);
        }
    }
    if q.bilder.is_empty() {
        return Err("Es fehlen überprüfbare Bildzeiten. Den lokalen Videoleser wählen.".into());
    }
    for gruppe in neu.chunks(MAX_BILDER) {
        m.quellen.push(format!(
            "{} · SHA256 {} · {}",
            q.name,
            q.sha,
            gruppe.join(", ")
        ));
    }
    Ok(())
}

pub(super) fn sichten(
    a: &Auftrag,
    basis: &Modell,
    stop: &AtomicBool,
    melde: &impl Fn(Phase),
) -> Result<Antwort, Fehler> {
    if a.frage.trim().is_empty() {
        return Err("Auftrag für die Begehung eingeben.".into());
    }
    melde(Phase::Text("Originale für die Begehung prüfen".into()));
    let t = Temp::neu()?;
    let mut m = basis.clone();
    if m.waende.is_empty() && m.quellen.is_empty() && m.herkunft == "Feldaufmaß" {
        m.herkunft = "KI-Agent · Begehung".to_owned();
    }
    if !a.adresse.trim().is_empty() && a.adresse.trim() != m.adresse {
        m.adresse = a.adresse.trim().to_owned();
        m.ort = None;
        m.lage = None;
        m.sonne = None;
    }
    let (dateien, quellen, mut bilder) = eingabe(a, &mut m, &t, stop)?;
    let vorlage = kontext(a, &m, bezug(a, &m)?);
    if vorlage.to_string().len() > 390000 {
        return Err(
            "Modell zu umfangreich für eine gemeinsame Begehung. Bereich einzeln prüfen.".into(),
        );
    }
    let mut input = json!({"regel":include_str!("rundgang.txt"),"kontext":vorlage,"dateien":dateien,"video":a.video,"ton":a.ton,
        "stufe":a.stufe(),"survey":std::process::id()});
    if a.ki.ist_chatgpt() {
        input["codex"] = json!(codex());
    } else {
        input["ziel"] = a.ki.transport(true)?;
        fs::write(t.0.join("modellserver.py"), client::TRANSPORT).map_err(|e| e.to_string())?;
    }
    let script = t.0.join("medium.py");
    fs::write(&script, include_str!("medium.py")).map_err(|e| e.to_string())?;
    let art = if a.dateien.iter().any(|d| video(d)) {
        a.video.titel()
    } else {
        "Fotos und Pläne"
    };
    melde(Phase::Text(format!(
        "{} · {art} · Begehung und Stiegenhäuser",
        a.modelltext()
    )));
    let start = Instant::now();
    let mut cmd = befehl(&crate::pilot::python(), &t.0);
    cmd.args(["-X", "utf8", "-I"])
        .arg(&script)
        .env("OPENBLAS_NUM_THREADS", "1");
    let datei = t.0.join("Sichtung.txt");
    let mut zuletzt = String::new();
    let (ok, out, err) = mit_fortschritt(cmd, input.to_string().as_bytes(), stop, 3600, || {
        if let Ok(status) = fs::read_to_string(&datei) {
            if status != zuletzt && !status.is_empty() && status.len() < 350 {
                melde(Phase::Text(format!(
                    "{} · {} · {}",
                    a.modelltext(),
                    art,
                    status
                )));
                zuletzt = status;
            }
        }
    })?;
    if !ok {
        let msg = err.lines().rev().take(2).collect::<Vec<_>>().join(" ");
        return Err(format!(
            "Begehung · {art} · {}",
            msg.chars().take(650).collect::<String>()
        )
        .into());
    }
    let mut d: Ergebnis =
        serde_json::from_str(&out).map_err(|e| format!("Medienprotokoll unvollständig. {e}"))?;
    let kennung = |id: &str| {
        (8..=128).contains(&id.len()) && id.bytes().all(|c| c == b'-' || c.is_ascii_alphanumeric())
    };
    if !kennung(&d.lauf)
        || (a.video == Videoweg::Original) != d.vorbereitung.is_some()
        || d.vorbereitung
            .as_ref()
            .is_some_and(|v| !kennung(&v.lauf) || v.lauf == d.lauf)
        || d.quellen.len() != dateien.len()
        || d.quellen.iter().zip(&dateien).any(|(q, p)| {
            p["sha"] != q.sha
                || p["name"] != q.name
                || if p["film"] == true {
                    json!(a.video) != q.weg || (a.ton && q.tonspur && q.ton.is_empty())
                } else {
                    q.weg != "foto"
                }
        })
    {
        return Err(
            "Quellen, Tonspur oder Aufruf stimmen nicht mit dem Auftrag überein. Keine Änderung."
                .into(),
        );
    }
    if a.video == Videoweg::Original {
        videobelege(&mut m, &mut d.quellen[0])?;
        bilder = d.quellen[0].bilder.clone();
    } else if a.video == Videoweg::Leser {
        bilder.clear();
        for q in &mut d.quellen {
            if q.weg == "leser" {
                videobelege(&mut m, q)?;
            }
            bilder.extend_from_slice(&q.bilder);
        }
    }
    let lauf = a.ki.nachweis(&d.lauf);
    let mut aufrufe = Vec::new();
    let mut dauer = start.elapsed();
    if let Some(v) = d.vorbereitung {
        let zeit = Duration::from_millis(v.dauer_ms);
        aufrufe.push(Aufruf::neu(
            &a.ki.nachweis(&v.lauf),
            a.stufe(),
            "Original bereitstellen",
            zeit,
            &v.verbrauch,
        ));
        dauer = dauer.saturating_sub(zeit);
    }
    aufrufe.push(Aufruf::neu(&lauf, a.stufe(), art, dauer, &d.verbrauch));
    let stand = kamerabild::stand(&m);
    let mut b = Begehung {
        lauf: lauf.clone(),
        stand: stand.clone(),
        quellen: d.quellen,
        ergebnis: d.ergebnis,
        mit_ton: a.ton,
        zuordnung: vec![],
    };
    let original = json!({"begehung":b});
    b.ergebnis.pruefe_stellen(&b.quellen);
    // Unbekannte Kennungen werden niemals nach Ähnlichkeit verknüpft.
    for zugang in &mut b.ergebnis.stiegen {
        let mut laeufe = BTreeSet::new();
        zugang.treppen.retain(|nr| {
            if !laeufe.insert(*nr) {
                return false;
            }
            if *nr == 0 || *nr > m.treppen.len() {
                b.ergebnis.offen.push(format!(
                    "{} · Treppe {nr} fehlt im Entwurf. Zuordnung offen.",
                    zugang.name
                ));
                return false;
            }
            true
        });
        let mut ids = BTreeSet::new();
        zugang.anker.retain(|id| {
            if !ids.insert(id.clone()) {
                return false;
            }
            if begehung::anker(&m, id).is_some() {
                true
            } else {
                b.ergebnis.offen.push(format!(
                    "{} · Kennung {id} im Projekt nicht gefunden. Zuordnung offen.",
                    zugang.name
                ));
                false
            }
        });
    }
    for q in &b.quellen {
        let luecken = q.tonluecken();
        if q.tonspur && b.mit_ton && !luecken.is_empty() {
            let zeiten = luecken
                .iter()
                .take(12)
                .map(|[a, b]| format!("{a:.2}–{b:.2} s"))
                .collect::<Vec<_>>()
                .join(" · ");
            b.ergebnis.offen.push(format!(
                "Medium {} · {} belegt. Ton fehlt für {}{}",
                q.nr,
                format!("{:.1} von {:.1} Sekunden Ton", q.dauer_ton(), q.bis - q.von)
                    .replace('.', ","),
                zeiten.replace('.', ","),
                if luecken.len() > 12 {
                    " und weitere Abschnitte."
                } else {
                    ""
                }
            ));
        }
    }
    b.pruefen(&m, &stand)?;
    let mut text = format!("{}\n\n{}", b.titel(), b.ergebnis.befund);
    if b.ergebnis
        .offen
        .iter()
        .any(|v| v.starts_with("Quelle oder Zeitabschnitt"))
    {
        text=format!("Einzelne Belege ließen sich nicht bestätigen. Maßgeblich sind die geprüften Zuordnungen in der Begehung.\n\n{text}");
    }
    m.lauf = lauf.clone();
    m.begehungen.push(b);
    m.protokoll.push(super::super::werkzeuge::Lauf {
        id: lauf.clone(),
        aufrufe: aufrufe.clone(),
        auftrag: a.frage.clone(),
        antwort: text.clone(),
        internet: false,
        quellen: quellen.clone(),
        bilder,
        ansichten: 0,
        ueberlagerungen: vec![],
        suche: vec![],
    });
    m.pruefen()?;
    Ok(Antwort {
        text,
        aufrufe,
        modell: Some(m),
        lauf,
        quellen,
        original,
        suche: vec![],
        ansichten: 0,
        ueberlagerungen: vec![],
    })
}
