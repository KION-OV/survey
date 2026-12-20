//! Zusätzliche Darstellungsgeometrie einer Studie. Sie ist vom Messmodell
//! getrennt und kann keine Maße oder eine PLAN-Freigabe erzeugen.
use super::{Modell, Punkt};
use serde::{Deserialize, Serialize};

pub type Ort3 = [f64; 3];

pub const SCHUTZARTEN: [&str; 7] = [
    "Rollladen",
    "Jalousie",
    "Fensterladen",
    "Markise",
    "Sonnensegel",
    "Sonnenschirm",
    "Screen",
];

/// Beschreibt nur das bewegliche Bauteil. Feste Kästen, Schienen und
/// Befestigungen bleiben in beiden Sonnenstudien im Modell.
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sonnenschutz {
    pub art: String,
    pub beleg: String,
    pub bilder: Vec<usize>,
}

impl Modell {
    pub fn schutzteile(&self) -> impl Iterator<Item = (usize, &Detail, &Sonnenschutz)> {
        self.ausbau
            .iter()
            .flat_map(|a| &a.details)
            .enumerate()
            .filter_map(|(i, d)| Some((i, d, d.sonnenschutz.as_ref()?)))
    }

    pub fn schutzbericht(&self) -> Vec<serde_json::Value> {
        self.schutzteile()
            .map(|(i, d, z)| {
                serde_json::json!({
                    "index":i,"name":d.name,"art":z.art,"beleg":z.beleg,"bilder":z.bilder,
                    "versteckt":d.verdeckt,"anzahl":1+d.versatz.len()
                })
            })
            .collect()
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Ausbau {
    pub putz: String,
    pub dach: String,
    pub sockel: String,
    pub rahmen: String,
    pub holz: String,
    pub glas: String,
    pub metall: String,
    pub decke: String,
    pub boden: String,
    pub horizont: Option<f64>,
    pub ans_dach: Vec<String>,
    pub blick: Option<Punkt>,
    pub befund: String,
    pub gruppen: Vec<Gruppe>,
    pub details: Vec<Detail>,
}

/// Spätere Einträge überschreiben nur die genannten Eigenschaften.
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Gruppe {
    pub ids: Vec<String>,
    pub farbe: String,
    pub rahmen: String,
    pub laeden: String,
    pub art: String,
    pub felder: Option<u8>,
    pub oberlicht: Option<bool>,
    pub band: Option<bool>,
    pub tiefe: Option<f64>,
    pub quelle: String,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Detail {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sonnenschutz: Option<Sonnenschutz>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub staffel: String,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub kopien_staffeln: std::collections::BTreeMap<usize, String>,
    pub name: String,
    pub ebene: Option<usize>,
    pub art: String,
    pub farbe: String,
    pub punkte: Vec<Ort3>,
    pub hoehe: f64,
    pub breite: f64,
    pub abstand: f64,
    pub versatz: Vec<Ort3>,
    pub quelle: String,
    pub verdeckt: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dach: bool,
}
impl Detail {
    pub fn verschiebe(&mut self, delta: Ort3) {
        for p in &mut self.punkte {
            for k in 0..3 {
                p[k] += delta[k];
            }
        }
    }
    pub fn kopien(&self) -> impl Iterator<Item = Ort3> + '_ {
        std::iter::once([0.; 3]).chain(self.versatz.iter().copied())
    }
}
pub fn rgb(s: &str) -> Option<[u8; 3]> {
    let v = s.strip_prefix('#').unwrap_or(s);
    if v.len() != 6 || !v.is_ascii() {
        return None;
    }
    Some([
        u8::from_str_radix(&v[0..2], 16).ok()?,
        u8::from_str_radix(&v[2..4], 16).ok()?,
        u8::from_str_radix(&v[4..6], 16).ok()?,
    ])
}
impl Ausbau {
    pub fn pruefen(&self, m: &Modell) -> Result<(), String> {
        let farbe = |s: &String| s.is_empty() || rgb(s).is_some();
        if ![
            &self.putz,
            &self.dach,
            &self.sockel,
            &self.rahmen,
            &self.holz,
            &self.glas,
            &self.metall,
            &self.decke,
            &self.boden,
        ]
        .into_iter()
        .all(farbe)
        {
            return Err("Darstellung · Farbe mit sechs Hexadezimalstellen eingeben.".into());
        }
        if self.gruppen.len() > 2048
            || self.details.len() > 4000
            || self.horizont.is_some_and(|z| z.abs() > 100000.)
            || self
                .blick
                .is_some_and(|p| p[0].abs() > 360. || p[1].abs() > 90.)
        {
            return Err("Darstellung · Umfang, Geländehöhe und Blickwinkel prüfen.".into());
        }
        for g in &self.gruppen {
            if g.ids.is_empty()
                || g.ids.len() > 10000
                || ![&g.farbe, &g.rahmen, &g.laeden].into_iter().all(farbe)
                || g.felder.is_some_and(|n| !(1..=16).contains(&n))
                || g.tiefe.is_some_and(|z| !(0.0..=10.).contains(&z))
                || !matches!(
                    g.art.as_str(),
                    "" | "Glas" | "Tür" | "Tor" | "Fenster" | "Offen" | "Putz" | "Lamellen"
                )
            {
                return Err(format!(
                    "Darstellung · Zuordnung {:?}, Farbe, Typ, Laibung oder Teilung prüfen.",
                    g.ids.first()
                ));
            }
        }
        let n = super::bildbezug::bildfolge(&m.quellen).len();
        let mut gewicht = 0;
        for d in &self.details {
            if let Some(z) = &d.sonnenschutz {
                let mut bilder = std::collections::BTreeSet::new();
                if d.dach
                    || !SCHUTZARTEN.contains(&z.art.as_str())
                    || z.beleg.trim().is_empty()
                    || z.beleg.len() > 4096
                    || z.bilder
                        .iter()
                        .any(|&i| i == 0 || i > n || !bilder.insert(i))
                {
                    return Err(format!("{} · Beweglichen Sonnenschutz mit Art, Beleg und gültigen Bildnummern prüfen. Dachdetails bleiben fest.",d.name));
                }
            }
            let voll = match d.art.as_str() {
                "Quader" => {
                    d.punkte.len() == 2
                        && (0..3).all(|k| (d.punkte[0][k] - d.punkte[1][k]).abs() > 1e-6)
                }
                "Platte" => {
                    d.punkte.len() >= 3
                        && d.hoehe > 0.
                        && super::ring_ok(
                            &d.punkte.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>(),
                        )
                }
                "Stab" | "Rohr" => d.punkte.len() >= 2 && d.breite > 0.,
                "Brüstung" | "Geländer" | "Glasgeländer" | "Holzgeländer" | "Handlauf" => {
                    d.punkte.len() >= 2 && d.hoehe > 0. && d.breite > 0.
                }
                "Fläche" => d.punkte.len() >= 3,
                _ => false,
            };
            if !voll
                || !farbe(&d.farbe)
                || d.ebene.is_some_and(|i| i >= m.ebenen.len())
                || d.punkte.len() > 256
                || d.versatz.len() > 256
                || d.punkte
                    .iter()
                    .chain(&d.versatz)
                    .flatten()
                    .any(|v| !v.is_finite() || v.abs() > 100000.)
                || [d.hoehe, d.breite, d.abstand]
                    .iter()
                    .any(|v| !v.is_finite() || !(0.0..=10000.).contains(v))
                || d.name.trim().is_empty()
                || d.quelle.trim().is_empty()
            {
                return Err(format!(
                    "{} · Typ {}, Punkte, Abmessungen, Farbwert und Herkunft prüfen.",
                    d.name, d.art
                ));
            }
            gewicht += d.punkte.len() * (1 + d.versatz.len());
            if gewicht > 30000 {
                return Err("Zu viele Wiederholungen in der Detaildarstellung.".into());
            }
        }
        Ok(())
    }
    pub fn skalieren(&mut self, f: f64) {
        if let Some(z) = &mut self.horizont {
            *z *= f;
        }
        for g in &mut self.gruppen {
            if let Some(z) = &mut g.tiefe {
                *z *= f;
            }
        }
        for d in &mut self.details {
            for p in d.punkte.iter_mut().chain(&mut d.versatz).flatten() {
                *p *= f;
            }
            d.hoehe *= f;
            d.breite *= f;
            d.abstand *= f;
        }
    }
    pub fn stil(&self, id: &str, typ: &str, ebene: usize) -> Gruppe {
        let floor = format!("@{ebene}");
        let mut w = Gruppe::default();
        for g in &self.gruppen {
            if !g
                .ids
                .iter()
                .any(|s| s == id || s == typ || s == "*" || s == &floor)
            {
                continue;
            }
            if !g.farbe.is_empty() {
                w.farbe.clone_from(&g.farbe);
            }
            if !g.art.is_empty() {
                w.art.clone_from(&g.art);
            }
            if !g.rahmen.is_empty() {
                w.rahmen.clone_from(&g.rahmen);
            }
            if !g.laeden.is_empty() {
                w.laeden.clone_from(&g.laeden);
            }
            w.felder = g.felder.or(w.felder);
            w.tiefe = g.tiefe.or(w.tiefe);
            w.oberlicht = g.oberlicht.or(w.oberlicht);
            w.band = g.band.or(w.band);
        }
        w
    }
}
