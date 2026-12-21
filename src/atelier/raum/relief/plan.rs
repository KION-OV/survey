//! Übergabe an PLAN als Geländestützpunkte, 3D-Referenz und georeferenzierter
//! Vektorkontext. Die Nachbarn sind keine eigenen BIM-Wände.
use super::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct Ort {
    pub standort: Value,
    pub system: Value,
    pub geojson: Value,
    pub protokoll: Value,
}

#[derive(Default)]
struct Netz {
    punkte: Vec<[f64; 3]>,
    index: BTreeMap<[i64; 3], usize>,
    dreiecke: Vec<[usize; 3]>,
    belegt: BTreeSet<[usize; 3]>,
}
impl Netz {
    fn einfuegen(&mut self, p: [[f64; 3]; 3]) -> Result<(), String> {
        let differenz = |a: [f64; 3], b: [f64; 3]| std::array::from_fn(|i| a[i] - b[i]);
        let [a, b, c] = differenz(p[1], p[0]);
        let [x, y, z] = differenz(p[2], p[0]);
        if (b * z - c * y).hypot(c * x - a * z).hypot(a * y - b * x) < 1.1e-10 {
            return Ok(());
        }
        let mut ind = [0; 3];
        for (i, p) in p.into_iter().enumerate() {
            let key = p.map(|q| (q * 1e6).round() as i64);
            ind[i] = *self.index.entry(key).or_insert_with(|| {
                self.punkte.push([p[0], -p[1], p[2]]);
                self.punkte.len() - 1
            });
        }
        let mut key = ind;
        key.sort_unstable();
        if key[0] != key[1] && key[1] != key[2] && self.belegt.insert(key) {
            self.dreiecke.push(ind);
        }
        if self.punkte.len() > 25000 || self.dreiecke.len() > 50000 {
            return Err(
                "Das PLAN-Referenznetz überschreitet 25.000 Punkte oder 50.000 Dreiecke.".into(),
            );
        }
        Ok(())
    }
    fn modell(&self, name: &str) -> Value {
        json!({"meta":{"source":name,"version":1,"unit":"m","matrix":[[1.,0.,0.,0.],[0.,-1.,0.,0.],[0.,0.,1.,0.],[0.,0.,0.,1.]]},
               "nodes":self.punkte,"triangles":self.dreiecke})
    }
}
fn schritte(n: usize, schritt: usize) -> Vec<usize> {
    (0..n - 1)
        .step_by(schritt)
        .chain(std::iter::once(n - 1))
        .collect()
}
/// Dieselben Höhen wie in SURVEY, auch bei gröberem Raster keine Interpolation über Fehlstellen.
fn nahbereich(
    netz: &mut Netz,
    f: &Feld,
    l: &Lage,
    abzug: f64,
    schritt: usize,
) -> Result<(), String> {
    let xs = schritte(f.dgm_cm[0].len(), schritt);
    let ys = schritte(f.dgm_cm.len(), schritt);
    for y in ys.windows(2) {
        for x in xs.windows(2) {
            if (y[0]..=y[1]).any(|j| (x[0]..=x[1]).any(|i| f.z(i, j, false).is_none())) {
                continue;
            }
            let xyz = |i: usize, j: usize| {
                let [a, b] = l.lokal(f.kartenpunkt(i, j));
                [a, b, f.z(i, j, false).unwrap() - abzug]
            };
            let [a, b, c, d] = [
                xyz(x[0], y[0]),
                xyz(x[1], y[0]),
                xyz(x[1], y[1]),
                xyz(x[0], y[1]),
            ];
            netz.einfuegen([a, b, c])?;
            netz.einfuegen([a, c, d])?;
        }
    }
    Ok(())
}
/// PLAN kann 128 einzeln bearbeitbare Höhen aufnehmen. Neben dem unveränderten
/// Ausschnitt im Referenznetz eine gleichmäßig verteilte Auswahl anbieten.
fn bearbeitbar(f: &Feld, l: &Lage, quelle: &str) -> Option<Value> {
    if f.dgm_cm.iter().flatten().any(Option::is_none) {
        return None;
    }
    let auswahl = |n: usize| schritte(n, (n - 1).div_ceil(10));
    let mut punkte = vec![];
    let xs = auswahl(f.dgm_cm[0].len());
    for y in auswahl(f.dgm_cm.len()) {
        for &x in &xs {
            let [a, b] = l.lokal(f.kartenpunkt(x, y));
            punkte
                .push(json!({"code":format!("DGM-{x}-{y}"),"p":{"x":a,"y":b},"z":f.z(x,y,false)?}));
        }
    }
    let n = punkte.len();
    Some(
        json!({"points":punkte,"limits":[0,xs.len()-1,n-1,n-xs.len()],"breaks":[],
        "source":bezeichnung(&format!("Rasterausschnitt · keine Grundstücksgrenze · {quelle}"),250)}),
    )
}

