//! Auflösen von Messzielen bleibt lokal. Kennungen sind keine freigebenden
//! Anweisungen. Dasselbe Ziel gilt vom ersten Lesen bis zur Vorschau.
use super::*;
use crate::atelier::{
    messbuch::{Index, Status, Ziel},
    Modell,
};
type Zeichnung<'a> = Option<(&'a Modell, Option<&'a Ziel>)>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Referenz {
    Geschoss(String),
    Blatt(Ziel),
    Aufnahme(usize, usize),
}

fn grenze(c: char) -> bool {
    !c.is_alphanumeric() && c != '_'
}
pub(super) fn ersetzen(text: &mut String, id: &str, label: &str) -> bool {
    if id.trim().is_empty() {
        return false;
    }
    let mut pos = Vec::new();
    for (i, _) in text.char_indices() {
        let j = i + id.len();
        if text
            .get(i..j)
            .is_some_and(|s| s.eq_ignore_ascii_case(id) || s.to_lowercase() == id.to_lowercase())
            && text[..i].chars().next_back().is_none_or(grenze)
            && text[j..].chars().next().is_none_or(grenze)
        {
            pos.push(i);
        }
    }
    for i in pos.iter().rev() {
        text.replace_range(*i..*i + id.len(), label)
    }
    !pos.is_empty()
}

pub(super) fn benannt(
    text: &mut String,
    s: &Survey,
    m: Option<&Modell>,
) -> Resultat<Option<Referenz>> {
    let mut ziele = Vec::new();
    let mut refs = vec![];
    if let Some(m) = m {
        for w in &m.waende {
            for o in &w.oeffnungen {
                refs.push((
                    &o.id,
                    &o.art,
                    Referenz::Blatt(Ziel::Oeffnung(w.id.clone(), o.id.clone())),
                ));
            }
        }
    }
    for (i, w) in s.items.iter().enumerate() {
        for (n, o) in w.holes.iter().enumerate() {
            refs.push((&o.id, &o.kind, Referenz::Aufnahme(i, n)));
            if !o.target.is_empty() {
                refs.push((&o.target, &o.kind, Referenz::Aufnahme(i, n)))
            }
        }
    }
    refs.sort_by_key(|(name, _, _)| std::cmp::Reverse(name.len()));
    let alt = text.clone();
    for (id, art, r) in refs {
        if id.len() < 2 || id.chars().all(char::is_alphabetic) {
            continue;
        }
        if ersetzen(&mut alt.clone(), id, "") {
            let label = match art.as_str() {
                "Fenster" => "[Fenster]",
                "Tür" => "[Tür]",
                _ => "[Öffnung]",
            };
            ersetzen(text, id, label);
            if !ziele.contains(&r) {
                ziele.push(r)
            }
        }
    }
    if ziele.len() > 1 {
        return Err("Mehrere Öffnungen passen. Welche einzelne Öffnung soll ich zuerst prüfen? Bitte im Modell auswählen.".into());
    }
    // Eine fremde Fensterkennung darf nicht still auf die Vorauswahl fallen.
    if text.split(grenze).any(|s| {
        s.len() > 1
            && matches!(s.as_bytes()[0], b'F' | b'f')
            && s[1..].bytes().all(|v| v.is_ascii_digit())
    }) {
        return Err("Diese Fensterkennung finde ich hier nicht. Welches Fenster meinst du?".into());
    }
    let mut geschosse = Vec::new();
    if let Some(study) = s.mobil.active() {
        let mut orte = study.data.areas.iter().collect::<Vec<_>>();
        orte.sort_by_key(|a| std::cmp::Reverse(a.name.len()));
        // Gleiche Namen bei verschiedenen Gebäudeteilen bleiben mehrdeutig.
        // Ein längerer Ortsname bindet vor einem darin enthaltenen Teilnamen.
        let mut ebenen = std::collections::BTreeMap::<String, Vec<_>>::new();
        const EG: [&str; 4] = ["erdgeschoss", "eg", "piano terra", "ground floor"];
        for a in orte
            .iter()
            .filter(|a| a.kind == crate::aufnahme::Kind::Level)
        {
            let mut name = a.name.to_lowercase();
            if EG.contains(&name.as_str()) {
                name = EG[0].to_owned();
            }
            ebenen.entry(name).or_default().push(a.id.clone());
        }
        let mut ebenen = ebenen.into_iter().collect::<Vec<_>>();
        ebenen.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        for (name, ids) in ebenen {
            let mut treffer = ersetzen(text, &name, "[Geschoss]");
            if name == EG[0] {
                for alias in &EG[1..] {
                    treffer |= ersetzen(text, alias, "[Geschoss]");
                }
            }
            if treffer {
                geschosse.extend(ids);
            }
        }
        for a in orte {
            ersetzen(text, &a.name, "[Bereich]");
        }
        ersetzen(text, &study.data.name, "[Bereich]");
    }
    if geschosse.len() > 1 {
        return Err(
            "Mehrere Geschosse passen. Welches einzelne Geschoss soll ich auswerten?".into(),
        );
    }
    Ok(ziele
        .pop()
        .or_else(|| geschosse.pop().map(Referenz::Geschoss)))
}

