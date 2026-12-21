//! Grenzen zwischen der lokalen Akte, dem Modellkontext und einem Werkzeugergebnis.
use super::*;
use std::collections::BTreeMap;

const PRIVAT: [&str; 3] = ["messbuch", "bezugspaare", "messimporte"];

/// Schon vor dem Rendern und Serialisieren bleibt der private Teil draußen.
pub(super) fn uebertragung(m: &Modell) -> Modell {
    let mut kopie = m.clone();
    kopie.messbuch = Default::default();
    kopie.bezugspaare = Default::default();
    kopie.messimporte = Default::default();
    kopie
}

/// Auch zurückgewiesene Werkzeugargumente können als Korrektur wieder auftauchen.
pub(super) fn ohne_messdaten(v: &mut Value) {
    match v {
        Value::Object(obj) => {
            for feld in PRIVAT {
                obj.remove(feld);
            }
            obj.values_mut().for_each(ohne_messdaten);
        }
        Value::Array(liste) => liste.iter_mut().for_each(ohne_messdaten),
        _ => {}
    }
}

pub(super) fn vollmodell(v: &Value, alt: &Modell) -> Result<Modell, String> {
    let mut eingabe = v.clone();
    // Ein Modell darf auch mit leerem oder ausgelassenem Feld keine Akte ersetzen.
    if let Some(obj) = eingabe.as_object_mut() {
        for feld in PRIVAT {
            obj.remove(feld);
        }
    }
    let mut neu: Modell =
        serde_json::from_value(eingabe).map_err(|e| format!("Modellstruktur · {e}"))?;
    neu.messbuch.clone_from(&alt.messbuch);
    neu.bezugspaare.clone_from(&alt.bezugspaare);
    neu.messimporte.clone_from(&alt.messimporte);
    Ok(neu)
}

fn erhalte(quelle: &str, offen: &[String], q: &mut String, punkte: &mut Vec<String>) {
    // „Bild #12“ ersetzt niemals den früheren Beleg „Bild #1“.
    let erhalten = q
        .strip_prefix(quelle)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(" · "));
    if !quelle.is_empty() && !erhalten {
        *q = if q.trim().is_empty() {
            quelle.to_owned()
        } else {
            format!("{quelle} · {q}")
        };
    }
    for hinweis in offen {
        if !punkte.contains(hinweis) {
            punkte.push(hinweis.clone());
        }
    }
}

/// Bei Wandersatz und Vollmodell sind nicht noch einmal geschriebene Belege
/// kein Widerruf. Beim Umhängen folgt der Nachweis der stabilen Öffnungs-ID.
pub(super) fn belege(alt: &Modell, neu: &mut Modell) -> Result<(), String> {
    let waende: BTreeMap<_, _> = alt.waende.iter().map(|w| (&w.id, w)).collect();
    let felder: BTreeMap<_, _> = alt
        .waende
        .iter()
        .flat_map(|w| &w.oeffnungen)
        .map(|o| (&o.id, o))
        .collect();
    for w in &mut neu.waende {
        if w.fixiert && waende.get(&w.id).is_none_or(|a| !a.fixiert) {
            return Err(format!(
                "{} · Eine Wand nur in den Eigenschaften von Hand fixieren.",
                w.id
            ));
        }
        if felder.contains_key(&w.id) {
            return Err(format!("{} · Die Kennung gehört zu einer Öffnung.", w.id));
        }
        if let Some(v) = waende.get(&w.id) {
            erhalte(&v.quelle, &v.offen, &mut w.quelle, &mut w.offen);
        }
        for o in &mut w.oeffnungen {
            if waende.contains_key(&o.id) {
                return Err(format!("{} · Die Kennung gehört zu einer Wand.", o.id));
            }
            if let Some(v) = felder.get(&o.id) {
                erhalte(&v.quelle, &v.offen, &mut o.quelle, &mut o.offen);
            }
        }
    }
    if !neu.hinweise.starts_with(&alt.hinweise) {
        let zusatz = std::mem::replace(&mut neu.hinweise, alt.hinweise.clone());
        let bekannt: BTreeSet<_> = alt.hinweise.iter().collect();
        neu.hinweise
            .extend(zusatz.into_iter().filter(|h| !bekannt.contains(h)));
    }
    Ok(())
}

