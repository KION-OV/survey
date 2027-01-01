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
        if text.get(i..j).is_some_and(|s| s.eq_ignore_ascii_case(id))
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
    Ok(ziele.pop())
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
    let label = format!(
        "{} · Station {:.3} m ab Wandanfang · Brüstung {}",
        ziel.titel(),
        station,
        status.status[1].text()
    );
    let auftrag=match messung{
        Ok(task)=>task,
        Err(e)=>return Ok(Preview{action:Action::Book(ziel,false),label:format!("{label}. {e} Im Messbuch die Brüstung vor Ort messen und unabhängig kontrollieren."),launch:None,ticket:None})
    };
    let (laden,ticket,extra)=match s.mobilwerte(&auftrag)?{
        Some((_,_,spur)) if status.reihe.and_then(|r|r.mobil.as_ref())==Some(&spur) && status.status[1]==Status::Geprueft=>
            (false,None,"Dieses Messpaar ist bereits geprüft. Im Messbuch anzeigen.".into()),
        Some((b,w,_))=>{
            let a=w.messung.ok_or("Messung fehlt.")?*1000.;
            let c=w.kontrolle.ok_or("Kontrolle fehlt.")?*1000.;
            let laden=v["tool"]=="sill";
            (laden,None,format!("{} · {a:.2} mm ({}) · Kontrolle {c:.2} mm ({}) · Δ {:+.2} mm. {}",s.mobilort(),b.quelle,b.kontrolle,a-c,if laden{"Nur die Brüstung im Messbuch vorlegen. Prüfgrenze kontrollieren und Änderung dort bestätigen."}else{"Beide Beobachtungen liegen vor. Im Messbuch prüfen."}))
        }
        None=>(false,Some(auftrag),"Ab Fertigfußboden bis zur Unterkante messen. Eine zweite Beobachtung mit eigenem Beleg erfassen.".into())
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
    let tool = v["tool"].as_str().unwrap_or("");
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
    v["args"]["ordinal"] = json!(2);
    assert!(prepare(&v).is_err());
    v["args"]["ordinal"] = json!(0);
    v["tool"] = json!("request");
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
    assert!(vorbereiten(&f, &plan, &[], &v, None, None, Some((&m, None)), None).is_err());
    for prompt in ["F120 und F121", "Wie steht es um F1201?", "F999"] {
        assert!(benannt(&mut prompt.to_owned(), s, Some(&m)).is_err());
    }
    assert_eq!(sha(&f), basis);
}