fn zeichnung(
    m: &Modell,
    wahl: Option<&Ziel>,
    z: Option<&Ziel>,
    v: &Value,
    s: &Survey,
) -> Resultat<Preview> {
    let nr = v["args"]["ordinal"].as_u64().unwrap_or_default() as usize;
    let art = v["args"]["target"].as_str().unwrap_or_default();
    if !matches!(art, "window" | "opening" | "selection") {
        return Err("Welche Fensterbrüstung meinst du?".into());
    }
    let wand = z.or(wahl).and_then(|t| t.wand());
    let mut fenster = Vec::new();
    for w in m.waende.iter().filter(|w| wand.is_none_or(|id| w.id == id)) {
        for o in w.oeffnungen.iter().filter(|o| o.art == "Fenster") {
            fenster.push((o.ab, Ziel::Oeffnung(w.id.clone(), o.id.clone())));
        }
    }
    fenster.sort_by(|a, b| a.0.total_cmp(&b.0));
    let unklar = "Welches Fenster meinst du? Bitte Wand oder Fenster in der Zeichnung auswählen.";
    let ziel = if nr > 0 {
        if wand.is_none() && fenster.len() > 1 {
            return Err(unklar.into());
        }
        let v = &fenster.get(nr - 1).ok_or(unklar)?.1;
        if z.is_some_and(|x| x != v) {
            return Err("Die Kennung und die Reihenfolge ab Wandanfang widersprechen sich. Welches Fenster meinst du?".into());
        }
        v.clone()
    } else if let Some(wert @ Ziel::Oeffnung(..)) = z.or(wahl) {
        wert.clone()
    } else if fenster.len() == 1 {
        fenster[0].1.clone()
    } else {
        return Err(unklar.into());
    };
    let (station, _) = fenster.iter().find(|f| f.1 == ziel).ok_or(unklar)?;
    let index = Index::neu(m);
    let status = index.ergebnis(&ziel).ok_or(unklar)?;
    let messung = s.auftrag_zeichnung(m, &ziel);
    use crate::sprache::{meldung, satz, t};
    let label = satz!(
        "{} · Station {:.3} m ab Wandanfang · Brüstung {}",
        ziel.anzeige(),
        station,
        t(status.status[1].text())
    );
    let auftrag = match messung {
        Ok(task) => task,
        Err(e) => {
            let e = meldung(e);
            return Ok(Preview{
               action:Action::Book(ziel,false),
               label:satz!("{label}. {e} Im Messbuch die Brüstung vor Ort messen und unabhängig kontrollieren."),
               launch:None,ticket:None
            });
        }
    };
    let (laden,ticket,extra)=match s.mobilwerte(&auftrag)?{
        Some((_,_,spur)) if status.reihe.and_then(|r|r.mobil.as_ref())==Some(&spur) && status.status[1]==Status::Geprueft=>
            (false,None,t("Dieses Messpaar ist bereits geprüft. Im Messbuch anzeigen.").to_owned()),
        Some((b,w,_))=>{
            let a=w.messung.ok_or("Messung fehlt.")?*1000.;
            let c=w.kontrolle.ok_or("Kontrolle fehlt.")?*1000.;
            let laden=v["tool"]=="sill";
            let hinweis=t(if laden{
                "Nur die Brüstung im Messbuch vorlegen. Prüfgrenze kontrollieren und Änderung dort bestätigen."
            }else{
                "Beide Beobachtungen liegen vor. Im Messbuch prüfen."
            });
            (laden,None,satz!("{} · {a:.2} mm ({}) · Kontrolle {c:.2} mm ({}) · Δ {:+.2} mm. {}",s.mobilort(),b.quelle,b.kontrolle,a-c,hinweis))
        }
        None=>(false,Some(auftrag),t("Ab Fertigfußboden bis zur Unterkante messen. Eine zweite Beobachtung mit eigenem Beleg erfassen.").to_owned())
    };
    Ok(Preview {
        action: Action::Book(ziel, laden),
        label: format!("{label}\n{extra}"),
        launch: None,
        ticket,
    })
}