pub(super) fn bestand(alt: &Modell, neu: &Modell) -> Result<(), String> {
    if alt.id != neu.id
        || neu.messbuch != alt.messbuch
        || neu.bezugspaare != alt.bezugspaare
        || neu.messimporte != alt.messimporte
    {
        return Err(
            "Projekt, Messbuch, Bezugspaare und Messimporte müssen unverändert bleiben.".into(),
        );
    }
    if !neu.quellen.starts_with(&alt.quellen)
        || !neu.fensterbuch.starts_with(&alt.fensterbuch)
        || !neu.sichtluecken.starts_with(&alt.sichtluecken)
        || !neu.begehungen.starts_with(&alt.begehungen)
        || !neu.kameralaeufe.starts_with(&alt.kameralaeufe)
        || !neu.protokoll.starts_with(&alt.protokoll)
        || !neu.zuordnungen.starts_with(&alt.zuordnungen)
        || !neu.einpassungen.starts_with(&alt.einpassungen)
    {
        return Err("Bestehende Quellen, Prüfungen und Zuordnungen bleiben erhalten.".into());
    }
    if !alt.messbuch.leer() {
        let vorher = messbuch::Index::neu(alt);
        let nachher = messbuch::Index::neu(neu);
        let ziele: BTreeSet<_> = alt.messbuch.reihen.iter().map(|r| &r.ziel).collect();
        for z in ziele {
            let Some(v) = vorher.ergebnis(z) else {
                continue;
            };
            let jetzt = nachher.ergebnis(z);
            for (k, status) in v.status.iter().enumerate() {
                if *status == messbuch::Status::Geprueft
                    && jetzt
                        .as_ref()
                        .is_none_or(|p| p.status[k] != messbuch::Status::Geprueft)
                {
                    return Err(format!("{} · {} und der geprüfte Bezug sind geschützt. Änderungen im Messbuch kontrollieren.",
                        z.titel(), z.namen()[k]));
                }
            }
        }
    }
    let fest: BTreeSet<_> = alt
        .fensterbuch
        .iter()
        .filter(|e| e.befund == "Aufmaß")
        .flat_map(|e| &e.nachher)
        .map(|o| o.id.as_str())
        .collect();
    let waende: BTreeMap<_, _> = neu.waende.iter().map(|w| (&w.id, w)).collect();
    for w in &alt.waende {
        let ziel = waende.get(&w.id).copied();
        if w.fixiert
            && (ziel != Some(w)
                || alt.ebenen.get(w.ebene) != neu.ebenen.get(w.ebene)
                || alt.wandfuss(w) != neu.wandfuss(w)
                || alt.wandhoehe(w) != neu.wandhoehe(w))
        {
            return Err(format!(
                "Die fixierte Wand {} muss mit ihren Öffnungen erhalten bleiben.",
                w.id
            ));
        }
        for o in &w.oeffnungen {
            if !fest.contains(o.id.as_str()) && o.anschlag.is_none() {
                continue;
            }
            let paar = ziel.and_then(|n| Some((n, n.oeffnungen.iter().find(|f| f.id == o.id)?)));
            let umgesetzt = neu
                .zuordnungen
                .iter()
                .skip(alt.zuordnungen.len())
                .any(|z| !z.zusammengefasst && z.vorher.id == o.id && z.nachher == o.id);
            if o.anschlag.is_some()
                && !umgesetzt
                && paar.is_none_or(|(_, f)| f.anschlag != o.anschlag)
            {
                return Err(format!(
                    "{} · Den bestehenden Anschlag nur von Hand ändern.",
                    o.id
                ));
            }
            if fest.contains(o.id.as_str())
                && paar.is_none_or(|(n, f)| {
                    w.a != n.a
                        || w.b != n.b
                        || w.ebene != n.ebene
                        || w.staffel != n.staffel
                        || alt.wandfuss(w) != neu.wandfuss(n)
                        || (o.ab, o.breite, o.bruestung, o.hoehe, &o.art, &o.weiter_in)
                            != (f.ab, f.breite, f.bruestung, f.hoehe, &f.art, &f.weiter_in)
                })
            {
                return Err(format!("{} · Ein manuelles Aufmaß schützt die Öffnung und ihren Bezug. Abweichung vor Ort prüfen.", o.id));
            }
        }
    }
    neu.schutz_oben(alt)
}

