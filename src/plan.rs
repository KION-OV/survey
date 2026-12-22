//! Eingaben kommen entweder aus dem mitgelieferten Teststand oder aus genau einer .kplan.
//! Das Original wird nie als Fachentwurf verwendet oder verändert.
mod hoehen;
use crate::kplan;
use hoehen::*;
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Bezug {
    pub projekt_id: String,
    pub revision: String,
    pub digest: String,
    pub beispiel: bool,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}
#[derive(Debug)]
pub struct Bauteil {
    pub token: String,
    pub art: String,
    pub geschoss: usize,
    pub a: Pt,
    pub b: Pt,
    pub dicke: f64,
    pub hoehe: f64,
    pub bezug: Option<String>,
}
impl Bauteil {
    pub fn laenge(&self) -> f64 {
        (self.b.x - self.a.x).hypot(self.b.y - self.a.y)
    }
    pub fn label(&self) -> String {
        format!("{} · {}", self.art, self.token)
    }
}
pub struct Plan {
    pub raummodell: ansicht3d::plan::Grundlage,
    pub raumkennung: String,
    pub path: Option<std::path::PathBuf>,
    pub name: String,
    pub bezug: Bezug,
    pub teile: Vec<Bauteil>,
    pub ebenen: Vec<String>,
    pub hoehen: Hoehen,
    pub dachkoerper: Vec<serde_json::Value>,
    pub laibungen: std::collections::BTreeMap<String, (u32, Option<f64>)>,
    pub rueckanschlag: std::collections::BTreeSet<String>,
    pub formen: std::collections::BTreeMap<String, serde_json::Value>,
    pub decken: Vec<Deckenbezug>,
    pub aktiv: usize,
}
#[derive(Deserialize)]
struct Header {
    #[serde(rename = "modelId")]
    modell: Option<String>,
    book: Book,
    levels: Vec<Vec<u32>>,
    #[serde(default)]
    other: Vec<Eintrag>,
}
#[derive(Deserialize)]
struct Book {
    #[serde(default)]
    volumes: Volumen,
    #[serde(default)]
    decken: Decken,
    meta: Meta,
    #[serde(default)]
    house: Option<Haus>,
}
#[derive(Default, Deserialize)]
struct Volumen {
    #[serde(default)]
    bodies: Vec<serde_json::Value>,
    #[serde(default)]
    forms: std::collections::BTreeMap<u32, serde_json::Value>,
}