// Das Sprachmodell benennt die Absicht. Objekt und Zahlen werden erst hier
// gegen die bearbeitbare Zeichnung oder die Messfläche geprüft.
pub(super) fn vorbereiten(
    f: &Fach,
    p: &Plan,
    scope: &[usize],
    v: &Value,
    last: Option<&str>,
    selection: Option<&str>,
    modell: Zeichnung<'_>,
    referenz: Option<&Referenz>,
) -> Resultat<Preview> {
    let mut entwurf = zuordnen(f, p, scope, v, last, selection, modell, referenz)?;
    if let Some(ticket) = &mut entwurf.ticket {
        let wunsch = v["args"]["viewpoint"]
            .as_str()
            .filter(|_| v["tool"] == "request");
        let text = match wunsch {
            Some(code) => Some(crate::sprache::t(ticket.vorschlag(code)?).to_owned()),
            None => ticket.hinweis(),
        };
        if let Some(text) = text {
            entwurf.label.push('\n');
            entwurf.label.push_str(&text);
        }
    }
    Ok(entwurf)
}

fn zuordnen(
    f: &Fach,
    p: &Plan,
    scope: &[usize],
    v: &Value,
    last: Option<&str>,
    selection: Option<&str>,
    modell: Zeichnung<'_>,
    referenz: Option<&Referenz>,
) -> Resultat<Preview> {
    let tool = v["tool"].as_str().unwrap_or("");
    if tool == "storey"
        || (matches!(referenz, Some(Referenz::Geschoss(_))) || v["args"]["target"] == "level")
            && matches!(tool, "coverage" | "reconstruct" | "inspect")
    {
        let s = &f.survey;
        let study = s
            .mobil
            .active()
            .ok_or("Bitte zuerst ein mobiles Aufnahmeprojekt mit Geschossen und Räumen öffnen.")?;
        let Some(Referenz::Geschoss(id)) = referenz else {
            return Err("Welches Geschoss meinst du? Bitte nenne den Namen aus dem mobilen Aufnahmeprojekt.".into());
        };
        if !matches!(v["args"]["target"].as_str(), Some("level" | "selection"))
            || v["args"]["ordinal"].as_u64().unwrap_or_default() > 0
        {
            return Err("Welches Geschoss meinst du? Bitte nenne den Namen aus dem mobilen Aufnahmeprojekt.".into());
        }
        let mut next = s.clone();
        next.mobil.room = id.clone();
        let liste = next.geschoss_offen(p);
        if liste.is_empty() {
            return Err("Noch keine Räume oder Aufnahmen in diesem Geschoss.".into());
        }
        let mut label = crate::sprache::satz!(
            "{} · {} Bereiche. Geschossbezug, Einheiten und Auswahl vor der Berechnung prüfen.",
            study.data.place(id),
            liste.len()
        );
        for ort in liste.iter().take(4) {
            label.push('\n');
            label.push_str(ort)
        }
        if liste.len() > 4 {
            label.push('\n');
            label.push_str(&crate::sprache::satz!(
                "{} weitere Bereiche in der Geschossübersicht",
                liste.len() - 4
            ));
        }
        return Ok(Preview {
            ticket: None,
            action: Action::Storey(id.clone()),
            label,
            launch: None,
        });
    }
    if matches!(referenz, Some(Referenz::Geschoss(_))) && !matches!(tool, "ask" | "undo") {
        return Err("Welchen Raum oder welches Bauteil in diesem Geschoss meinst du?".into());
    }
    if let Some((m, wahl)) = modell {
        let ziel = if let Some(Referenz::Blatt(z)) = referenz {
            Some(z)
        } else {
            None
        };
        if !matches!(referenz, Some(Referenz::Aufnahme(..)))
            && (matches!(tool, "sill" | "request")
                || matches!(tool, "coverage" | "inspect")
                    && (ziel.is_some() || matches!(wahl, Some(Ziel::Oeffnung(..)))))
        {
            return zeichnung(m, wahl, ziel, v, &f.survey);
        }
        if ziel.is_some() && !matches!(tool, "ask" | "undo") {
            return Err("Diese Öffnung gehört zur Zeichnung. Soll ich die Brüstung im Messbuch prüfen oder einen Nachmessauftrag vorbereiten?".into());
        }
    }
    let mut q = v.clone();
    let mut single = Vec::new();
    if let Some(Referenz::Aufnahme(ix, n)) = referenz {
        if !scope.contains(ix) {
            return Err("Öffnung und Aufnahmebereich passen nicht zusammen.".into());
        }
        let w = f.survey.items.get(*ix).ok_or("Wand fehlt.")?;
        let o = w.holes.get(*n).ok_or("Öffnung fehlt.")?;
        let kind = match o.kind.as_str() {
            "Fenster" => "window",
            "Tür" => "door",
            _ => "opening",
        };
        let a = &mut q["args"];
        if !matches!(tool, "ask" | "undo") {
            if a["target"] != kind && a["target"] != "selection" && a["target"] != "opening" {
                return Err("Genannte Öffnung und Änderung passen nicht zusammen. Welches Bauteil meinst du?".into());
            }
            let lauf = (1..=w.holes.len())
                .find(|k| {
                    target(&f.survey, *ix, kind, *k)
                        .ok()
                        .is_some_and(|(x, _)| x == Some(*n))
                })
                .ok_or("Öffnung unklar.")?;
            if a["ordinal"]
                .as_u64()
                .is_some_and(|k| k != 0 && k as usize != lauf)
            {
                return Err(
                    "Kennung und Reihenfolge stimmen nicht überein. Welche Öffnung meinst du?"
                        .into(),
                );
            }
            a["target"] = json!(kind);
            a["ordinal"] = json!(lauf);
        }
        single.push(*ix);
    }
    prepare(
        f,
        p,
        if single.is_empty() { scope } else { &single },
        &q,
        last,
        selection,
    )
}

