//! Der Fachinhalt der mobilen Aufnahme wird als unveränderliche Revision geführt.
//! Dateinamen sind reine Anzeigetexte. Das Depot verwendet ausschließlich SHA-256.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
pub(crate) mod depot;
pub(crate) mod transfer;
pub type Result<T> = std::result::Result<T, String>;
pub const MAX_META: usize = 16 * 1024 * 1024;
pub const MAX_MEDIA: u64 = 128 * 1024 * 1024 * 1024;
pub const MAX_ITEMS: usize = 10_000;
pub const BLOCK: usize = 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Site,
    Facade,
    Level,
    Room,
    Link,
    Stair,
    Roof,
    Plant,
    Detail,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    N,
    E,
    S,
    W,
    Up,
    Down,
    Unknown,
}
impl Side {
    pub fn label(self) -> &'static str {
        match self {
            Self::N => "Nord",
            Self::E => "Ost",
            Self::S => "Süd",
            Self::W => "West",
            Self::Up => "Oben",
            Self::Down => "Unten",
            Self::Unknown => "Richtung offen",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    File,
    Picker,
    Camera,
    Recovered,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Scale,
    Control,
    Detail,
    Fabrication,
}
impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Self::Scale => "Skalierung",
            Self::Control => "Gebäudekontrolle",
            Self::Detail => "Anschlussdetail",
            Self::Fabrication => "Fertigungsmaß",
        }
    }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub parent: Option<String>,
    pub to: Option<String>,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capture {
    pub id: String,
    pub area: String,
    pub side: Side,
    pub name: String,
    pub ext: String,
    pub bytes: u64,
    pub checksum: String,
    pub captured: u64,
    pub source: Source,
    pub width: u32,
    pub height: u32,
    pub sharpness: Option<f64>,
    // Relativer Zeitstempel in ms, drei Orientierungswinkel und Beschleunigung mit Schwerkraft.
    pub motion: Vec<[Option<f64>; 7]>,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measure {
    pub id: String,
    pub area: String,
    pub role: Role,
    pub a: String,
    pub b: String,
    pub mm: f64,
    pub sigma: f64,
    pub evidence: String,
    pub image: Option<String>,
    pub recorded: u64,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub revision: u64,
    pub changed: u64,
    pub areas: Vec<Place>,
    pub captures: Vec<Capture>,
    pub controls: Vec<Measure>,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    pub data: Manifest,
    pub hashes: BTreeMap<String, String>,
}

// Während des Zeichnens teilen Vorschau und Verlauf die großen Sensordaten.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Library(Vec<Arc<Study>>);
impl Serialize for Library {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.collect_seq(self.0.iter().map(Arc::as_ref))
    }
}
impl<'de> Deserialize<'de> for Library {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        Ok(Self(
            Vec::<Study>::deserialize(d)?
                .into_iter()
                .map(Arc::new)
                .collect(),
        ))
    }
}
fn label(s: &str, n: usize) -> bool {
    !s.is_empty()
        && s.trim() == s
        && s.chars().count() <= n
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
fn normal(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
pub fn valid_hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
}
fn stamp(v: u64) -> bool {
    (1..=8640000000000000).contains(&v)
}
const BAD: &str = "Ungültige Angaben im Aufnahmeprojekt.";
const INVALID_LOCATION: &str = "Ein Ort oder der Verweis auf einen anderen Ort ist ungültig.";
impl Manifest {
    pub fn place(&self, area: &str) -> String {
        let mut path = vec![];
        let mut id = Some(area);
        for _ in 0..13 {
            let Some(u) = id else { break };
            let Some(a) = self.areas.iter().find(|a| a.id == u) else {
                break;
            };
            path.push(a.name.as_str());
            id = a.parent.as_deref();
        }
        path.reverse();
        path.join(" / ")
    }
    pub fn total(&self) -> u64 {
        self.captures
            .iter()
            .fold(0u64, |sum, f| sum.saturating_add(f.bytes))
    }
    pub fn validate(&self) -> Result<()> {
        if self.version != 1
            || self.revision == 0
            || self.revision > 9_007_199_254_740_991
            || !stamp(self.changed)
            || !label(&self.name, 100)
            || self.areas.is_empty()
            || self.areas.len() > 2048
            || self.captures.len() > MAX_ITEMS
            || self.controls.len() > MAX_ITEMS
            || self.total() > MAX_MEDIA
        {
            return Err(BAD.into());
        }
        let mut ids = BTreeSet::new();
        for s in std::iter::once(&self.id)
            .chain(self.areas.iter().map(|a| &a.id))
            .chain(self.captures.iter().map(|a| &a.id))
            .chain(self.controls.iter().map(|a| &a.id))
        {
            if !valid_hex(s, 32) || !ids.insert(s) {
                return Err("Kennungen im Aufnahmeprojekt müssen eindeutig sein.".into());
            }
        }
        let by: BTreeMap<_, _> = self.areas.iter().map(|a| (&a.id, a)).collect();
        let mut places = BTreeSet::new();
        for a in &self.areas {
            if !label(&a.name, 100) || !places.insert((&a.parent, normal(&a.name))) {
                return Err(INVALID_LOCATION.into());
            }
            let mut here = a;
            let mut level = 0;
            while let Some(ref parent) = here.parent {
                level += 1;
                here = by.get(parent).ok_or(INVALID_LOCATION)?;
                if level > 12 || here.kind == Kind::Link {
                    return Err(INVALID_LOCATION.into());
                }
            }
            if a.kind == Kind::Link {
                let to =
                    a.to.as_ref()
                        .and_then(|u| by.get(u))
                        .ok_or(INVALID_LOCATION)?;
                if a.parent.is_none() || a.to == a.parent || to.kind == Kind::Link {
                    return Err(INVALID_LOCATION.into());
                }
            } else if a.to.is_some() {
                return Err(INVALID_LOCATION.into());
            }
        }
        let mut blobs = BTreeSet::new();
        let mut refs = BTreeMap::new();
        for f in &self.captures {
            if !by.contains_key(&f.area)
                || !label(&f.name, 255)
                || f.bytes == 0
                || !stamp(f.captured)
                || !valid_hex(&f.checksum, 64)
                || !blobs.insert(&f.checksum)
                || !matches!(
                    f.ext.as_str(),
                    "jpg"
                        | "jpeg"
                        | "png"
                        | "heic"
                        | "heif"
                        | "mp4"
                        | "mov"
                        | "webm"
                        | "e57"
                        | "las"
                        | "laz"
                        | "ply"
                        | "xyz"
                )
                || f.width > 250_000
                || f.height > 250_000
                || f.sharpness.is_some_and(|s| !(0.0..=1.0e7).contains(&s))
                || f.motion.len() > 6000
            {
                return Err("Datei, Dateityp oder Prüfsumme der Aufnahme ist ungültig.".into());
            }
            refs.insert(&f.id, &f.area);
            let mut previous = -1.;
            for row in &f.motion {
                let t = row[0].ok_or(BAD)?;
                if !row.iter().flatten().all(|v| v.abs() < 1e9)
                    || t.fract() != 0.
                    || t < 0.
                    || t < previous
                {
                    return Err("Die Zeitfolge der Sensordaten ist ungültig.".into());
                }
                previous = t;
            }
        }
        let mut segments = BTreeSet::new();
        for c in &self.controls {
            let mut pair = [normal(&c.a), normal(&c.b)];
            pair.sort();
            if !by.contains_key(&c.area)
                || !label(&c.a, 100)
                || !label(&c.b, 100)
                || !label(&c.evidence, 250)
                || pair[0] == pair[1]
                || !segments.insert((&c.area, pair))
                || !stamp(c.recorded)
                || !(0.1..=1.0e7).contains(&c.mm)
                || !(0.001..=100000.).contains(&c.sigma)
                || c.sigma > c.mm
                || c.image
                    .as_ref()
                    .is_some_and(|i| refs.get(i).copied() != Some(&c.area))
            {
                return Err("Messstrecken, Unsicherheit und Zuordnung der Belege prüfen.".into());
            }
        }
        Ok(())
    }
}
impl Study {
    pub fn validate(&self) -> Result<()> {
        self.data.validate()?;
        if self.hashes.len() != self.data.captures.len()
            || !self
                .data
                .captures
                .iter()
                .all(|f| self.hashes.get(&f.id).is_some_and(|h| valid_hex(h, 64)))
        {
            return Err("Mindestens eine Aufnahme hat keinen gültigen Depotverweis.".into());
        }
        Ok(())
    }
}
impl Library {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn entries(&self) -> &[Arc<Study>] {
        &self.0
    }
    pub fn matching(&self, m: &Manifest) -> Option<usize> {
        self.0
            .iter()
            .position(|v| v.data.id == m.id && v.data.revision == m.revision)
    }
    pub fn validate(&self) -> Result<()> {
        if self.0.len() > 512 {
            return Err("Zu viele Aufnahmestände in diesem Projekt.".into());
        }
        let mut identities = BTreeSet::new();
        let mut content = BTreeMap::new();
        let mut originals = BTreeMap::new();
        for s in &self.0 {
            s.validate()?;
            if !identities.insert((&s.data.id, s.data.revision)) {
                return Err("Doppelte Aufnahmerevision.".into());
            }
            for f in &s.data.captures {
                let hash = &s.hashes[&f.id];
                if originals
                    .insert((&s.data.id, &f.id), hash)
                    .is_some_and(|old| old != hash)
                {
                    return Err("Diese Medienkennung verweist bereits auf ein anderes Original. Ersatzaufnahme mit eigener Kennung erfassen.".into());
                }
                let data = (&f.checksum, f.bytes);
                if content
                    .insert(&s.hashes[&f.id], data)
                    .is_some_and(|old| old != data)
                {
                    return Err("Widersprüchliche Beleggrößen oder Prüfsummen.".into());
                }
            }
        }
        Ok(())
    }
    pub fn with(&self, study: Study) -> Result<(Self, usize)> {
        if let Some(ix) = self.matching(&study.data) {
            if *self.0[ix] != study {
                return Err("Ein anderer Belegsatz hat bereits dieselbe Projektrevision.".into());
            }
            return Ok((self.clone(), ix));
        }
        let mut next = self.clone();
        let ix = next.len();
        next.0.push(Arc::new(study));
        next.validate()?;
        Ok((next, ix))
    }
}