#[derive(Default, Deserialize)]
struct Decken {
    #[serde(default)]
    liste: std::collections::BTreeMap<u32, serde_json::Value>,
}
pub struct Deckenbezug {
    pub name: String,
    pub ebene: usize,
    pub z: Option<f64>,
    pub daten: serde_json::Value,
}
impl Header {
    fn deckenbezug(&self, h: &Hoehen) -> Result<Vec<Deckenbezug>, String> {
        self.book
            .decken
            .liste
            .iter()
            .map(|(id, d)| {
                let ebene = d["ebene"]
                    .as_u64()
                    .filter(|n| *n < self.levels.len() as u64)
                    .ok_or("BIM-12 · Ebene fehlt")? as usize;
                if d["id"] != *id {
                    return Err("BIM-12 · widersprüchliche Deckenkennung".into());
                }
                let slot = format!("decke/{id}");
                let name = match self.other.iter().find(|e| e.slot == slot) {
                    Some(e) if e.kind == "SLAB" => format!("PLAN · {}", e.token),
                    Some(_) => return Err(format!("BIM-12 · Typkonflikt für {slot}")),
                    None => format!("Lokaler Fachbezug · {}/{}", self.book.meta.uid, slot),
                };
                let z = h
                    .geschosse
                    .get(ebene)
                    .and_then(|e| e.z)
                    .zip(d["unterkante"].as_f64())
                    .map(|(a, b)| a + b);
                Ok(Deckenbezug {
                    name,
                    ebene,
                    z,
                    daten: d.clone(),
                })
            })
            .collect()
    }
}
#[derive(Deserialize)]
struct Meta {
    #[serde(rename = "modelId")]
    model_id: Option<String>,
    project: String,
    uid: String,
    revision: String,
}
#[derive(Deserialize)]
struct Haus {
    active: usize,
    #[serde(default)]
    datum: Datum,
    #[serde(default)]
    levels: Vec<Stock>,
    roof: Option<Platte>,
    #[serde(default)]
    stairs: Vec<Treppe>,
}
#[derive(Deserialize, Default)]
struct Datum {
    #[serde(default)]
    ground: usize,
    #[serde(default)]
    offset: f64,
    #[serde(default)]
    planes: Vec<Arbeitsebene>,
    #[serde(default)]
    names: std::collections::BTreeMap<usize, String>,
}
#[derive(Deserialize)]
struct Teil {
    item: Element,
}
#[derive(Deserialize)]
struct Element {
    id: u32,
    kind: String,
    a: Pt,
    b: Pt,
    thick: f64,
    height: f64,
    host: u32,
    sill: Option<f64>,
    #[serde(default)]
    back_swing: bool,
}
fn art(klasse: &str) -> (&str, &str) {
    match klasse {
        "WALL" => ("wall", "Wand"),
        "DOOR" => ("door", "Tür"),
        "WINDOW" => ("window", "Fenster"),
        "LINE" => ("line", "Linie"),
        "DIM" => ("dim", "Maß"),
        "CIRCLE" => ("circle", "Kreis"),
        "AIRTERMINAL" => ("air", "Luftauslass"),
        "LIGHTFIXTURE" => ("light", "Leuchte"),
        _ => ("", "Unbekannt"),
    }
}
pub const BEISPIEL: &str = include_str!("../beispiele/PLAN-P27.json");
impl Plan {
    pub fn beispiel() -> Self {
        let d: serde_json::Value = serde_json::from_str(BEISPIEL).expect("PLAN-Beispiel");
        let s = &d["base"]["structure"];
        let mut teile = Vec::new();
        for (k, art) in [
            ("columns", "Stütze"),
            ("beams", "Träger"),
            ("roof", "Dachstab"),
            ("walls", "Wand"),
            ("slabs", "Decke"),
        ] {
            for o in s[k].as_array().expect("Baugruppe") {
                let slab = k == "slabs";
                let wert = |v: &serde_json::Value| v.as_f64().unwrap_or_default();
                let punkt = |p: &str| Pt {
                    x: wert(&o[p][0]),
                    y: wert(&o[p][1]),
                };
                let z = if slab {
                    wert(&o["topM"])
                } else {
                    wert(&o["a"][2])
                };
                let geschoss = if k == "columns" {
                    usize::from(z > 0.)
                } else {
                    usize::from(z > 4.)
                };
                teile.push(Bauteil {
                    token: o["id"].as_str().unwrap().into(),
                    art: art.into(),
                    geschoss,
                    a: punkt(if slab { "from" } else { "a" }),
                    b: punkt(if slab { "to" } else { "b" }),
                    dicke: if slab {
                        wert(&o["topM"]) - wert(&o["bottomM"])
                    } else {
                        wert(&o["bM"]).max(wert(&o["thicknessM"]))
                    },
                    hoehe: wert(&o["hM"]).max(wert(&o["topM"]) * f64::from(k == "walls")),
                    bezug: None,
                });
            }
        }
        Self {
            raummodell: ansicht3d::plan::Grundlage::beispiel(BEISPIEL),
            raumkennung: d["base"]["modelId"].as_str().unwrap_or_default().into(),
            path: None,
            name: "Campus Lindenhof".into(),
            bezug: Bezug {
                projekt_id: d["base"]["projectId"].as_str().unwrap().into(),
                revision: d["base"]["revisionId"].as_str().unwrap().into(),
                digest: d["snapshotHash"].as_str().unwrap().into(),
                beispiel: true,
            },
            teile,
            ebenen: vec!["EG".into(), "1. OG".into()],
            aktiv: 0,
            dachkoerper: vec![],
            laibungen: Default::default(),
            rueckanschlag: Default::default(),
            formen: Default::default(),
            decken: vec![],
            hoehen: Default::default(),
        }
    }
    pub fn oeffnen(path: &Path, stop: &AtomicBool) -> Result<Self, String> {
        let (bild, rev) = kplan::load(path, stop)?;
        // Das geprüfte Abbild wird genau einmal gelesen. Die Ansicht hat
        // keinen eigenen Dateizugriff und erhält nur die Objektgeometrie.
        let raummodell = ansicht3d::plan::Grundlage::kplan(
            &bild.project,
            bild.rows.iter().map(|(token, row)| ansicht3d::plan::Zeile {
                token,
                geschoss: row.floor,
                lokal: row.local,
                klasse: &row.class,
                wand: row.host.as_deref(),
                daten: &row.payload,
            }),
            rev.number,
            &rev.digest,
        );
        let h: Header = serde_json::from_slice(&bild.project)
            .map_err(|e| format!("Projektkopf unbekannt. {e}"))?;
        let raumkennung = h
            .modell
            .as_ref()
            .or(h.book.meta.model_id.as_ref())
            .unwrap_or(&h.book.meta.uid)
            .clone();
        let n = h.levels.len();
        if !(1..=512).contains(&n) || h.book.meta.uid.trim().is_empty() {
            return Err("Projekt- oder Geschosskennung fehlt.".into());
        }
        let haus = h.book.house.as_ref();
        let fallback = Datum::default();
        let aktiv = haus.map_or(0, |b| b.active);
        let datum = haus.map_or(&fallback, |b| &b.datum);
        if aktiv >= n || datum.ground >= n {
            return Err("Unbekanntes aktives Geschoss.".into());
        }
        let hoehen = Hoehen::lesen(&h, bild.rows.keys().map(String::as_str))?;
        let ebenen = (0..n)
            .map(|i| {
                datum
                    .names
                    .get(&i)
                    .cloned()
                    .unwrap_or_else(|| match i.cmp(&datum.ground) {
                        std::cmp::Ordering::Equal => "EG".into(),
                        std::cmp::Ordering::Less => format!("{}. UG", datum.ground - i),
                        std::cmp::Ordering::Greater => format!("{}. OG", i - datum.ground),
                    })
            })
            .collect();
        let mut ids = std::collections::HashSet::new();
        for (i, level) in h.levels.iter().enumerate() {
            for id in level {
                if !ids.insert((i, *id)) {
                    return Err("Doppelte Objektkennung im Geschoss.".into());
                }
            }
        }
        let decken = h.deckenbezug(&hoehen)?;
        let mut laibungen = std::collections::BTreeMap::new();
        let mut rueckanschlag = std::collections::BTreeSet::new();
        let mut formen = std::collections::BTreeMap::new();
        for (id, profil) in &h.book.volumes.forms {
            let mut rows = bild
                .rows
                .iter()
                .filter(|(_, r)| r.class == "WALL" && r.local == *id);
            let (token, _) = rows
                .next()
                .ok_or_else(|| format!("BIM-10 · Wand {id} fehlt"))?;
            if rows.next().is_some() {
                return Err(format!("BIM-10 · Wand {id} nicht eindeutig"));
            }
            if profil["key"].as_str() != Some(token.as_str())
                && !(token == &format!("item/{id}") && profil["key"] == id.to_string())
            {
                return Err(format!(
                    "BIM-10 · Profilkennung passt nicht zur Wand {token}"
                ));
            }
            formen.insert(token.clone(), profil.clone());
        }
        let mut teile = Vec::with_capacity(bild.rows.len());
        for (token, row) in &bild.rows {
            if stop.load(Ordering::Relaxed) {
                return Err("Öffnen abgebrochen.".into());
            }
            let e = serde_json::from_slice::<Teil>(&row.payload)
                .map_err(|err| format!("Objekt {token} ist unlesbar. {err}"))?
                .item;
            let (kind, typ) = art(&row.class);
            if kind.is_empty()
                || kind != e.kind
                || row.local != e.id
                || !ids.remove(&(row.floor as usize, row.local))
                || [e.a.x, e.a.y, e.b.x, e.b.y, e.height, e.thick]
                    .iter()
                    .any(|v| !v.is_finite() || v.abs() > 100_000.)
            {
                return Err(format!(
                    "Die Zuordnung oder Geometrie von {token} stimmt nicht."
                ));
            }
            if matches!(kind, "door" | "window") {
                if kind == "door" && e.back_swing {
                    rueckanschlag.insert(token.clone());
                }
                laibungen.insert(token.clone(), (row.local, e.sill));
                let wall = row
                    .host
                    .as_ref()
                    .and_then(|k| bild.rows.get(k))
                    .ok_or_else(|| format!("Wand fehlt für {token}."))?;
                if wall.floor != row.floor || wall.class != "WALL" || wall.local != e.host {
                    return Err(format!("Widersprüchliche Wand für {token}."));
                }
            }
            teile.push(Bauteil {
                token: token.clone(),
                art: typ.into(),
                geschoss: row.floor as usize,
                a: e.a,
                b: e.b,
                dicke: e.thick,
                hoehe: e.height,
                bezug: row.host.clone(),
            })
        }
        if !ids.is_empty() {
            return Err("Der Plan enthält unaufgelöste Referenzen.".into());
        }
        let meta = h.book.meta;
        Ok(Self {
            raummodell,
            raumkennung,
            path: Some(path.to_owned()),
            name: meta.project,
            bezug: Bezug {
                projekt_id: meta.uid,
                revision: format!("{} · Stand {}", meta.revision, rev.number),
                digest: rev.digest,
                beispiel: false,
            },
            ebenen,
            hoehen,
            dachkoerper: h.book.volumes.bodies,
            laibungen,
            rueckanschlag,
            formen,
            decken,
            aktiv,
            teile,
        })
    }
    pub fn anzahl(&self, typ: &str) -> usize {
        self.teile.iter().filter(|v| v.art == typ).count()
    }
    pub fn index(&self, token: &str) -> Option<usize> {
        self.teile.iter().position(|v| v.token == token)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gemeinsamer_stand() {
        let p = Plan::beispiel();
        assert_eq!(p.bezug.revision, "P27");
        assert_eq!(p.teile.len(), 111);
        assert_eq!(p.anzahl("Wand"), 2);
        assert_eq!(p.teile[p.index("UZ-04").unwrap()].laenge(), 6.);
        let request: serde_json::Value =
            serde_json::from_str(include_str!("../beispiele/uebergabe.json")).unwrap();
        assert_eq!(request["request"]["snapshotHash"], p.bezug.digest);
        assert_eq!(request["request"]["appId"], crate::profil::ID);
    }
}