// PLAN beschränkt die Metadaten der Vermessung. Vollständige Quellen und
// der unveränderte Ortsbezug bleiben daneben im Übergabenachweis.
fn bezeichnung(s: &str, n: usize) -> String {
    let t = s
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c,';'|'"'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            {
                ' '
            } else {
                c
            }
        })
        .collect::<String>();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= n {
        t
    } else {
        format!("{}…", t.chars().take(n - 1).collect::<String>().trim_end())
    }
}

fn kontext(
    o: &Value,
    l: &Lage,
    abzug: f64,
    quelle: &str,
    name: &str,
    u: &umgebung::Umfeld,
) -> Result<(Value, Value, Value), String> {
    let (Some(e), Some(n)) = (o["treffer"]["ost"].as_f64(), o["treffer"]["nord"].as_f64()) else {
        return Err("Für den Vektorkontext fehlen Ost- oder Nordwert des Adresspunkts.".into());
    };
    let (crs,bezug)=match o["bezug"].as_str(){
        Some(q) if q.contains("EPSG:25832")=>("EPSG:25832","Utm32"),
        Some(q) if q.contains("EPSG:25833")=>("EPSG:25833","Utm33"),
        _=>return Err("Das metrische Koordinatensystem für PLAN ist offen. Die Umgebung nicht ohne Bezug übernehmen.".into())
    };
    let [x, y] = l.ursprung;
    let ort = [e + x, n - y];
    let winkel = -l.winkel;
    let system = json!({"crs":crs,"height":bezeichnung(&format!("SURVEY · {}",u.bezug),96),
        "evidence":bezeichnung(&format!("SURVEY · {} · Gemeindenverband und Land Südtirol · DGM/DOM · {}",o["adresse"].as_str().unwrap_or(""),u.aufnahme),180),
        "convergence":null,"placement":{"local":[0.,0.,0.],"grid":[ort[0],ort[1],abzug],"angle":winkel,"scale":1.},
        "pairs":[],"source":"Manual"});
    let gebaeude = o["hoehen"]["umfeld"]["gebaeude"]
        .as_array()
        .or_else(|| o["gebaeude"].as_array())
        .ok_or("Gebäudeumrisse fehlen.")?;
    let mut features = vec![];
    let mut linien = vec![];
    for bau in gebaeude {
        let id = bau["id"].as_str().ok_or("Gebäudekennung fehlt.")?;
        if u.selbst.iter().any(|q| q == id) {
            continue;
        }
        let k = u
            .bauten
            .iter()
            .find(|q| q.id == id)
            .ok_or("Umgebungsbezug nicht eindeutig.")?;
        let mut polygon = Vec::new();
        for r in
            std::iter::once(&bau["kontur"]).chain(bau["loecher"].as_array().into_iter().flatten())
        {
            let pts: Vec<Punkt> = serde_json::from_value(r.clone()).map_err(|e| e.to_string())?;
            if pts.len() < 3 {
                return Err(format!("{id} · Umriss unvollständig."));
            }
            let mut ring = pts.iter().map(|[x, y]| [e + x, n - y]).collect::<Vec<_>>();
            linien.push(json!({"art":format!("{} · {id}",if k.modelliert{"Umgebung"}else{"Höhe offen"}),"punkte":ring,"geschlossen":true}));
            if ring.first() != ring.last() {
                ring.push(ring[0])
            }
            polygon.push(ring);
        }
        features.push(json!({"type":"Feature","id":id,"properties":{"quelle":quelle,"befund":k.status,"modelliert":k.modelliert,"zBereich":k.modell_z_spannweite},
            "geometry":{"type":"Polygon","coordinates":polygon}}));
    }
    let geo = json!({"type":"FeatureCollection","crs":{"type":"name","properties":{"name":crs}},"features":features});
    let digest = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec_pretty(&geo).map_err(|e| e.to_string())?)
    );
    let lage = json!({"bezug":bezug,"kataster":null,"auswahl":[],"kontrollen":[],
        "lage":{"ursprung":ort,"drehung":winkel},"kontext":[{"bezug":bezug,
            "quelle":{"datei":name,"format":"GeoJson","bezug":bezug,"hinweis":bezeichnung(quelle,235),"pruefsumme":digest},
            "art":"Plan","linien":linien,"karte":null,"nord":0.,"massstab":null,"faktor":1.}]});
    Ok((system, lage, geo))
}

