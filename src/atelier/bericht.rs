//! Kontrollen der bearbeitbaren Objekte. Gemessene, gezeichnete und
//! rein visuelle Eigenschaften werden in getrennten Spalten ausgegeben.
use super::*;
use serde_json::{json, Value};

fn innen(p: Punkt, r: &[Punkt]) -> bool {
    r.iter()
        .zip(r.iter().cycle().skip(1))
        .filter(|(a, b)| {
            (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        })
        .count()
        % 2
        == 1
}
fn grenze(r: &[Punkt], u: Punkt, v: Punkt) -> bool {
    // Segmente gegen das geschlossene Rechteck schneiden, auch bei konkaver Platte.
    if !innen(u, r) {
        return true;
    }
    r.iter().zip(r.iter().cycle().skip(1)).any(|(a, b)| {
        let (mut t0, mut t1) = (0f64, 1f64);
        for i in 0..2 {
            let d = b[i] - a[i];
            if d.abs() < 1e-10 {
                if a[i] < u[i] - 1e-8 || a[i] > v[i] + 1e-8 {
                    return false;
                }
            } else {
                let x = (u[i] - a[i]) / d;
                let y = (v[i] - a[i]) / d;
                t0 = t0.max(x.min(y));
                t1 = t1.min(x.max(y));
            }
        }
        t0 <= t1 + 1e-8
    })
}
fn wand_im_lauf(w: &Wand, lo: Punkt, hi: Punkt) -> bool {
    let l = w.laenge();
    let t = w.dicke.unwrap_or(0.);
    let u = [(w.b[0] - w.a[0]) / l, (w.b[1] - w.a[1]) / l];
    let v = [-u[1], u[0]];
    let delta = [0, 1].map(|i| (lo[i] + hi[i] - w.a[i] - w.b[i]) * 0.5);
    let dot = |a: Punkt, b: Punkt| a[0] * b[0] + a[1] * b[1];
    [u, v, [1., 0.], [0., 1.]].into_iter().all(|n| {
        let box_span = (hi[0] - lo[0]) * n[0].abs() + (hi[1] - lo[1]) * n[1].abs();
        2. * dot(delta, n).abs() < dot(u, n).abs() * l + dot(v, n).abs() * t + box_span - 2e-7
    })
}
pub fn treppen(m: &Modell) -> Vec<String> {
    let mut probleme = Vec::new();
    let mut unteren = BTreeSet::new();
    for (j, t) in m.treppen.iter().enumerate() {
        if t.ebene >= m.ebenen.len().saturating_sub(1) || t.pruefen().is_err() {
            continue;
        }
        let name = format!("Treppe {} ab {}", j + 1, m.ebenen[t.ebene].name);
        if !unteren.insert(t.ebene) {
            probleme.push(format!("{name} · PLAN unterstützt genau eine native Treppe je Geschosspaar. Weitere Wege gesondert darstellen."));
        }
        let mut pruefe = |k: usize, typ: &str, (u, v): (Punkt, Punkt)| {
            let e = &m.ebenen[k];
            if grenze(&e.kontur, u, v) {
                probleme.push(format!("{name} · {typ} berührt oder verlässt den Umriss in {} · ({:.3}, {:.3}) bis ({:.3}, {:.3}).",e.name,u[0],u[1],v[0],v[1]));
                return;
            }
            if let Some(w) = m
                .waende
                .iter()
                .find(|w| w.ebene == k && wand_im_lauf(w, u, v))
            {
                probleme.push(format!("{name} · {typ} schneidet {} in {}.", w.id, e.name));
            }
        };
        for s in t.stufen() {
            pruefe(t.ebene, "Lauf", rahmen(s.iter()));
        }
        pruefe(t.ebene + 1, "Ausschnitt", t.loch());
    }
    probleme.dedup();
    probleme
}
/// Für die Nachprüfung gehen nur die abgeleiteten Werte an Astra. Die
/// Prüfbilder bleiben von den nummerierten Originalbelegen getrennt.
pub fn kompakt(m: &Modell) -> Value {
    if m.waende.is_empty() {
        return Value::Null;
    }
    let b = bericht(m);
    let bilder=b["bilder"].as_array().into_iter().flatten().map(|q|
        json!({"bild":q["bild"],"rmsPasspunkte":q["rmsPasspunkte"],"maxKontrolle":q["maxKontrolle"],
            "abweichungen":q["abweichungen"],"offen":q["offen"]})).collect::<Vec<_>>();
    let ebenen=b["ebenen"].as_array().into_iter().flatten().map(|q|
        json!({"index":q["index"],"raeume":q["raumvergleich"],"nichtEindeutig":q["nichtEindeutig"],"kartenvergleich":q["kartenvergleich"]})).collect::<Vec<_>>();
    let mut kurz = json!({"planHinweis":b["zeichnungHinweis"],"treppen":b["treppenKonflikte"],
        "bilder":bilder,"ebenen":ebenen,"detailOhneZiel":b["darstellungOhneZiel"]});
    if let Some(v) = b.get("dachvergleich").filter(|q| !q.is_null()) {
        let mut daten = v.clone();
        if let Some(obj) = daten.as_object_mut() {
            if let Some(f) = obj.get_mut("flaechen").and_then(Value::as_array_mut) {
                f.truncate(18);
            }
            let mut proben = obj
                .remove("proben")
                .and_then(|q| q.as_array().cloned())
                .unwrap_or_default();
            proben.sort_by(|a, b| {
                b["differenz"]
                    .as_f64()
                    .unwrap_or(0.)
                    .abs()
                    .total_cmp(&a["differenz"].as_f64().unwrap_or(0.).abs())
            });
            proben.truncate(12);
            obj.insert("groessteRestwerte".into(), json!(proben));
        }
        kurz["dachvergleich"] = daten;
    }
    if kurz.to_string().len() > 38000 {
        kurz = json!({"planHinweis":b["zeichnungHinweis"],"hinweis":"Zu viele Einzelwerte. Den Prüfbericht für den jeweiligen Ausschnitt öffnen."});
    }
    kurz
}
pub fn bericht(m: &Modell) -> Value {
    let mut wandnummer = 1u32;
    let mut bauteile = Vec::new();
    let mut ebenen = Vec::new();
    let mut fehlend = Vec::new();
    let mut bilder = Vec::new();
    let mut refs = Vec::new();
    let plan = planexport::zeichnung(m);
    for w in &m.waende {
        let h = w.hoehe.or(m.ebenen[w.ebene].hoehe);
        let id = wandnummer;
        wandnummer += 1;
        if h.is_none() || w.dicke.is_none() {
            fehlend.push(w.id.clone());
        }
        let oeffnungen=w.oeffnungen.iter().map(|o|{
            let n=wandnummer;wandnummer+=1;
            if o.hoehe.zip(o.bruestung).is_none(){fehlend.push(o.id.clone());}
            json!({"kennung":o.id,"zeichnungsnummer":plan.is_ok().then_some(n),"art":o.art,"ab":o.ab,"breite":o.breite,
                   "hoehe":o.hoehe,"bruestung":o.bruestung,"anschlag":o.anschlag,"quelle":o.quelle,"offen":o.offen})
        }).collect::<Vec<_>>();
        bauteile.push(json!({"kennung":w.id,"zeichnungsnummer":plan.is_ok().then_some(id),"ebene":w.ebene,"a":w.a,"b":w.b,
            "laenge":w.laenge(),"dicke":w.dicke,"hoehe":h,"quelle":w.quelle,"offen":w.offen,"oeffnungen":oeffnungen}));
    }
    for (k, e) in m.ebenen.iter().enumerate() {
        let mut treffer = Vec::new();
        let mut zugeordnet = BTreeSet::new();
        let raeume = if m.raeume.iter().any(|r| r.ebene == k) {
            konturen::analyse(m, k)
        } else {
            Vec::new()
        };
        for r in raeume {
            let mut x = json!({"raumkontur":r.slot,"flaeche":r.flaeche,"bezug":if r.innen{"Innenkante"}else{"Achsen"},"beschriftungen":r.stempel});
            x["ohneWandkoerper"] = json!(r.frei);
            x["teiltexte"] = json!(r.teiltexte);
            if let [nr] = r.stempel.as_slice() {
                let stempel = &m.raeume[*nr];
                zugeordnet.insert(*nr);
                x["name"] = json!(stempel.name);
                x["aufdruck"] = json!(stempel.flaeche);
                x["differenz"] = json!(stempel
                    .flaeche
                    .zip(r.frei)
                    .filter(|_| m.einheit == "m" && r.teiltexte.is_empty())
                    .map(|(q, f)| f - q));
                if !r.teiltexte.is_empty() {
                    x["vergleichOffen"] =
                        json!("Teilzone oder Treppe im Umriss. Aufdruck separat prüfen.");
                }
            }
            treffer.push(x);
        }
        let ohne = m
            .raeume
            .iter()
            .enumerate()
            .filter(|(i, r)| r.ebene == k && r.raumtext() && !zugeordnet.contains(i))
            .map(|(_, r)| &r.name)
            .collect::<Vec<_>>();
        ebenen.push(json!({"index":k,"name":e.name,"z":e.z,"hoehe":e.hoehe,"quelle":e.quelle,
                "aufbau":e.aufbau,"raumvergleich":treffer,"nichtEindeutig":ohne,
                "kartenvergleich":m.lage.as_ref().and_then(|l|l.vergleich(m,k)).map(|(r,h,n)|json!({"rmsM":r,"maxM":h,"punkte":n}))}));
    }
    for b in &m.bildbezuege {
        let mut s = json!({"bild":b.bild,"ebene":b.ebene,"fassade":b.fassade,"punkte":b.punkte,
              "passpunkte":b.punkte.iter().filter(|p|!p.kontrolle).count(),"kontrollpunkte":b.punkte.iter().filter(|p|p.kontrolle).count()});
        match b.berechnen() {
            Ok(g) => {
                s["rmsPasspunkte"] = json!(g.rms);
                s["maxKontrolle"] = json!(g.max_kontrolle);
                s["abweichungen"] = json!(g.rest);
            }
            Err(e) => s["offen"] = json!(e),
        }
        bilder.push(s)
    }
    if let Some(a) = &m.ausbau {
        for g in &a.gruppen {
            for id in &g.ids {
                if !matches!(id.as_str(), "*" | "Fenster" | "Tür" | "Wand" | "Öffnung")
                    && !id.starts_with('@')
                    && !m
                        .waende
                        .iter()
                        .any(|w| &w.id == id || w.oeffnungen.iter().any(|o| &o.id == id))
                {
                    refs.push(id.clone());
                }
            }
        }
    }
    let dachvergleich =
        m.lage.as_ref().map(
            |lage| match super::raum::dachvergleich::berechnen(m, lage) {
                Ok(d) => json!(d),
                Err(e) => json!({"offen":e}),
            },
        );
    json!({"format":"kionov.survey/pruefbericht-1","projekt":m.id,"uebersicht":m.uebersicht(),"adresse":m.adresse,
        "dachvergleich":dachvergleich,
        "zeichnungMoeglich":plan.is_ok(),"zeichnungHinweis":plan.err(),"freigabe":false,
        "unvollstaendig":fehlend,"treppenKonflikte":treppen(m),"ebenen":ebenen,"bauteile":bauteile,"bilder":bilder,
        "beschriftungen":m.raeume,"sonderhoehen":m.teilgeschosse,"dach":m.daecher,"darstellung":m.ausbau,"darstellungOhneZiel":refs,
        "ort":m.ort,"lage":m.lage,"einpassungen":m.einpassungen,"hinweise":m.hinweise,"belege":m.quellen,"astra":m.protokoll,
        "grenzen":["Bildkontrollpunkte beschreiben die Übereinstimmung mit der Darstellung, keine örtliche Maßkontrolle.",
        "Der Dachvergleich erfasst Stichproben auf modellierten Dachflächen einschließlich der als Dach markierten Flächen und Platten. Vegetation, Dachaufbauten, Lagefehler und verschiedene Aufnahmedaten können abweichen.",
        "Dachneigungen aus dem ursprünglichen DOM sind robuste Vergleichsebenen. Jede fünfte Rasterzelle bleibt von der individuellen Anpassung getrennt. Das räumlich korrelierte Raster ist keine unabhängige Vermessung. Werte bezogen auf den Gesamtversatz bleiben bei fehlendem Festpunkt relativ.",
        "Zeichnungsnummern sind lokale Indizes der PLAN-Studie. Die dauerhaften Kennungen vergibt PLAN.",
        "Flächen an Wandachsen sind keine lichten Flächen. Unzugeordnete Beschriftungen bleiben in SURVEY.",
        "Ohne Wandkörper berücksichtigt modellierte Wandstärken mit durchgehenden Schwellen. Die Differenz zum Aufdruck entfällt bei weiteren Teilzonen oder Treppentexten. Keine Normfläche.",
        "Ein möglicher Export bestätigt keine Maßhaltigkeit und ersetzt nicht das Einlesen und Prüfen in PLAN."]})
}
