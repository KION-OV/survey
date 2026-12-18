//! Lesende Ableitung aus dem Projektkopf von PLAN Format 2.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub(super) struct Eintrag {
    pub(super) slot: String,
    pub(super) kind: String,
    pub(super) token: String,
}
#[derive(Deserialize)]
pub(super) struct Arbeitsebene {
    label: String,
    anchor: Option<usize>,
    offset: f64,
}
#[derive(Deserialize, Serialize, Default, Clone)]
pub struct Platte {
    #[serde(default)]
    pub outline: Vec<Pt>,
    pub slab: Option<f64>,
    pub finish: Option<f64>,
}
impl Platte {
    pub fn tiefe(&self) -> Option<f64> {
        let (d, f) = (self.slab?, self.finish?);
        (d > 0. && f >= 0. && (d + f).is_finite()).then_some(d + f)
    }
}
#[derive(Deserialize)]
pub(super) struct Stock {
    clear: Option<f64>,
    plate: Option<Platte>,
}
#[derive(Deserialize)]
pub(super) struct Treppe {
    lower: usize,
    start: Pt,
    end: Pt,
    width: f64,
    margin: f64,
    rises: usize,
    covered: usize,
}
impl Treppe {
    fn loch(&self) -> Result<Vec<Pt>, String> {
        let dx = self.end.x - self.start.x;
        let dy = self.end.y - self.start.y;
        let len = dx.hypot(dy);
        if !(len > 1e-8
            && self.width > 0.
            && self.margin >= 0.
            && self.rises >= 2
            && self.covered < self.rises - 1)
        {
            return Err("Treppenöffnung ist nicht eindeutig.".into());
        }
        let t = self.covered as f64 / (self.rises - 1) as f64;
        let r = (self.width / 2. + self.margin) / len;
        let a = Pt {
            x: self.start.x + t * dx + dy * r,
            y: self.start.y + t * dy - dx * r,
        };
        let b = Pt {
            x: self.end.x - dy * r,
            y: self.end.y + dx * r,
        };
        Ok(vec![a, Pt { x: b.x, y: a.y }, b, Pt { x: a.x, y: b.y }])
    }
}
#[derive(Default, Serialize)]
pub struct Ebene {
    pub z: Option<f64>,
    pub clear: Option<f64>,
    pub plate: Option<Platte>,
    pub storey: Option<String>,
    pub slab: Option<String>,
    pub covering: Option<String>,
    pub holes: Vec<Vec<Pt>>,
}
#[derive(Default, Serialize)]
pub struct Hoehen {
    pub geschosse: Vec<Ebene>,
    pub dach: Option<Platte>,
    pub dach_token: Option<String>,
    pub arbeit: Vec<(String, Option<f64>)>,
    pub zuordnung: Option<String>,
}
impl Hoehen {
    pub(super) fn lesen<'a>(
        h: &Header,
        objekte: impl Iterator<Item = &'a str>,
    ) -> Result<Self, String> {
        let n = h.levels.len();
        let haus = h.book.house.as_ref();
        let mut tokens = objekte.collect::<BTreeSet<_>>();
        let mut slots = BTreeMap::new();
        for e in &h.other {
            if e.token.trim().is_empty()
                || !tokens.insert(&e.token)
                || slots.insert(e.slot.as_str(), e).is_some()
            {
                return Err("Doppelte PLAN-Kennung oder uneindeutiger Objektplatz.".into());
            }
        }
        let mut result = Self::default();
        let mut fehler = Vec::new();
        let mut token = |slot: &str, typ: &str| -> Option<String> {
            if h.other.is_empty() {
                return None;
            }
            match slots.remove(slot) {
                Some(e) if e.kind == typ => Some(e.token.clone()),
                _ => {
                    fehler.push(slot.to_owned());
                    None
                }
            }
        };
        let stocks = haus.map_or(&[][..], |b| b.levels.as_slice());
        if !stocks.is_empty() && stocks.len() != n {
            return Err("Geschosslisten in PLAN widersprechen sich.".into());
        }
        for i in 0..n {
            let f = stocks.get(i);
            let plate = f.and_then(|v| v.plate.clone());
            let mut e = Ebene {
                clear: f.and_then(|v| v.clear).filter(|v| *v > 0.),
                storey: token(&format!("storey/{i}"), "BUILDINGSTOREY"),
                ..Default::default()
            };
            if haus.is_some() {
                e.slab = token(&format!("slab/{i}"), "SLAB");
                if plate
                    .as_ref()
                    .and_then(|p| p.finish)
                    .is_some_and(|v| v > 0.)
                {
                    e.covering = token(&format!("floor/{i}"), "COVERING");
                }
            }
            e.plate = plate;
            result.geschosse.push(e);
        }
        if let Some(b) = haus {
            result.dach = b.roof.clone();
            result.dach_token = token("roof-slab", "SLAB");
            let ground = b.datum.ground;
            if ground >= n || b.datum.offset.abs() > 10000. {
                return Err("PLAN-Höhenbezug ungültig.".into());
            }
            for i in 0..n {
                // Wie House::z immer in aufsteigender Reihenfolge summieren.
                let dz = (ground.min(i)..ground.max(i))
                    .map(|k| {
                        Some(
                            stocks.get(k)?.clear.filter(|h| *h > 0.)?
                                + stocks.get(k + 1)?.plate.as_ref()?.tiefe()?,
                        )
                    })
                    .sum::<Option<f64>>();
                result.geschosse[i].z = dz
                    .map(|d| b.datum.offset + if i < ground { -d } else { d })
                    .filter(|v| v.is_finite());
            }
            for s in &b.stairs {
                if s.lower >= n - 1 {
                    return Err("Treppe ohne oberes Geschoss.".into());
                }
                result.geschosse[s.lower + 1].holes.push(s.loch()?);
            }
            for a in &b.datum.planes {
                let z = match a.anchor {
                    Some(i) => result
                        .geschosse
                        .get(i)
                        .and_then(|f| f.z)
                        .map(|z| z + a.offset),
                    None => Some(a.offset),
                };
                result.arbeit.push((a.label.clone(), z));
            }
        } else if n == 1 {
            // Die einzelne PLAN-Zeichnung ohne Haus hat laut scanimport::select EG auf Projektnull.
            result.geschosse[0].z = Some(0.);
        }
        for slot in slots.keys() {
            if ["storey/", "slab/", "floor/"]
                .iter()
                .any(|prefix| slot.starts_with(prefix))
                || *slot == "roof-slab"
            {
                fehler.push(slot.to_string());
            }
        }
        if !fehler.is_empty() {
            result.zuordnung = Some(format!(
                "Fehlende oder falsche PLAN-Zuordnung für {}",
                fehler.join(", ")
            ))
        }
        Ok(result)
    }
}
impl Plan {
    pub fn ebene(&self, name: &str) -> Option<&Ebene> {
        let mut ids = self
            .ebenen
            .iter()
            .enumerate()
            .filter(|(_, s)| s.as_str() == name);
        let (ix, _) = ids.next()?;
        if ids.next().is_some() || name.trim().is_empty() {
            return None;
        }
        self.hoehen.geschosse.get(ix)
    }
    pub fn ebenentext(&self, ix: usize) -> String {
        let name = &self.ebenen[ix];
        if self.bezug.beispiel {
            return name.clone();
        }
        match self.hoehen.geschosse.get(ix).and_then(|v| v.z) {
            Some(z) => format!("{name} · Z {z:+.3} m"),
            None => format!("{name} · Z offen"),
        }
    }
    pub fn wandbezug(&self, name: &str, z: f64, height: f64) -> Result<(), String> {
        if self.bezug.beispiel {
            return Ok(());
        }
        if let Some(err) = &self.hoehen.zuordnung {
            return Err(err.clone());
        }
        let e = self
            .ebene(name)
            .ok_or("Zielgeschoss fehlt oder ist nicht eindeutig.")?;
        let base =
            e.z.ok_or("PLAN-Fußbodenhöhe offen. Höhenbezug und Aufbau in PLAN prüfen.")?;
        if (z - base).abs() > 0.001 {
            return Err(format!(
                "Wandfuß weicht um {:+.2} mm von {name} ab. Geschoss und Einpassung prüfen.",
                (z - base) * 1000.
            ));
        }
        if e.clear.is_some_and(|h| height > h + 1e-7) {
            return Err(format!("Wand überschreitet die lichte Höhe von {name}."));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geschossbezug() {
        let mut raw = serde_json::json!({"book":{"meta":{"project":"Test","uid":"Test","revision":"R"},
 "house":{"active":1,"datum":{"ground":1,"offset":0.55,"names":{"1":"Hof"}},
 "levels":[{"clear":2.5},{"clear":3.0,"plate":{"slab":0.24,"finish":0.11}},{"clear":2.6,"plate":{"slab":0.28,"finish":0.08}}],
 "stairs":[{"lower":0,"start":{"x":0.,"y":0.},"end":{"x":3.,"y":0.},"width":1.,"rises":11,"covered":2,"margin":0.1}]}},
 "levels":[[],[],[]]});
        let read = |v: &serde_json::Value| {
            Hoehen::lesen(
                &serde_json::from_value::<Header>(v.clone()).unwrap(),
                std::iter::empty(),
            )
        };
        let h = read(&raw).unwrap();
        for (e, z) in h.geschosse.iter().zip([-2.30, 0.55, 3.91]) {
            assert!((e.z.unwrap() - z).abs() < 1e-8);
        }
        assert_eq!(h.geschosse[0].holes.len(), 0);
        assert!((h.geschosse[1].holes[0][0].x - 0.6).abs() < 1e-8);
        let mut plan = Plan::beispiel();
        plan.bezug.beispiel = false;
        plan.ebenen = vec!["UG".into(), "Hof".into(), "OG".into()];
        plan.hoehen = h;
        assert!(plan.wandbezug("Hof", 0.5509, 2.8).is_ok());
        assert!(plan.wandbezug("Hof", 0.5511, 2.8).is_err());
        assert!(plan.wandbezug("Hof", 0.55, 3.1).is_err());
        raw["book"]["house"]["levels"][2]["plate"]["finish"] = serde_json::Value::Null;
        assert_eq!(read(&raw).unwrap().geschosse[2].z, None);
        raw["other"] =
            serde_json::json!([{"slot":"storey/1","kind":"BUILDINGSTOREY","token":"permanent"}]);
        let partial = read(&raw).unwrap();
        assert_eq!(partial.geschosse[1].storey.as_deref(), Some("permanent"));
        assert!(partial.zuordnung.is_some());
        raw["other"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"slot":"slab/0","kind":"SLAB","token":"permanent"}));
        assert!(read(&raw).is_err());
    }
}