pub(crate) fn ohne_lage(flaechen: &[[[f64; 3]; 3]]) -> Result<Value, String> {
    let mut netz = Netz::default();
    for q in flaechen {
        netz.einfuegen(*q)?;
    }
    if netz.dreiecke.is_empty() {
        return Ok(Value::Null);
    }
    Ok(
        json!({"land":null,"variants":[],"selected":0,"datum":0.,"generated":null,
       "free":netz.modell("SURVEY · Ansichtsflächen ohne Dicke"),"show_land":false,"show_free":true}),
    )
}
pub(crate) fn uebernehmen(
    m: &Modell,
    geo_name: &str,
    flaechen: &[[[f64; 3]; 3]],
) -> Result<Ort, String> {
    let l = m
        .lage
        .as_ref()
        .ok_or("Umgebung braucht eine Kartenzuordnung.")?;
    let o = m.ort.as_ref().ok_or("Ortsbezug fehlt.")?;
    let f = Feld::lesen(m).ok_or("Geländedaten fehlen oder sind ungültig.")?;
    if geo_name.chars().count() > 160 {
        return Err("Dateiname für den Vektorkontext kürzen.".into());
    }
    let mut studie = m.sonne.clone().unwrap_or_default();
    studie.umgebung = true;
    studie.restflaechen = false;
    let mut normal = None;
    for raster in [1., 1.5, 2., 3., 5., 10., 1000.] {
        let mut s = Szene::kamera(0., 1., 0., 1.);
        let u = umgebung::fuer_ausgabe(m, &studie, &mut s, raster)?;
        let abzug = u.abzug_m.ok_or("Höhenbezug fehlt.")?;
        let ids = u
            .bauten
            .iter()
            .filter(|b| b.modelliert)
            .map(|b| b.id.clone())
            .collect::<BTreeSet<_>>();
        if normal.get_or_insert(ids.clone()) != &ids {
            continue;
        }
        if s.dreiecke.len() > 360000 {
            continue;
        }
        let mut netz = Netz::default();
        let mut belegt = BTreeSet::new();
        for d in s.dreiecke.iter().filter(|t| t.id >= umgebung::BAUTEN) {
            if netz.einfuegen(d.welt.map(|q| q.map(f64::from))).is_err() {
                break;
            }
            belegt.insert(d.id);
        }
        if belegt.len() != u.anzahl() || netz.punkte.len() > 25000 || netz.dreiecke.len() > 50000 {
            continue;
        }
        let bauten = netz.dreiecke.len();
        for q in flaechen {
            if netz.einfuegen(*q).is_err() {
                break;
            }
        }
        if netz.punkte.len() > 25000 || netz.dreiecke.len() > 50000 {
            continue;
        }
        let ansicht = netz.dreiecke.len() - bauten;
        let innen = f.kartenpunkt(0, 0);
        let ende = f.kartenpunkt(f.dgm_cm[0].len() - 1, f.dgm_cm.len() - 1);
        // Der grobe Saum liegt außerhalb des Nahbereichs und bleibt in Originalauflösung.
        for d in s.dreiecke.iter().filter(|t| t.id == umgebung::BODEN) {
            let ort = std::array::from_fn(|i| d.welt.iter().map(|q| q[i] as f64 / 3.).sum::<f64>());
            let [x, y] = l.punkt(ort);
            if x > innen[0] && x < ende[0] && y > innen[1] && y < ende[1] {
                continue;
            }
            if netz.einfuegen(d.welt.map(|q| q.map(f64::from))).is_err() {
                break;
            }
        }
        let mut schritt = None;
        for sch in [1, 2, 4, 8, 16] {
            let groesse =
                (f.dgm_cm.len() - 1).div_ceil(sch) * (f.dgm_cm[0].len() - 1).div_ceil(sch);
            if netz.punkte.len() + groesse > 25000 || netz.dreiecke.len() + 2 * groesse > 50000 {
                continue;
            }
            let n = netz.punkte.len();
            let anzahl = netz.dreiecke.len();
            if nahbereich(&mut netz, &f, l, abzug, sch).is_ok() {
                schritt = Some(sch);
                break;
            }
            netz.dreiecke.truncate(anzahl);
            netz.punkte.truncate(n);
            netz.index.retain(|_, i| *i < n);
            netz.belegt.retain(|r| r.iter().all(|i| *i < n));
        }
        let Some(schritt) = schritt else { continue };
        if netz.dreiecke.is_empty() {
            return Err("Keine übertragbare Umgebungsfläche.".into());
        }
        let quelle = format!(
            "Gemeindenverband und Land Südtirol · Gebäudeumrisse und DGM/DOM · {} · {}",
            u.aufnahme,
            o["hoehen"]["herkunft"].as_str().unwrap_or("")
        );
        let (system, lage, geojson) = kontext(o, l, abzug, &quelle, geo_name, &u)?;
        let name = format!(
            "SURVEY · {} Nachbarn · DGM {} m · {}",
            u.anzahl(),
            f.schritt_m * schritt as f64,
            u.aufnahme
        );
        let land = bearbeitbar(&f, l, &quelle);
        let protokoll = json!({"quelle":quelle,"bezug":u,"vermessung":system,
            "gelaendepunkte":land.as_ref().and_then(|v|v["points"].as_array()).map_or(0,Vec::len),
            "dgmSchrittM":f.schritt_m*schritt as f64,"dachRasterfaktor":raster,"nachbarn":u.anzahl(),
            "dreieckeNachbarn":bauten,"dreieckeAnsicht":ansicht,"punkte":netz.punkte.len(),"dreiecke":netz.dreiecke.len(),
            "fernhorizont":o["fernhorizont"],"korrekturen":studie.korrekturen,
            "hinweis":"3D-Referenz mit Gelände, Nachbarn und den Änderungen in SURVEY. Geländepunkte zusätzlich als ausgeschaltetes, bearbeitbares Teilnetz. Keine Grundstücksgrenze. Fernhorizont und zeitabhängige Besonnung bleiben im Nachweis."});
        let standort = json!({"land":land,"variants":[],"selected":0,"datum":abzug,"generated":null,
            "free":netz.modell(&name),"show_land":false,"show_free":true,"grundstueck":lage});
        return Ok(Ort {
            standort,
            system,
            geojson,
            protokoll,
        });
    }
    Err("Umgebung überschreitet das PLAN-Referenznetz. Keine Umgebungsgebäude stillschweigend entfernt.".into())
}
