//! Lokale Prüfung der Änderungswünsche. Nur bekannte Felder an genau
//! identifizierten Bauteilen sind schreibbar. Ein Fehler verwirft den Schritt.
use super::*;
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Lauf {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aufrufe: Vec<agentenlauf::Aufruf>,
    pub id: String,
    pub auftrag: String,
    pub antwort: String,
    pub internet: bool,
    #[serde(default)]
    pub quellen: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bilder: Vec<usize>,
    #[serde(default)]
    pub ansichten: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ueberlagerungen: Vec<String>,
    #[serde(default)]
    pub suche: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Umbau {
    name: Option<String>,
    hauptteil: Option<String>,
    ebenen: Option<Vec<Ebene>>,
    umhaengen: Option<Vec<usize>>,
    treppen: Option<Vec<Treppe>>,
    teilgeschosse: Option<Vec<Teilgeschoss>>,
    decke: Option<f64>,
    daecher: Option<Vec<Dach>>,
    flaechen: Option<Vec<Flaeche>>,
    raeume: Option<Vec<Raum>>,
    raumarten: std::collections::BTreeMap<String, Vec<usize>>,
    ausbau: Option<ausbau::Ausbau>,
    details_aendern: Vec<Detailkorrektur>,
    details_neu: Vec<ausbau::Detail>,
    dachdetails: Vec<usize>,
    blick: Option<Punkt>,
    lage: Option<lage::Lage>,
    einpassen: Option<einpassung::Einpassung>,
    aendern: Vec<Aenderung>,
    oeffnungen_neu: Vec<Ergaenzung>,
    gruppen_neu: Vec<ausbau::Gruppe>,
    oeffnungsarten: Vec<Artvorschlag>,
    fenster: Vec<fenster::Vorschlag>,
    sichtluecken: Option<Vec<sichtluecken::Vorschlag>>,
    ausladung: Option<balkon::Vorschlag>,
    sonnenschutz: Option<Vec<Schutzgruppe>>,
    zurueckstellen: Option<alternative::Vorschlag>,
    staffeln: Vec<staffel::Auswahl>,
    wandfugen: Vec<fuge::Fuge>,
    anbau: Option<anbau::Anbau>,
    umsetzen: Vec<zuordnung::Wechsel>,
    hinweise: Vec<String>,
    bildbezuege: Option<Vec<bildbezug::Bildbezug>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Schutzgruppe {
    details: Vec<usize>,
    art: String,
    beleg: String,
    bilder: Vec<usize>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ergaenzung {
    wand: String,
    oeffnung: Oeffnung,
}

/// Nachaufnahme an bestehenden Wänden, ohne die restliche Liste zu
/// ersetzen. Jede neue Öffnung erhält einen eigenen konkreten Bildbefund.
fn ergaenzen(
    m: &mut Modell,
    neue: Vec<Ergaenzung>,
    gruppen: Vec<ausbau::Gruppe>,
) -> Result<(), String> {
    if neue.is_empty() && gruppen.is_empty() {
        return Ok(());
    }
    if neue.len() > 512 || gruppen.len() > 512 {
        return Err("Die Nachaufnahme auf einen kleineren Abschnitt begrenzen.".into());
    }
    let mut neu = BTreeSet::new();
    for mut n in neue {
        let w = m
            .waende
            .iter_mut()
            .find(|w| w.id == n.wand && !w.fixiert)
            .ok_or_else(|| format!("{} · Die Wand fehlt oder ist fixiert.", n.wand))?;
        let o = &mut n.oeffnung;
        if o.quelle.trim().is_empty()
            || o.quelle.len() > 4000
            || o.plan_als_tuer
            || o.id.starts_with('@')
            || matches!(
                o.id.as_str(),
                "*" | "Fenster" | "Tür" | "Tor" | "Wand" | "Öffnung"
            )
        {
            return Err(format!(
                "{} · Eindeutige Kennung und Bildbefund ohne manuelle PLAN-Zuordnung angeben.",
                o.id
            ));
        }
        neu.insert(o.id.clone());
        if o.offen.iter().all(|s| s.trim().is_empty()) {
            o.offen
                .push("Nachaufnahme · Lage, Typ und Öffnungsmaße vor Ort prüfen.".into());
        }
        w.oeffnungen.push(n.oeffnung);
    }
    if gruppen
        .iter()
        .any(|g| g.quelle.trim().is_empty() || g.ids.iter().any(|id| !neu.contains(id)))
    {
        return Err("Neue Gruppen der Nachaufnahme mit Beleg und ausschließlich für die neu ergänzten Öffnungen angeben.".into());
    }
    if !gruppen.is_empty() {
        m.ausbau
            .get_or_insert_with(Default::default)
            .gruppen
            .extend(gruppen);
    }
    Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Artvorschlag {
    id: String,
    vorher: String,
    art: String,
    quelle: String,
}

/// Eine Klassifizierung lässt alle Geometriemaße und alte Belege stehen.
/// Die Zuordnung gilt nur für den tatsächlich vorgelegten Ausgangsstand.
fn arten(m: &mut Modell, liste: Vec<Artvorschlag>) -> Result<(), String> {
    if liste.is_empty() {
        return Ok(());
    }
    let mut neu = std::collections::BTreeMap::new();
    for a in liste {
        if a.quelle.trim().is_empty()
            || a.quelle.len() > 4096
            || a.vorher == a.art
            || !matches!(a.art.as_str(), "Tor" | "Fenster" | "Tür" | "Öffnung")
        {
            return Err(format!(
                "{} · Geänderte Öffnungsart und konkreten Bildbefund angeben.",
                a.id
            ));
        }
        if neu.insert(a.id.clone(), a).is_some() {
            return Err("Öffnungsart mehrfach zugeordnet.".into());
        }
    }
    for w in &mut m.waende {
        for o in &mut w.oeffnungen {
            let Some(a) = neu.remove(&o.id) else { continue };
            if w.fixiert || a.vorher != o.art || o.anschlag.is_some() || o.plan_als_tuer {
                return Err(format!(
                    "{} · Bisherige Art, Fixierung, Anschlag oder manuelle PLAN-Zuordnung prüfen.",
                    o.id
                ));
            }
            if !o.quelle.is_empty() {
                o.quelle.push_str(" · ");
            }
            o.quelle
                .push_str(&format!("{} → {} · {}", o.art, a.art, a.quelle.trim()));
            o.art = a.art;
        }
    }
    if let Some(id) = neu.keys().next() {
        return Err(format!("Öffnung {id} nicht gefunden."));
    }
    Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Detailkorrektur {
    index: usize,
    name: String,
    wert: serde_json::Map<String, Value>,
    quelle: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Aenderung {
    ids: Vec<String>,
    wert: serde_json::Map<String, Value>,
    beleg: String,
    #[serde(default)]
    annahme: bool,
}

fn aendere<T: Serialize + serde::de::DeserializeOwned>(
    t: &mut T,
    a: &Aenderung,
    id: &str,
) -> Result<(), String> {
    let mut v = serde_json::to_value(&*t).map_err(|e| e.to_string())?;
    for (feld, wert) in &a.wert {
        if !matches!(
            feld.as_str(),
            "dicke"
                | "hoehe"
                | "ebene"
                | "a"
                | "b"
                | "art"
                | "ab"
                | "breite"
                | "bruestung"
                | "anschlag"
                | "oeffnungen"
        ) {
            return Err(format!("{id} · {feld} ist kein änderbares Bauteilfeld."));
        }
        v[feld] = wert.clone();
    }
    let zusatz = if a.annahme {
        format!("Annahme · {}", a.beleg)
    } else {
        a.beleg.clone()
    };
    if a.annahme {
        if let Some(o) = v["offen"].as_array_mut() {
            o.push(Value::String(zusatz.clone()));
        }
    }
    let s = v["quelle"].as_str().unwrap_or_default();
    v["quelle"] = Value::String(if s.is_empty() {
        zusatz
    } else {
        format!("{s} · {zusatz}")
    });
    *t = serde_json::from_value(v).map_err(|e| format!("{id} · {e}"))?;
    Ok(())
}
pub(super) fn umbau(m: &mut Modell, v: &Value) -> Result<(), String> {
    let t: Umbau = serde_json::from_value(v.clone()).map_err(|e| format!("Umbau · {e}"))?;
    if let Some(k) = t.ausladung {
        if v.as_object()
            .unwrap()
            .keys()
            .any(|s| !matches!(s.as_str(), "ausladung" | "hinweise"))
        {
            return Err("Eine Balkonreihe in einem eigenen Vorschlag korrigieren.".into());
        }
        *m = m.balkon_vorschlag(&k, false)?;
        m.hinweise.extend(t.hinweise);
        return Ok(());
    }
    if let Some(auftraege) = t.sichtluecken {
        if v.as_object()
            .unwrap()
            .keys()
            .any(|k| !matches!(k.as_str(), "sichtluecken" | "hinweise"))
        {
            return Err("Nachaufnahmen getrennt von Änderungen der Geometrie vorschlagen.".into());
        }
        m.nachaufnahme(auftraege, false)?;
        m.hinweise.extend(t.hinweise);
        return Ok(());
    }
    if let Some(gruppen) = t.sonnenschutz {
        if gruppen.is_empty()
            || v.as_object()
                .unwrap()
                .keys()
                .any(|k| !matches!(k.as_str(), "sonnenschutz" | "hinweise"))
        {
            return Err("Beweglichen Sonnenschutz in einem eigenen Vorschlag kennzeichnen.".into());
        }
        let a = m.ausbau.as_mut().ok_or("Darstellungsdetails fehlen.")?;
        let mut belegt = BTreeSet::new();
        for g in gruppen {
            if g.details.is_empty() || g.bilder.is_empty() || g.beleg.trim().is_empty() {
                return Err("Sonnenschutz erfordert Detailindizes und einen Bildbeleg.".into());
            }
            for i in g.details {
                let d = a
                    .details
                    .get_mut(i)
                    .ok_or_else(|| format!("Detail {i} fehlt."))?;
                if !belegt.insert(i) || d.verdeckt || d.dach {
                    return Err(format!("Detail {i} · Nur eindeutige sichtbare bewegliche Teile kennzeichnen. Dachdetails bleiben fest."));
                }
                d.sonnenschutz = Some(ausbau::Sonnenschutz {
                    art: g.art.clone(),
                    beleg: g.beleg.clone(),
                    bilder: g.bilder.clone(),
                });
            }
        }
        m.hinweise.extend(t.hinweise);
        return Ok(());
    }
    if !t.fenster.is_empty() {
        if v.as_object().unwrap().keys().any(|k| {
            !matches!(
                k.as_str(),
                "fenster" | "details_aendern" | "details_neu" | "hinweise"
            )
        }) {
            return Err(
                "Fensterbefunde nur mit zugehörigen Darstellungsdetails und Hinweisen verbinden."
                    .into(),
            );
        }
        *m = m.fenster_aendern(&t.fenster, false)?;
    }
    if let Some(alt) = t.zurueckstellen {
        if v.as_object()
            .unwrap()
            .keys()
            .any(|k| !matches!(k.as_str(), "zurueckstellen" | "hinweise"))
        {
            return Err(
                "Konkurrierende Öffnungen getrennt von anderen Änderungen zurückstellen.".into(),
            );
        }
        m.zurueckstellen(alt)?;
        m.hinweise.extend(t.hinweise);
        return Ok(());
    }
    if !t.wandfugen.is_empty() {
        if v.as_object()
            .unwrap()
            .keys()
            .any(|k| !matches!(k.as_str(), "wandfugen" | "hinweise"))
        {
            return Err("Den Wandanschluss getrennt von anderen Umbauten belegen.".into());
        }
        m.verbinden(t.wandfugen)?;
        m.hinweise.extend(t.hinweise);
        return Ok(());
    }
    if let Some(name) = &t.hauptteil {
        if name.trim().is_empty() || t.hinweise.iter().all(|s| s.trim().is_empty()) {
            return Err(
                "Die Bezeichnung des Bezugsteils mit einer nachvollziehbaren Zuordnung belegen."
                    .into(),
            );
        }
        m.hauptteil = name.trim().to_owned();
    }
    if !t.oeffnungen_neu.is_empty() || !t.gruppen_neu.is_empty() {
        if v.as_object().unwrap().keys().any(|f| {
            !matches!(
                f.as_str(),
                "oeffnungen_neu" | "gruppen_neu" | "details_neu" | "details_aendern" | "hinweise"
            )
        }) {
            return Err("Neue Öffnungen getrennt von anderen Umbauten vorschlagen.".into());
        }
        ergaenzen(m, t.oeffnungen_neu, t.gruppen_neu)?;
    }
    if !t.umsetzen.is_empty() {
        if v.as_object().unwrap().keys().any(|k| {
            !matches!(
                k.as_str(),
                "umsetzen"
                    | "aendern"
                    | "details_aendern"
                    | "details_neu"
                    | "hinweise"
                    | "dachdetails"
            )
        }) || t.aendern.iter().any(|a| {
            a.wert
                .keys()
                .any(|k| !matches!(k.as_str(), "hoehe" | "ab" | "bruestung" | "breite"))
                || a.ids.iter().any(|id| {
                    t.umsetzen
                        .iter()
                        .any(|w| &w.id == id || w.doppelt_mit.as_ref() == Some(id))
                        || m.waende.iter().any(|w| &w.id == id)
                })
        }) {
            return Err("Beim Wechsel der Öffnungswand nur begleitende Detailkorrekturen und die Maße anderer Öffnungen ändern.".into());
        }
        zuordnung::vorbereiten(m, t.umsetzen)?;
    }
    if let Some(anbau) = t.anbau {
        if v.as_object()
            .unwrap()
            .keys()
            .any(|k| !matches!(k.as_str(), "anbau" | "hinweise"))
        {
            return Err(
                "Einen weiteren Gebäudeumriss nur mit den zugehörigen Hinweisen hinzufügen.".into(),
            );
        }
        anbau.ergaenzen(m)?;
        m.hinweise.extend(t.hinweise);
        return Ok(());
    }
    if !t.staffeln.is_empty() {
        if v.as_object()
            .unwrap()
            .keys()
            .any(|k| !matches!(k.as_str(), "staffeln" | "hinweise" | "oeffnungsarten"))
        {
            return Err("Für einen Höhenversatz zuerst nur Gebäudeteile und ihre Zuordnung angeben. Andere Formänderungen im nächsten Schritt ausführen.".into());
        }
        let mut gesehen = BTreeSet::new();
        for g in &t.staffeln {
            let n = &g.stufe.name;
            if !gesehen.insert(n) {
                return Err("Gebäudeteil mehrfach zugeordnet.".into());
            }
            if let Some(q) = m.staffeln.iter().find(|q| q.name == *n) {
                if q.eigenstaendig()
                    && (q.gebaeude != g.stufe.gebaeude || q.platten != g.stufe.platten)
                {
                    return Err("Beim Korrigieren einer Höhenstaffel den vollständigen Anbau mit seiner Kartenkennung beibehalten.".into());
                }
                staffel::Auswahl::loesen(m, n)?
            } else if g.stufe.eigenstaendig() {
                return Err("Eine neue Außenkontur im Werkzeug für den Anbau anlegen.".into());
            }
        }
        for g in &t.staffeln {
            g.binden(m)?
        }
        arten(m, t.oeffnungsarten)?;
        m.hinweise.extend(t.hinweise);
        return Ok(());
    }
    if !t.oeffnungsarten.is_empty() {
        if v.as_object()
            .unwrap()
            .keys()
            .any(|k| !matches!(k.as_str(), "oeffnungsarten" | "hinweise" | "hauptteil"))
        {
            return Err(
                "Die Klassifizierung der Öffnungen separat von anderen Änderungen ausführen."
                    .into(),
            );
        }
        arten(m, t.oeffnungsarten)?;
        m.hinweise.extend(t.hinweise);
        return Ok(());
    }
    if let Some(e) = t.einpassen {
        e.anwenden(m)?;
    }
    if let Some(ref index) = t.umhaengen {
        if !m.staffeln.is_empty() {
            return Err("Vor dem Umhängen der Geschosse die zugehörigen Höhenstaffeln im Aufmaß prüfen und lösen.".into());
        }
        let ebenen = t
            .ebenen
            .as_ref()
            .ok_or("Bitte die neuen Zielebenen mitgeben.")?;
        if index.len() != m.ebenen.len() || index.iter().any(|i| *i >= ebenen.len()) {
            return Err("Für jede bisherige Ebene genau eine gültige Zielebene angeben.".into());
        }
        for w in &mut m.waende {
            w.ebene = index[w.ebene];
        }
        for r in &mut m.raeume {
            r.ebene = index[r.ebene];
        }
        for f in &mut m.flaechen {
            f.ebene = index[f.ebene];
        }
        for d in &mut m.teilgeschosse {
            d.ebene = index[d.ebene];
        }
        for b in &mut m.bildbezuege {
            b.ebene = index[b.ebene];
        }
        if let Some(a) = &mut m.ausbau {
            for d in &mut a.details {
                if let Some(k) = d.ebene {
                    d.ebene = Some(index[k]);
                }
            }
        }
        if t.treppen.is_none() {
            for s in &mut m.treppen {
                if index[s.ebene] + 1 != index[s.ebene + 1] {
                    return Err("Treppen nach der Änderung der Ebenen neu zuordnen.".into());
                }
                s.ebene = index[s.ebene];
            }
        }
    } else if t.ebenen.as_ref().is_some_and(|e| e.len() != m.ebenen.len()) {
        return Err("Geänderte Ebenenzahl benötigt eine Zuordnung der alten Ebenen.".into());
    }
    if let Some(x) = t.name {
        m.name = x;
    }
    if let Some(x) = t.ebenen {
        m.ebenen = x;
        if t.teilgeschosse.is_none() {
            m.teilplatten_nachfuehren();
        }
    }
    if let Some(x) = t.treppen {
        m.treppen = x;
    }
    if let Some(x) = t.teilgeschosse {
        m.teilgeschosse = x;
    }
    if let Some(x) = t.decke {
        m.decke = Some(x);
    }
    if let Some(x) = t.daecher {
        m.daecher = x;
    }
    if let Some(x) = t.flaechen {
        m.flaechen = x;
    }
    if let Some(x) = t.raeume {
        m.raeume = x;
    }
    let mut schon = BTreeSet::new();
    for (typ, ids) in t.raumarten {
        for id in ids {
            if !schon.insert(id) {
                return Err("Mehrdeutige Zuordnung der Beschriftung.".into());
            }
            m.raeume
                .get_mut(id)
                .ok_or("Beschriftung nicht gefunden.")?
                .art = typ.clone();
        }
    }
    if let Some(x) = t.ausbau {
        m.ausbau = Some(x);
    }
    if !t.details_aendern.is_empty()
        || !t.details_neu.is_empty()
        || !t.dachdetails.is_empty()
        || t.blick.is_some()
    {
        let a = m.ausbau.get_or_insert_with(Default::default);
        let mut bearbeitet = BTreeSet::new();
        for k in t.details_aendern {
            let d = a
                .details
                .get_mut(k.index)
                .ok_or("Darstellungsdetail nicht gefunden.")?;
            if !bearbeitet.insert(k.index)
                || d.name != k.name
                || k.quelle.trim().is_empty()
                || k.wert.is_empty()
            {
                return Err(format!(
                    "Detail {} · Kennung, Name, Beleg oder Änderungswerte prüfen.",
                    k.index
                ));
            }
            let mut j = serde_json::to_value(&*d).map_err(|e| e.to_string())?;
            for (feld, wert) in k.wert {
                j[feld] = wert;
            }
            j["quelle"] = Value::String(k.quelle);
            *d = serde_json::from_value(j).map_err(|e| format!("Detail {} · {e}", k.index))?;
        }
        a.details.extend(t.details_neu);
        for ix in t.dachdetails {
            a.details
                .get_mut(ix)
                .ok_or("Dachdetail nicht gefunden.")?
                .dach = true;
        }
        if t.blick.is_some() {
            a.blick = t.blick;
        }
    }
    if let Some(x) = t.lage {
        m.lage = Some(x);
    }
    if let Some(x) = t.bildbezuege {
        m.bildbezuege = x;
    }
    m.hinweise.extend(t.hinweise);
    let mut n = 0;
    for a in &t.aendern {
        n += a.ids.len();
        if n > 30000 || a.ids.is_empty() || a.beleg.trim().is_empty() || a.wert.is_empty() {
            return Err("Jede Bauteiländerung braucht IDs, Werte und einen Beleg.".into());
        }
        let mut gesehen = BTreeSet::new();
        for id in &a.ids {
            if !gesehen.insert(id) {
                return Err(format!("Doppelte Zuordnung in der Gruppe · {id}"));
            }
            if let Some(w) = m.waende.iter_mut().find(|w| &w.id == id) {
                aendere(w, a, id)?;
            } else if let Some(o) = m
                .waende
                .iter_mut()
                .flat_map(|w| &mut w.oeffnungen)
                .find(|o| &o.id == id)
            {
                aendere(o, a, id)?;
            } else {
                return Err(format!("Kein Bauteil mit der Kennung {id}."));
            }
        }
    }
    m.vorschlagskonturen();
    Ok(())
}
