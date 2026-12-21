//! Neue native PLAN-Zeichnung als ausdrücklich unbestätigte Studie.
//! Keine Änderung von .kplan, kein Austausch von Bestandskennungen, keine Freigabe.
use super::*;
mod paket;
pub use paket::paket_speichern;
use serde_json::{json, Value};
use std::path::Path;
// PLAN beschränkt den Firstwinkel auf 0..180°. Die umgekehrte Normale
// verlangt den komplementären Firstanteil, sonst kippt das Dach.
fn first(winkel: f64, anteil: f64) -> f64 {
    if winkel.rem_euclid(360.) >= 180. {
        1. - anteil
    } else {
        anteil
    }
}
fn punkt([x, y]: Punkt) -> Value {
    json!({"x":x,"y":y})
}
fn ring(r: &[Punkt]) -> Vec<Value> {
    r.iter().copied().map(punkt).collect()
}
fn datum() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86400;
    let mut tag = days;
    let mut jahr = 1970;
    let schalt = |y| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    while tag >= 365 + u64::from(schalt(jahr)) {
        tag -= 365 + u64::from(schalt(jahr));
        jahr += 1;
    }
    let mut monat = 1;
    for tage in [
        31,
        28 + u64::from(schalt(jahr)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if tag < tage {
            break;
        }
        tag -= tage;
        monat += 1;
    }
    format!("{jahr:04}-{monat:02}-{:02}", tag + 1)
}
fn platte(e: &Ebene) -> Result<Value, String> {
    let a = e
        .aufbau
        .as_ref()
        .ok_or_else(|| format!("{} · Plattenaufbau fehlt.", e.name))?;
    let ok = |x: f64, l: f64, h: f64| x >= l - 1e-8 && x <= h + 1e-8;
    if !ok(a.roh, 0.12, 0.35)
        || !ok(a.belag, 0.005, 0.035)
        || !ok(a.estrich, 0.035, 0.1)
        || !ok(a.aufbau - a.belag - a.estrich, 0.01, 0.1)
    {
        return Err(format!("{} · PLAN benötigt Rohdecke 120–350, Belag 5–35, Estrich 35–100 und Restaufbau 10–100 mm.",e.name));
    }
    if !(3..=256).contains(&e.kontur.len()) {
        return Err(format!(
            "{} · Geschossumriss mit 3 bis 256 Ecken erforderlich.",
            e.name
        ));
    }
    Ok(
        json!({"outline":ring(&e.kontur),"slab":a.roh,"finish":a.aufbau,"top":a.belag,"screed":a.estrich}),
    )
}
pub fn zeichnung(m: &Modell) -> Result<Value, String> {
    m.pruefen()?;
    if m.einheit != "m" {
        return Err("Maßstab offen. Zuerst eine Referenzstrecke mit Messbeleg angeben.".into());
    }
    if m.waende.is_empty() {
        return Err("Keine Wände vorhanden.".into());
    }
    if let Some(o) = m
        .waende
        .iter()
        .flat_map(|w| &w.oeffnungen)
        .find(|o| !o.weiter_in.is_empty())
    {
        return Err(format!("{} · Die Öffnung reicht in Wand {}. Der PLAN-Entwurf benötigt eine einzelne durchgehende Trägerwand und einen geprüften Deckenanschluss. In SURVEY bleibt die Öffnung ungeteilt.",o.id,o.weiter_in));
    }
    if !m.staffeln.is_empty() {
        return Err("Mehrere Fußbodenhöhen je Geschoss. Eine gemeinsame PLAN-Zeichnung würde die Wände auf dieselbe Höhe setzen. Die Gebäudeteile getrennt übergeben.".into());
    }
    if let Some(hinweis) = super::bericht::treppen(m).first() {
        return Err(hinweis.clone());
    }
    let mut geschosse = vec![Vec::<Value>::new(); m.ebenen.len()];
    let haus = geschosse.len() > 1
        || m.ebenen[0].aufbau.is_some()
        || m.ebenen[0].z.is_some_and(|z| z != 0.);
    let mut next = 1u32;
    for w in &m.waende {
        let d = w
            .dicke
            .ok_or_else(|| format!("{} · Wanddicke fehlt.", w.id))?;
        let h = w
            .hoehe
            .or(m.ebenen[w.ebene].hoehe)
            .ok_or_else(|| format!("{} · Wandhöhe fehlt.", w.id))?;
        if !(0.001..=20.).contains(&d)
            || !(0.001..=1000.).contains(&h)
            || w.laenge() < 0.001
            || haus && m.ebenen[w.ebene].hoehe.is_some_and(|y| h > y + 1e-7)
        {
            return Err(format!(
                "{} · Wandstärke, Länge oder Höhe außerhalb des PLAN-Bereichs.",
                w.id
            ));
        }
        let doc = &mut geschosse[w.ebene];
        let host = next;
        next += 1;
        doc.push(json!({"kind":"wall","id":host,"a":punkt(w.a),"b":punkt(w.b),"height":h,"thick":d,"sill":0,"host":0}));
        for (k, o) in w.oeffnungen.iter().enumerate() {
            let (sill, height) = o
                .bruestung
                .zip(o.hoehe)
                .ok_or_else(|| format!("{} · Brüstung oder Öffnungshöhe fehlt.", o.id))?;
            if o.art == "Tor" && !o.plan_als_tuer {
                return Err(format!("{} · Für Tore hat PLAN keinen eigenen Typ. Unter Eigenschaften kannst du die vereinfachte Zeichnung als Tür wählen.",o.id));
            }
            if !matches!(o.art.as_str(), "Fenster" | "Tür" | "Tor") {
                return Err(format!(
                    "{} · PLAN braucht die Zuordnung als Tür oder Fenster.",
                    o.id
                ));
            }
            if o.breite < 0.001
                || height < 0.001
                || sill + height > h + 1e-8
                || o.ab + o.breite > w.laenge() + 1e-8
                || w.oeffnungen[..k]
                    .iter()
                    .any(|b| b.ab < o.ab + o.breite - 1e-8 && o.ab < b.ab + b.breite - 1e-8)
            {
                return Err(format!(
                    "{} · PLAN benötigt eine eindeutige Öffnung innerhalb der Wand.",
                    o.id
                ));
            }
            let a = w.punkt(o.ab);
            let b = w.punkt(o.ab + o.breite);
            let anschlag = o.anschlag.unwrap_or_default();
            let (a, b) = if anschlag.band_b { (b, a) } else { (a, b) };
            let mut item = json!({"kind":if o.art=="Fenster"{"window"}else{"door"},"id":next,"host":host,"a":punkt(a),"b":punkt(b),"sill":sill,"height":height,"thick":d});
            if anschlag.umgekehrt {
                item["back_swing"] = json!(true);
            }
            doc.push(item);
            next += 1;
        }
    }
    if geschosse.iter().any(|g| g.len() > 20000) {
        return Err("Zu viele Objekte in einem PLAN-Geschoss.".into());
    }
    let mut book = json!({"meta":{"project":format!("{} · Studie",m.name.trim().chars().filter(|c|!c.is_control()).take(44).collect::<String>()),"uid":m.id,"author":"KIONOV.survey","code":"SURVEY","revision":"ENTWURF","date":datum(),"scale":100,"sill_mm":0,"door_mm":0}});
    if m.id.chars().count() > 96 || m.id.chars().any(|c| c.is_control()) {
        return Err("Projektkennung für PLAN ungültig.".into());
    }
    let mut active = 0;
    book["rooms"] = super::konturen::raumbuch(m);
    if haus {
        let mut ebenen = Vec::new();
        let mut names = serde_json::Map::new();
        let mut prev = None;
        for (n, e) in m.ebenen.iter().enumerate() {
            if e.name.chars().count() > 24
                || e.name.trim() != e.name
                || e.name.chars().any(|c| c.is_control())
            {
                return Err(format!(
                    "{} · Geschossname für PLAN auf 24 Zeichen begrenzen.",
                    e.name
                ));
            }
            let (z, clear) = e.z.zip(e.hoehe).ok_or_else(|| {
                format!("{} · Fußpunkt und lichte Geschosshöhe ergänzen.", e.name)
            })?;
            if !(0.5..=100.).contains(&clear) {
                return Err(format!("{} · Lichte Höhe für PLAN 0,50 bis 100 m.", e.name));
            }
            let p = platte(e)?;
            if let Some(y) = prev {
                let a = e.aufbau.as_ref().unwrap();
                let delta: f64 = z - y - a.roh - a.aufbau;
                if delta.abs() > 0.000001 {
                    return Err(format!("{} · Höhenkette aus Untergeschoss, Platte und Aufbau weicht um {delta:+.4} m ab.",e.name));
                }
            }
            if z.abs() < m.ebenen[active].z.unwrap_or(0.).abs() {
                active = n;
            }
            prev = Some(z + clear);
            names.insert(n.to_string(), json!(e.name));
            ebenen.push(json!({"clear":clear,"plate":p,"plan":{"items":[]}}));
        }
        let decke = m
            .decke
            .filter(|h| (0.12..=0.35).contains(h))
            .ok_or("Stärke der oberen Abschlussplatte in PLAN erforderlich (0,12 bis 0,35 m).")?;
        for (n, e) in ebenen.iter_mut().enumerate() {
            if n != active {
                e["plan"]["items"] = Value::Array(std::mem::take(&mut geschosse[n]));
            }
        }
        let offset = m.ebenen[active].z.unwrap();
        let mut stairs = Vec::new();
        for t in &m.treppen {
            let l = &t.linie;
            if !(0.4..=4.).contains(&t.breite) || !(0.0..=0.4).contains(&t.rand) {
                return Err("Treppenbreite oder Lochrand außerhalb der PLAN-Grenzen.".into());
            }
            let mut s = json!({"lower":t.ebene,"start":punkt(l[0]),"end":punkt(*l.last().unwrap()),"width":t.breite,"rises":t.steigungen,"margin":t.rand,"covered":t.ueberdeckt});
            if l.len() > 2 {
                s["art"] = json!({"form":if l.len()==4{"UPodest"}else{"LPodest"},"knicke":ring(&l[1..l.len()-1])});
            }
            stairs.push(s);
        }
        book["house"] = json!({"active":active,"stairs":stairs,"datum":{"ground":active,"names":names,"offset":offset},"levels":ebenen,
            "roof":{"outline":ring(&m.ebenen.last().unwrap().kontur),"slab":decke,"finish":0.0,"top":0.0,"screed":0.0}});
    }
    if !m.teilgeschosse.is_empty() {
        if !haus {
            return Err("Teilgeschosse brauchen eine Geschossplatte.".into());
        }
        let mut teile = serde_json::Map::new();
        let mut planes = Vec::new();
        for (ix, t) in m.teilgeschosse.iter().enumerate() {
            let diff = t.z - m.ebenen[t.ebene].z.unwrap();
            if diff.abs() < 0.05 {
                planes.push(json!({"label":t.name.chars().take(36).collect::<String>(),"anchor":t.ebene,"offset":diff}));
            } else {
                if diff.abs() > 6. || t.name.chars().count() > 60 || t.kontur.len() > 256 {
                    return Err(format!(
                        "{} · Teilgeschoss in PLAN nicht darstellbar.",
                        t.name
                    ));
                }
                teile.insert((ix+1).to_string(),json!({"id":ix+1,"ebene":t.ebene,"versatz":diff,"name":t.name,"kontur":ring(&t.kontur)}));
            }
        }
        book["teilebenen"] = json!({"teile":teile,"bereiche":{}});
        book["house"]["datum"]["planes"] = json!(planes);
    }
    let mut bodies = Vec::new();
    let mut body = |name: &str,
                    form: &str,
                    outline: &[Punkt],
                    z: f64,
                    thickness: Option<f64>,
                    pitch: f64,
                    angle: f64,
                    ridge: f64|
     -> Result<(), String> {
        let depth = thickness.ok_or_else(|| format!("{name} · Dicke fehlt."))?;
        if !(0.02..=3.).contains(&depth)
            || !(-500.0..=2000.).contains(&z)
            || !(1.0..=80.).contains(&pitch)
            || outline.len() > 128
            || !ring_ok(outline)
            || flaeche(outline).abs() < 0.001
            || name.len() > 100
            || name.chars().any(|c| c.is_control())
        {
            return Err(format!(
                "{name} · Maße oder Dachform außerhalb des PLAN-Bereichs."
            ));
        }
        // Die Pflichtfelder clear und wall gelten nur für Untergeschosskörper.
        // Für reine Platten sind auch die Dachparameter inaktiv.
        bodies.push(json!({"id":format!("survey-{}",bodies.len()+1),"label":name.chars().take(56).collect::<String>(),"kind":form,
            "level":null,"z":z,"depth":depth,"ring":ring(outline),"cuts":[],"pitch":pitch,"angle":angle,"ridge":ridge,"clear":0.3,"wall":0.05}));
        Ok(())
    };
    for d in &m.daecher {
        for (n, s) in d.seiten().iter().enumerate() {
            let flach = d.art == "Flach";
            body(
                &format!("{} · Dachteil {}", d.art, n + 1),
                if flach { "slab" } else { "roof" },
                &s.ring,
                d.traufe,
                d.dicke,
                if flach {
                    1.
                } else {
                    (d.prozent / 100.).atan().to_degrees()
                },
                (s.winkel + d.drehung).rem_euclid(180.),
                first(s.winkel + d.drehung, s.first),
            )?;
        }
    }
    for f in &m.flaechen {
        body(&f.name, "slab", &f.kontur, f.z, f.dicke, 1., 0., 0.)?;
    }
    if bodies.len() > 96 {
        return Err("PLAN erlaubt maximal 96 freie Baukörper.".into());
    }
    let mut dk = 0;
    for (i, d) in m.daecher.iter().enumerate() {
        for s in d.seiten() {
            let mut cuts = Vec::new();
            for (j, o) in d
                .oeffnungen
                .iter()
                .enumerate()
                .filter(|(_, o)| s.enthaelt(o))
            {
                cuts.push(
                    json!({"id":format!("survey-f-{}-{}",i+1,j+1),"lo":punkt(o.a),"hi":punkt(o.b)}),
                );
            }
            bodies[dk]["cuts"] = json!(cuts);
            dk += 1;
        }
    }
    if !bodies.is_empty() {
        book["volumes"] = json!({"bodies":bodies});
    }
    Ok(json!({"items":geschosse[active],"cad_ng":book}))
}
pub fn speichern(p: &Path, m: &Modell) -> Result<String, String> {
    if !p
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
    {
        return Err("Neue PLAN-Zeichnung mit Endung .json wählen.".into());
    }
    let doc = zeichnung(m)?;
    agentenlauf::schreiben(p, &doc)?;
    Ok(format!("PLAN-Studie mit {} Wänden. Ungeprüft. Raumtexte und Quellen im SURVEY-Entwurf aufbewahren.",m.waende.len()))
}