/// Eine gezielte Nachprüfung ist enger als ein normaler neuer Zeichenauftrag.
/// Alles außer dem benannten Teil, dessen neuen Befunden und dem Laufprotokoll
/// muss gleich bleiben. Der Vergleich erfasst auch zukünftige Modellfelder.
pub(super) fn nur_ziel(alt: &Modell, neu: &Modell, id: &str) -> Result<(), String> {
    let fehler = || {
        format!("{id} · Die Nachprüfung betrifft weitere Bauteile oder entfernt Bestand. Der vorige Vorschlag bleibt erhalten. Für einen größeren Eingriff den Auftrag ändern.")
    };
    let mut probe = neu.clone();
    let mut gefunden = false;
    for w in &mut probe.waende {
        if w.id == id {
            let vorher = alt.waende.iter().find(|a| a.id == id).ok_or_else(fehler)?;
            if w.oeffnungen != vorher.oeffnungen
                || w.fixiert != vorher.fixiert
                || w.ebene != vorher.ebene
                || w.staffel != vorher.staffel
            {
                return Err(fehler());
            }
            *w = vorher.clone();
            gefunden = true;
        } else if let Some(o) = w.oeffnungen.iter_mut().find(|o| o.id == id) {
            let vorher = alt
                .waende
                .iter()
                .find(|a| a.id == w.id)
                .and_then(|a| a.oeffnungen.iter().find(|o| o.id == id))
                .ok_or_else(fehler)?;
            *o = vorher.clone();
            gefunden = true;
        }
    }
    if !gefunden
        || !neu.hinweise.starts_with(&alt.hinweise)
        || neu
            .fensterbuch
            .iter()
            .skip(alt.fensterbuch.len())
            .any(|p| p.vorher.id != id || p.nachher.len() != 1 || !p.enthaelt(id))
        || neu
            .sichtluecken
            .iter()
            .skip(alt.sichtluecken.len())
            .any(|p| p.wand != id)
    {
        return Err(fehler());
    }
    // Ein einzelner Fensterbefund darf genau seine Darstellungsgruppe ergänzen.
    if probe.ausbau != alt.ausbau {
        let mut ausbau = alt.ausbau.clone().unwrap_or_default();
        for p in neu.fensterbuch.iter().skip(alt.fensterbuch.len()) {
            ausbau.gruppen.extend(p.stil.iter().cloned());
        }
        if probe.ausbau.as_ref() != Some(&ausbau) {
            return Err(fehler());
        }
        probe.ausbau.clone_from(&alt.ausbau);
    }
    probe.hinweise.truncate(alt.hinweise.len());
    probe.fensterbuch.truncate(alt.fensterbuch.len());
    probe.sichtluecken.truncate(alt.sichtluecken.len());
    probe.protokoll.truncate(alt.protokoll.len());
    probe.kameralaeufe.truncate(alt.kameralaeufe.len());
    probe.quellen.truncate(alt.quellen.len());
    probe.lauf.clone_from(&alt.lauf);
    probe.herkunft.clone_from(&alt.herkunft);
    if probe != *alt {
        return Err(fehler());
    }
    Ok(())
}
