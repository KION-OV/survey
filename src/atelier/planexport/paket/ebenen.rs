//! Eigenständige Geschosszeichnungen für PLANs Wand- und Fensterwerkzeuge.
//! Diese Zeichnungen sind Alternativen, keine zusätzlich zu ladenden Körper.
use super::*;

/// In der Draufsicht können sich z.B. eine Tür und ihr Oberlicht decken.
/// Die vereinigten Intervalle nur einmal aus der Orientierungsachse nehmen.
pub(super) fn achse(w: &Wand, oben: &[durchgang::Fortsetzung]) -> Vec<[f64; 2]> {
    let l = w.laenge();
    let mut felder = w
        .oeffnungen
        .iter()
        .map(|o| [o.ab, o.ab + o.breite])
        .chain(oben.iter().map(|f| [f.von, f.bis]))
        .collect::<Vec<_>>();
    felder.sort_by(|x, y| x[0].total_cmp(&y[0]));
    let mut rest = Vec::new();
    let mut ab = 0.0_f64;
    for [bis, ende] in felder.into_iter().chain([[l, l]]) {
        if bis - ab >= 0.001 {
            rest.push([ab, bis]);
        }
        ab = ab.max(ende);
    }
    rest
}

fn formgrund(w: &Wand, oben: &[durchgang::Fortsetzung]) -> Option<&'static str> {
    if !oben.is_empty() || w.oeffnungen.iter().any(|o| !o.weiter_in.is_empty()) {
        Some("Geschossübergreifende Öffnung")
    } else if w
        .oeffnungen
        .iter()
        .any(|o| o.art == "Öffnung" || o.art == "Tor" && !o.plan_als_tuer)
    {
        Some("Freier Durchbruch oder Tor ohne Türzuordnung")
    } else if w.oeffnungen.iter().enumerate().any(|(i, o)| {
        w.oeffnungen[..i]
            .iter()
            .any(|v| o.ab < v.ab + v.breite - 1e-8 && v.ab < o.ab + o.breite - 1e-8)
    }) {
        Some("Mehrere Öffnungen an derselben Wandstation")
    } else {
        None
    }
}

/// PLAN prüft die Lage von Fenstern und Türen in der klassischen Zeichnung
/// ausschließlich eindimensional. Sonderwände als bearbeitbares Profil mit
/// exakt ausgeschnittenen Laibungen übertragen, ohne zusätzliche Standardwand.
fn sonderwand(
    teile: &mut Zeichnung,
    m: &Modell,
    w: &Wand,
    oben: &[durchgang::Fortsetzung],
    d: f64,
    z: f64,
    h: f64,
) -> R<Vec<String>> {
    let mut felder = Vec::new();
    let mut ids = Vec::new();
    for o in &w.oeffnungen {
        let (u, g) = o
            .bruestung
            .zip(o.hoehe)
            .ok_or_else(|| format!("{} · Schwelle oder Sturz offen.", o.id))?;
        felder.push([o.ab, (o.ab + o.breite).min(w.laenge()), u, (u + g).min(h)]);
        ids.push(o.id.as_str());
    }
    for f in oben {
        ids.push(&m.waende[f.wand].oeffnungen[f.loch].id);
        felder.push([f.von, f.bis, 0., f.hoehe.min(h)]);
    }
    let fuss = m.wandfuss(w).ok_or("Wandfuß offen.")?;
    let kopf = wand::kopf(m, w, fuss, h, &felder);
    let name = format!("{} · Profil · {}", w.id, ids.join(" "));
    let formen =
        wand::umrisse(w.laenge(), h, &felder, &kopf).map_err(|e| format!("{name} · {e}"))?;
    formen
        .into_iter()
        .map(|(ring, innen)| teile.vertikal(&name, w.a, w.b, d, fuss - z, &ring, &innen))
        .collect()
}