/// PLAN-Zeichnungen teilen sich pro Geschoss eine OK FFB. Getrennte
/// Gebäudeteile erhalten eigene Zeichnungen im gleichen XY- und Z-System.
/// Keine Ergänzung einer fiktiven Innenwand an der Schnittlinie.
pub fn teilmodell(m: &Modell, teil: &str) -> Result<Modell, String> {
    m.pruefen()?;
    if m.staffeln.is_empty() || (!teil.is_empty() && !m.staffeln.iter().any(|q| q.name == teil)) {
        return Err("Gebäudeteil nicht vorhanden.".into());
    }
    if m.teilgeschosse.iter().any(|t| m.teilbezug(t).is_none()) {
        return Err("Weitere Teilgeschosse sind keinem Gebäudeteil eindeutig zugeordnet.".into());
    }
    let fugen = m.anschluesse();
    if fugen.len() >= 1024 {
        return Err("Zu viele Wandanschlüsse für den getrennten Export.".into());
    }
    for f in fugen.iter().filter(|f| f.beleg.is_none()) {
        if m.waende
            .iter()
            .any(|w| w.staffel == teil && (w.id == f.unten || w.id == f.oben))
        {
            return Err(format!(
                "{} und {} · Die überlagerten Wandabschnitte zuerst prüfen.",
                f.unten, f.oben
            ));
        }
    }
    let mut neu = m.clone();
    neu.staffeln.clear();
    // Alle eigenen Umrisse sind über platten(i) mit ihrer wirksamen Höhe enthalten.
    neu.teilgeschosse.clear();
    neu.ebenen.clear();
    let mut index = std::collections::BTreeMap::new();
    let mut schriften = Vec::new();
    for (i, e) in m.ebenen.iter().enumerate() {
        let bereiche = m.platten(i)?;
        for r in m.raeume.iter().filter(|r| r.ebene == i) {
            let mut passend = bereiche
                .iter()
                .filter(|p| staffel::enthaelt(&p.ring, r.mitte));
            let ziel = passend.next();
            if ziel.is_none() || passend.next().is_some() {
                return Err(format!(
                    "{} · Raumtext nicht eindeutig in einem Gebäudeteil.",
                    r.name
                ));
            }
            if ziel.is_some_and(|p| p.staffel == teil) {
                let mut r = r.clone();
                r.ebene = neu.ebenen.len();
                schriften.push(r);
            }
        }
        let Some(p) = bereiche.into_iter().find(|p| p.staffel == teil) else {
            continue;
        };
        if e.z.is_none() {
            return Err(format!("{} · Bezugshöhe fehlt.", e.name));
        }
        index.insert(i, neu.ebenen.len());
        let mut ebene = Ebene {
            z: Some(p.z),
            kontur: p.ring,
            ..e.clone()
        };
        if let Some(t) = m
            .teilgeschosse
            .iter()
            .find(|t| t.ebene == i && m.teilbezug(t).is_some_and(|s| s.name == teil))
        {
            ebene.quelle = format!("{} · {} · {}", e.quelle, t.name, t.quelle);
        }
        neu.ebenen.push(ebene);
    }
    if neu.ebenen.is_empty() {
        return Err("Keine Geschossplatte in diesem Teil.".into());
    }
    let k = |i: usize| {
        index
            .get(&i)
            .copied()
            .ok_or_else(|| format!("{} · Bauteil ohne Teilplatte.", m.ebenen[i].name))
    };
    neu.waende.retain(|w| w.staffel == teil);
    neu.sichtluecken
        .retain(|v| neu.waende.iter().any(|w| w.id == v.wand));
    neu.wandfugen.clear();
    neu.ausladungen.clear();
    neu.alternativen.clear();
    for w in &mut neu.waende {
        if m.wandfuge(w).is_some() {
            w.hoehe = m.wandhoehe(w);
        }
        w.ebene = k(w.ebene)?;
        w.staffel.clear();
    }
    neu.treppen.retain(|t| t.staffel == teil);
    for t in &mut neu.treppen {
        let n = k(t.ebene)?;
        if k(t.ebene + 1)? != n + 1 {
            return Err("Treppenziel fehlt.".into());
        }
        t.ebene = n;
        t.staffel.clear();
    }
    neu.flaechen.retain(|f| f.staffel == teil);
    for f in &mut neu.flaechen {
        f.ebene = k(f.ebene)?;
        f.z += m.dz(teil);
        f.staffel.clear();
    }
    neu.daecher = m
        .dachlagen()
        .into_iter()
        .filter(|d| d.staffel == teil)
        .map(|mut d| {
            d.staffel.clear();
            d
        })
        .collect();
    neu.raeume = schriften;
    let titel = if !teil.is_empty() {
        teil
    } else if !m.hauptteil.is_empty() {
        &m.hauptteil
    } else {
        "Hauptteil"
    };
    neu.hauptteil = titel.to_owned();
    neu.name = format!("{} · {}", m.name, titel);
    // Nur neue Projektkennungen verwenden. Das SURVEY-Aufmaß samt Belegen bleibt unberührt.
    use sha2::{Digest, Sha256};
    neu.id = format!(
        "survey-teil-{:x}",
        Sha256::digest(format!("{}\0{}", m.id, teil).as_bytes())
    );
    neu.bildbezuege.clear();
    neu.ausbau = None;
    neu.pruefen()?;
    Ok(neu)
}
