//! Fachneutraler, prüfbarer Übergang in die Ansicht. Eine Referenz ist immer an
//! einen konkreten Quellstand gebunden. Weder der Trefferschlüssel noch die
//! Position im Objektvektor gehören zur fachlichen Kennung.
//! SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
pub const FORMAT: &str = "kionov.ansicht3d/1";
pub(crate) const MAX_OBJEKTE: usize = 1_000_000;
pub(crate) const MAX_ELEMENTE: usize = 8_000_000;

/// Der Host nennt das tatsächlich vorliegende Koordinatensystem. PLAN-Rohdaten
/// mit Y nach unten und bereits normalisierte PLAN-Ableitungen unterscheiden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Herkunft {
    ZOben,
    PlanYAbwaerts,
}
impl Herkunft {
    pub fn punkt(self, [x, y, z]: Punkt) -> Punkt {
        [x, if self == Self::PlanYAbwaerts { -y } else { y }, z]
    }
    pub fn dreieck(self, p: [Punkt; 3]) -> [Punkt; 3] {
        let mut d = p.map(|q| self.punkt(q));
        if self == Self::PlanYAbwaerts {
            d.swap(1, 2)
        }
        d
    }
    pub fn winkel(self, w: f64) -> f64 {
        if self == Self::PlanYAbwaerts {
            -w
        } else {
            w
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    pub projekt: String,
    pub modell: String,
    pub revision: String,
    pub pruefwert: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(tag = "art", deny_unknown_fields)]
pub enum Quelle {
    Plan { token: String },
    Fach { modul: String, objekt: String },
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bezug {
    /// Verweis in die Quelltabelle desselben Pakets, kein Objektindex.
    pub stand: String,
    pub quelle: Quelle,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kennung {
    /// Zusammen mit layer eindeutig im Paket. Unabhängig von der Erzeugungsreihenfolge.
    pub id: String,
    pub layer: String,
    /// Optional gemeinsame Auswahl, z. B. für Bauteil und Messwerte.
    pub gruppe: String,
    pub titel: String,
    pub bezuege: Vec<Bezug>,
}
impl Gruppe for Kennung {
    fn gruppe(&self) -> &str {
        &self.gruppe
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Objekt {
    pub kennung: Kennung,
    pub dreiecke: Vec<([Punkt; 3], Rgb)>,
    pub linien: Vec<([Punkt; 2], Rgb, f32)>,
    pub punkte: Vec<(Punkt, Rgb)>,
}
impl Objekt {
    pub fn neu(kennung: Kennung) -> Self {
        Self {
            kennung,
            dreiecke: Vec::new(),
            linien: Vec::new(),
            punkte: Vec::new(),
        }
    }
}
/// Festes Koordinatensystem im Austausch. Eine eventuelle Y-Spiegelung findet
/// beim Lesen der ursprünglichen CAD-Daten statt, nie beim Zeichnen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paket {
    pub schema: String,
    pub staende: BTreeMap<String, Stand>,
    pub objekte: Vec<Objekt>,
}
impl Default for Paket {
    fn default() -> Self {
        Self {
            schema: FORMAT.into(),
            staende: BTreeMap::new(),
            objekte: Vec::new(),
        }
    }
}
fn text(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 4096 && !s.chars().any(|c| c.is_control())
}
fn gueltig(p: Punkt) -> bool {
    p.iter().all(|x| x.is_finite() && x.abs() <= 1e9)
}
impl Paket {
    pub fn pruefen(&self) -> Result<(), String> {
        if self.schema != FORMAT {
            return Err(format!("Nicht unterstütztes 3D-Format {}", self.schema));
        }
        if self.staende.is_empty() || self.objekte.is_empty() {
            return Err("Für die 3D-Ansicht fehlen Quellstand oder Geometrie.".into());
        }
        if self.objekte.len() > MAX_OBJEKTE || self.staende.len() > 16384 {
            return Err("Zu viele Objekte oder Quellstände".into());
        }
        for (key, s) in &self.staende {
            if ![key, &s.projekt, &s.modell, &s.revision, &s.pruefwert]
                .into_iter()
                .all(|t| text(t))
            {
                return Err(format!(
                    "Unvollständiger Projekt-, Modell- oder Revisionsbezug bei {key}"
                ));
            }
        }
        let mut ids = BTreeSet::new();
        let mut anzahl = 0usize;
        for o in &self.objekte {
            let k = &o.kennung;
            if !text(&k.id) || !text(&k.gruppe) || !text(&k.layer) || !ids.insert((&k.layer, &k.id))
            {
                return Err(format!(
                    "Fehlende oder mehrdeutige Kennung {} / {}",
                    k.layer, k.id
                ));
            }
            if k.bezuege.is_empty() || k.bezuege.len() > 16384 {
                return Err(format!("{} · Quellbezüge prüfen", k.id));
            }
            let mut quellen = BTreeSet::new();
            for b in &k.bezuege {
                let ok = match &b.quelle {
                    Quelle::Plan { token } => text(token),
                    Quelle::Fach { modul, objekt } => text(modul) && text(objekt),
                };
                if !ok || !self.staende.contains_key(&b.stand) || !quellen.insert(b) {
                    return Err(format!("{} · Bezug fehlt oder ist doppelt", k.id));
                }
            }
            let n = o
                .dreiecke
                .len()
                .saturating_add(o.linien.len())
                .saturating_add(o.punkte.len());
            anzahl = anzahl.saturating_add(n);
            if n == 0 || anzahl > MAX_ELEMENTE {
                return Err(format!("{} · Geometrieumfang prüfen", k.id));
            }
            if o.dreiecke.iter().any(|([a, b, c], _)| {
                ![*a, *b, *c].into_iter().all(gueltig)
                    || norm(kreuz(minus(*b, *a), minus(*c, *a))) < 1e-14
            }) || o.linien.iter().any(|([a, b], _, w)| {
                !gueltig(*a) || !gueltig(*b) || a == b || !(0.01..=24.).contains(w)
            }) || o.punkte.iter().any(|(p, _)| !gueltig(*p))
            {
                return Err(format!(
                    "{} · Entartete Geometrie, ungültige Koordinaten oder Linienbreite",
                    k.id
                ));
            }
        }
        Ok(())
    }
    /// Ableitungen nur für einen vom Host geprüften Stand anzeigen. Bei einem
    /// Revisionsvergleich müssen beide erwarteten Stände explizit vorliegen.
    pub fn abgleichen(&self, erwartet: &BTreeMap<String, Stand>) -> Result<(), String> {
        self.pruefen()?;
        if &self.staende != erwartet {
            return Err(
                "Der Bezug der 3D-Geometrie hat sich geändert. Modell neu aufbauen.".into(),
            );
        }
        Ok(())
    }
    pub fn bauen(&self, aus: &BTreeSet<String>) -> Result<Modell, String> {
        self.pruefen()?;
        Ok(self.aufbauen(aus))
    }
    pub(crate) fn aufbauen(&self, aus: &BTreeSet<String>) -> Modell {
        static LAUF: AtomicU64 = AtomicU64::new(1);
        let mut m = Modell {
            generation: LAUF.fetch_add(1, Ordering::Relaxed),
            staende: self.staende.clone(),
            ..Default::default()
        };
        for o in self
            .objekte
            .iter()
            .filter(|o| !aus.contains(&o.kennung.layer))
        {
            m.obj.push(o.kennung.clone());
            let i = m.obj.len() as u32;
            m.flaechen
                .extend(o.dreiecke.iter().map(|&(q, c)| (q, c, i)));
            m.linien
                .extend(o.linien.iter().map(|&(q, c, w)| (q, c, i, w)));
            m.marken.extend(o.punkte.iter().map(|&(p, c)| Marke {
                p,
                id: i,
                v: None,
                farbe: c,
                symbol: "·",
            }));
        }
        (m.mitte, m.mass) = grenzen(m.szene().punkte());
        m.rahmen = kamerarahmen(&m.szene());
        m
    }
}
/// Kompiliertes, unveränderliches Bildmodell. Zur Erneuerung `Paket::bauen`
/// aufrufen. Ein Modellwechsel verwirft den Tiefenpuffer und die GPU-Daten.
#[derive(Default)]
pub struct Modell {
    pub(crate) generation: u64,
    pub(crate) staende: BTreeMap<String, Stand>,
    pub(crate) obj: Vec<Kennung>,
    mitte: Punkt,
    mass: f64,
    rahmen: Vec<V>,
    flaechen: Vec<Dreieck>,
    linien: Vec<Linie>,
    marken: Vec<Marke>,
}
impl Modell {
    pub fn szene(&self) -> Szene<'_> {
        Szene {
            herkunft: Herkunft::ZOben,
            mitte: self.mitte,
            mass: self.mass,
            rahmen: &self.rahmen,
            flaechen: &self.flaechen,
            linien: &self.linien,
            marken: &self.marken,
            obj: &self.obj,
            fachfarben: false,
            direktfarbe: false,
        }
    }
    /// Kennungen der sichtbaren Objekte. Für den Rückweg den fachlichen Bezug verwenden.
    pub fn kennungen(&self) -> &[Kennung] {
        &self.obj
    }
    pub fn kennung(&self, nummer: u32) -> Option<&Kennung> {
        self.obj.get(nummer.checked_sub(1)? as usize)
    }
    pub fn quelle(&self, b: &Bezug) -> Option<&Stand> {
        self.staende.get(&b.stand)
    }
    pub fn schichten(&self) -> BTreeSet<&str> {
        self.obj.iter().map(|k| k.layer.as_str()).collect()
    }
    pub fn rahmen(&self, gruppe: &str) -> Option<(Punkt, f32)> {
        let sichtbar = |j| self.kennung(j).is_some_and(|k| k.gruppe == gruppe);
        let mut p = self
            .flaechen
            .iter()
            .filter(|q| sichtbar(q.2))
            .flat_map(|x| x.0)
            .chain(
                self.linien
                    .iter()
                    .filter(|q| sichtbar(q.2))
                    .flat_map(|x| x.0),
            )
            .chain(self.marken.iter().filter(|m| sichtbar(m.id)).map(|m| m.p))
            .peekable();
        p.peek()?;
        let (mitte, d) = grenzen(p);
        Some((mitte, d as f32 * 1.12))
    }
}