pub(super) fn zeichnungen(
    m: &Modell,
    zeichnung: &Zeichnung,
    basis: &Value,
    system: Option<&Value>,
) -> R<Vec<(String, Value, Value)>> {
    let mut gruppen = BTreeMap::new();
    let fortsetzungen = m.fortsetzungen()?;
    for (ix, w) in m.waende.iter().enumerate() {
        gruppen
            .entry((w.ebene, w.staffel.as_str()))
            .or_insert_with(Vec::new)
            .push((ix, w))
    }
    let mut liste = Vec::new();
    for ((k, teil), ws) in gruppen {
        let z = m.ebenen[k].z.ok_or("Fußpunkt fehlt.")? + m.dz(teil);
        let teilname = if teil.is_empty() { &m.hauptteil } else { teil };
        let name = format!("Ebene-{:02}-{:02}.json", k + 1, liste.len() + 1);
        let mut meta = basis.clone();
        let key = format!("{} · {z:+.3} m · {teilname}", m.ebenen[k].name);
        meta["project"] = json!(format!("Studie · {}", kurz(&key, 44)));
        meta["uid"] = json!(format!("{}-ebene-{}", kurz(&m.id, 74), liste.len() + 1));
        let mut book = json!({"meta":meta});
        if let Some(s) = system {
            book["coordinates"] = s.clone();
            let grid = &mut book["coordinates"]["placement"]["grid"][2];
            *grid = json!(grid.as_f64().ok_or("Höhenbezug fehlt.")? + z);
        }
        let mut items = Vec::new();
        let mut zuordnung = Vec::new();
        let mut profile = Zeichnung::default();
        for (ix, w) in ws {
            let d = zeichnung.tiefe(m, w)?;
            let h = m.wandhoehe(w).ok_or("Wandhöhe fehlt.")?;
            let host = items.len() + 1;
            let oben = fortsetzungen.get(&ix).map_or(&[][..], Vec::as_slice);
            if let Some(grund) = formgrund(w, oben) {
                let plan = sonderwand(&mut profile, m, w, oben, d, z, h)?;
                let fortgesetzt = oben
                    .iter()
                    .map(|f| &m.waende[f.wand].oeffnungen[f.loch].id)
                    .collect::<Vec<_>>();
                let mut linien = Vec::new();
                for [ab, bis] in achse(w, oben) {
                    let id = items.len() + 1;
                    linien.push(id);
                    items.push(json!({"id":id,"kind":"line","a":punkt(w.punkt(ab)),"b":punkt(w.punkt(bis)),"thick":0.,"height":0.,"sill":0.,"host":0}));
                }
                zuordnung.push(json!({"id":w.id,"plan":plan,"achsen":linien,"oeffnungen":w.oeffnungen,
                    "fortgesetzt":fortgesetzt,"dicke":w.dicke,"optischeTiefe":w.dicke.is_none().then_some(d),
                    "hinweis":format!("{grund} · Profilkörper bearbeiten. Bei Durchgängen den vollständigen Schnitt im Gesamtmodell prüfen.")}));
                continue;
            }
            items.push(json!({"id":host,"kind":"wall","a":punkt(w.a),"b":punkt(w.b),"thick":d,"height":h,"sill":0.,"host":0}));
            zuordnung.push(json!({"id":w.id,"plan":host,"dicke":w.dicke,"optischeTiefe":w.dicke.is_none().then_some(d)}));
            for o in &w.oeffnungen {
                let band = o.anschlag.unwrap_or_default();
                let (a, b) = (punkt(w.punkt(o.ab)), punkt(w.punkt(o.ab + o.breite)));
                let (a, b) = if band.band_b { (b, a) } else { (a, b) };
                let id = items.len() + 1;
                items.push(json!({"id":id,"kind":if o.art=="Fenster"{"window"}else{"door"},"host":host,"a":a,"b":b,
                    "thick":d,"height":o.hoehe,"sill":o.bruestung,"back_swing":band.umgekehrt}));
                zuordnung.push(json!({"id":o.id,"plan":id,"art":o.art,"anschlag":o.anschlag}));
            }
        }
        if !profile.koerper.is_empty() {
            book["sketches"] = json!(profile.profile);
            book["solids"] = json!(profile.koerper);
        }
        if items.len() > 20000 {
            return Err(format!("{key} · PLAN-Geschoss zu groß."));
        }
        let nachweis = json!({"datei":name,"bezeichnung":key,"ebene":k,"teil":teilname,"absolutesZ":z,"objekte":zuordnung});
        liste.push((name, json!({"items":items,"cad_ng":book}), nachweis));
    }
    Ok(liste)
}