#[cfg(test)]
pub(in crate::spatial) fn fensterprobe(s: &Survey) {
    let (plan, mut stand) = crate::entwurf::atelierhaus().unwrap();
    let m = stand.modell.take().unwrap();
    let mut frage = "Ist bei f120 inzwischen eine Kontrolle da?".to_owned();
    let ziel = benannt(&mut frage, s, Some(&m)).unwrap().unwrap();
    assert_eq!(frage, "Ist bei [Fenster] inzwischen eine Kontrolle da?");
    let mut f = Fach::default();
    f.survey = s.clone();
    f.lokal = true;
    let basis = sha(&f);
    let mut v = json!({"tool":"sill","args":{"target":"window","ordinal":0}});
    let prepare =
        |v: &Value| vorbereiten(&f, &plan, &[], v, None, None, Some((&m, None)), Some(&ziel));
    let preview = prepare(&v).unwrap();
    assert!(
        matches!(preview.action,Action::Book(Ziel::Oeffnung(ref w,ref o),true) if w=="W12" && o=="F120")
    );
    assert!(preview.label.contains("900.00") && preview.label.contains("902.00"));
    assert!(preview.ticket.is_none());
    // Auch ein reiner Prüfauftrag zeigt das richtige Messpaar. Er trägt
    // nichts in das Formular ein und gibt kein Fenster frei.
    let mut pruefen = v.clone();
    pruefen["tool"] = json!("inspect");
    let pruefen = prepare(&pruefen).unwrap();
    assert!(
        matches!(pruefen.action,Action::Book(Ziel::Oeffnung(ref w,ref o),false) if w=="W12" && o=="F120")
    );
    assert!(pruefen.label.contains("900.00") && pruefen.label.contains("902.00"));
    assert!(pruefen.ticket.is_none());
    v["args"]["ordinal"] = json!(2);
    assert!(prepare(&v).is_err());
    v["args"]["ordinal"] = json!(0);
    v["tool"] = json!("request");
    v["args"]["viewpoint"] = json!("left");
    let ticket = vorbereiten(
        &f,
        &plan,
        &[],
        &v,
        None,
        None,
        Some((&m, Some(&Ziel::Oeffnung("W12".into(), "F121".into())))),
        None,
    )
    .unwrap();
    assert!(ticket.ticket.is_some() && matches!(ticket.action, Action::Book(_, false)));
    let datei = serde_json::to_value(ticket.ticket.as_ref().unwrap()).unwrap();
    assert_eq!(datei["viewpoint"], "left");
    assert_eq!(datei["schemaVersion"], "kionov.survey-retake/3");
    assert_eq!(datei["objectId"], "F121");
    assert!(vorbereiten(&f, &plan, &[], &v, None, None, Some((&m, None)), None).is_err());
    for prompt in ["F120 und F121", "Wie steht es um F1201?", "F999"] {
        assert!(benannt(&mut prompt.to_owned(), s, Some(&m)).is_err());
    }
    assert_eq!(sha(&f), basis);

    // Aus der Sichtlücke entsteht nur für das bewusst gewählte Fenster
    // ein änderbarer Standpunkt. Der Messlauf bleibt hier ohne Freigabe.
    let mut run = Run {
        consent: true,
        ..Default::default()
    };
    run.groups.push(json!({"size":9,"cameras":{
        "1":{"view":"a","sha":"photo"},"2":{"view":"b","sha":"video"}
    }}));
    run.files = vec![
        json!({"sha":"photo","observations":[{"view":"a","viewSize":[640,480]}]}),
        json!({"sha":"video","observations":[{"view":"b","viewSize":[640,480],"pts":5}]}),
    ];
    let mut obs = json!({"issues":["foreground"],"rect":[1.,0.8,1.,1.4],
    "images":[{"group":0,"sight":{"foreground":{"points":4,"lower":{
        "rays":8,"points":4,"indices":[0,1,3],"views":[
            {"view":"a","observations":4,"angleDeg":9.},
            {"view":"b","pts":5,"observations":4,"angleDeg":25.}
        ]}}}}]});
    let mut wand = Item {
        kind: "Wand".into(),
        id: "W".into(),
        run: "lauf".into(),
        ..Default::default()
    };
    wand.source.quality = json!({"unresolved":[obs]});
    wand.proof
        .decisions
        .push(json!({"observation":obs,"opening":true}));
    wand.holes.push(Hole {
        kind: "Fenster".into(),
        id: format!("W/R{}", &sha(&obs)[..12]),
        rect: [1., 0.8, 0., 0.],
        sill: Some(Default::default()),
        ..Default::default()
    });
    let auftrag = |w: &Item, r: &Run| w.mobile_sill(0, &f.survey.mobil, Some(r), &plan).unwrap();
    let mut links = auftrag(&wand, &run);
    assert!(links.hinweis().unwrap().contains("von links"));
    let daten = serde_json::to_value(&links).unwrap();
    assert_eq!(daten["viewpoint"], "left");
    assert!(daten.get("hinweis").is_none());
    assert_eq!(
        links.schreiben(std::path::Path::new(""), None).unwrap_err(),
        "Messlauf unvollständig"
    );
    links.vorschlag("right").unwrap();
    let rechts = serde_json::to_value(links).unwrap();
    assert_eq!(rechts["viewpoint"], "right");
    assert_eq!(daten["taskId"], rechts["taskId"]);
    obs["images"][0]["sight"]["foreground"]["lower"]["views"][0]["angleDeg"] = json!(-9.);
    assert!(auftrag::Blick::aus(&obs).is_none());
    wand.holes[0].rect[0] += 0.5;
    assert!(auftrag(&wand, &run).hinweis().is_none());
    wand.holes[0].rect[0] = 1.;
    run.files[1]["observations"][0]["pts"] = json!(6);
    assert!(auftrag(&wand, &run).hinweis().is_none());
}

#[cfg(test)]
pub(in crate::spatial) fn geschossprobe(f: &Fach, p: &Plan, id: &str) {
    let unbekannt = benannt(
        &mut "Im Obergeschoss alles prüfen".to_owned(),
        &f.survey,
        None,
    )
    .unwrap();
    assert!(unbekannt.is_none());
    // Das Modell kann auch die allgemeine Rekonstruktion oder Prüfung
    // benennen. Ohne eindeutige Etage darf daraus kein globaler Lauf werden.
    for (anliegen,tool) in [
        ("Rekonstruiere das gesamte Erdgeschoss und zeige mir alle Stellen, an denen ich nachmessen muss.","reconstruct"),
        ("Ricostruisci il piano terra.","storey"),
        ("What checks are missing on the ground floor?","coverage"),
        ("Was fehlt beim Erdgeschoss?","inspect"),
    ]{
        let v=json!({"tool":tool,"args":{"target":"level","ordinal":0}});
        let mut prompt=anliegen.to_owned();
        let r=benannt(&mut prompt,&f.survey,None).unwrap();
        assert_eq!(r,Some(Referenz::Geschoss(id.to_string())));
        assert!(prompt.contains("[Geschoss]"));
        let a=vorbereiten(f,p,&[],&v,None,None,None,r.as_ref()).unwrap();
        assert!(matches!(a.action,Action::Storey(ref n) if n==id));
        assert!(a.launch.is_none() && a.ticket.is_none());
        assert!(a.label.contains("Flur") && a.label.contains("Aufnahme fehlt."));
        assert!(vorbereiten(f, p, &[], &v, None, None, None, unbekannt.as_ref()).is_err());
    }
}

#[cfg(test)]
pub(in crate::spatial) fn geschoss_mehrdeutig(s: &Survey) -> bool {
    benannt(&mut "Bitte das Erdgeschoss auswerten.".into(), s, None).is_err()
}
