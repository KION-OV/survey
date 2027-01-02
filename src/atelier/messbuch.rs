//! Unabhängige Messungen eines eigenen Aufmaßes. Eine gefüllte Zahl in der
//! Zeichnung trägt allein keinen Messstatus. Prüfergebnisse werden immer aus
//! Modell, Beobachtungen und aktuellen Bezugspunkten abgeleitet.
pub(crate) mod bildmass;
pub(crate) mod strecke;
use super::{Modell, Wand};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

type R<T> = Result<T, String>;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Buch {
    pub reihen: Vec<Reihe>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bildmasse: Vec<bildmass::Bildmass>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Import {
    pub objekt: String,
    pub lauf: String,
    pub stand: String,
    pub wand: String,
    pub oeffnungen: BTreeMap<String, String>,
    pub bezug: String,
    pub stand_zeichnung: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vorher: Option<Wand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platte_vorher: Option<super::Flaeche>,
    #[serde(default)]
    pub platte: bool,
    #[serde(default)]
    pub zurueckgenommen: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Ziel {
    Wand(String),
    Dicke(String),
    Lage(String),
    Oeffnung(String, String),
    Ebene(String),
    Versatz(String),
    Dach(usize),
    Platte(usize),
    Treppe(usize),
    Aufbau(String),
    Abschluss,
    Teilgeschoss(usize),
    Dachfenster(usize, usize),
    Strecke(Box<strecke::Strecke>),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub(crate) enum Methode {
    #[default]
    Offen,
    Feld,
    Instrument,
    Scan,
    Rekonstruktion,
    Plan,
    Bild,
}
impl Methode {
    pub const ALLE: [Self; 7] = [
        Self::Offen,
        Self::Feld,
        Self::Instrument,
        Self::Scan,
        Self::Rekonstruktion,
        Self::Plan,
        Self::Bild,
    ];
    pub fn text(self) -> &'static str {
        match self {
            Self::Offen => "Herkunft wählen",
            Self::Feld => "Vor Ort gemessen",
            Self::Instrument => "Vermessung",
            Self::Scan => "Eingepasster Scan",
            Self::Rekonstruktion => "Rekonstruktion",
            Self::Plan => "Planangabe",
            Self::Bild => "Bildannahme",
        }
    }
    fn gemessen(self) -> bool {
        matches!(self, Self::Feld | Self::Instrument | Self::Scan)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Beleg {
    pub methode: Methode,
    pub quelle: String,
    pub kontrolle: String,
    pub genauigkeit_mm: Option<f64>,
    pub kontrollgenauigkeit_mm: Option<f64>,
    pub grenze_mm: Option<f64>,
    pub notiz: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Werte {
    pub messung: Option<f64>,
    pub kontrolle: Option<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mobilbezug {
    pub auftrag: String,
    pub messung: String,
    pub kontrolle: String,
    pub digest: String,
    pub veraltet: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Reihe {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mobil: Option<Mobilbezug>,
    pub ziel: Ziel,
    pub beleg: Beleg,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub einzel: Vec<Option<Beleg>>,
    pub werte: Vec<Werte>,
    /// Festgehaltener Modellwert je Feld und Bezug zum Zeitpunkt der Eingabe.
    pub zeichnung: Vec<Option<f64>>,
    pub bezug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub punkte: Option<Box<strecke::Punktpaar>>,
    pub zeit_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Status {
    Konflikt,
    Veraendert,
    Fehlt,
    Unbelegt,
    Annahme,
    Kontrolle,
    Unsicherheit,
    Geprueft,
}
impl Status {
    pub fn text(self) -> &'static str {
        match self {
            Self::Fehlt => "Maß fehlt",
            Self::Unbelegt => "Beleg fehlt",
            Self::Annahme => "Annahme",
            Self::Kontrolle => "Kontrolle fehlt",
            Self::Unsicherheit => "Genauigkeit prüfen",
            Self::Konflikt => "Abweichung",
            Self::Veraendert => "Stand geändert",
            Self::Geprueft => "Maß geprüft",
        }
    }
    pub fn schritt(self) -> &'static str {
        match self{
            Self::Fehlt=>"Fehlendes Maß erfassen und vor der Übernahme in der Zeichnung prüfen.",
            Self::Unbelegt=>"Messwert und Belegkennung hinzufügen.",
            Self::Annahme=>"Planangabe oder Bildannahme vor Ort nachmessen.",
            Self::Kontrolle=>"Unabhängige Kontrollmessung mit eigener Kennung ergänzen.",
            Self::Unsicherheit=>"Messunsicherheiten und zulässige Abweichung prüfen. Falls nötig genauer nachmessen.",
            Self::Konflikt=>"Referenz und beide Messungen abgleichen. Keine automatische Mittelung.",
            Self::Veraendert=>"Geänderten Bezug am Bauteil prüfen. Alte Messung erneut bestätigen oder neu messen.",
            Self::Geprueft=>"Innerhalb der eingetragenen Grenze. Weitere Maße separat prüfen.",
        }
    }
}

impl Ziel {
    pub fn namen(&self) -> &'static [&'static str] {
        match self {
            Self::Wand(_) => &["Länge", "Höhe"],
            Self::Dicke(_) => &["Wanddicke"],
            Self::Lage(_) => &["A · X", "A · Y", "A · Z", "B · X", "B · Y", "B · Z"],
            Self::Oeffnung(..) => &["Abstand ab A", "Brüstung", "Breite", "Höhe"],
            Self::Ebene(_) => &["Fußbodenhöhe", "Lichte Höhe"],
            Self::Versatz(_) => &["Höhenversatz"],
            Self::Dach(_) => &[
                "Traufhöhe",
                "Dachstärke",
                "Länge lokal X",
                "Länge lokal Y",
                "Anstieg",
            ],
            Self::Platte(_) => &["Höhenlage", "Plattendicke"],
            Self::Treppe(_) => &["Laufbreite", "Länge im Grundriss"],
            Self::Aufbau(_) => &["Rohdecke", "Aufbau gesamt", "Estrich", "Belag"],
            Self::Abschluss => &["Plattendicke"],
            Self::Teilgeschoss(_) => &["Höhenlage"],
            Self::Dachfenster(..) => &["Abstand X", "Abstand Y", "Breite in X", "Breite in Y"],
            Self::Strecke(s) => match s.art {
                strecke::Art::Grundriss => &["Horizontal"],
                strecke::Art::Raum => &["Raumstrecke"],
                strecke::Art::Hoehe => &["Höhe B − A"],
                strecke::Art::X => &["X · B − A"],
                strecke::Art::Y => &["Y · B − A"],
            },
        }
    }
    pub fn titel(&self) -> String {
        self.titel_fuer(crate::sprache::Sprache::De)
    }
    pub fn anzeige(&self) -> String {
        self.titel_fuer(crate::sprache::aktiv())
    }
    pub(crate) fn titel_fuer(&self, sprache: crate::sprache::Sprache) -> String {
        match self {
            Self::Wand(id) => crate::sprache::satz!(sprache, "{id} · Wandmaße"),
            Self::Dicke(id) => crate::sprache::satz!(sprache, "{id} · Dicke"),
            Self::Lage(id) => crate::sprache::satz!(sprache, "{id} · Vorderkante A–B"),
            Self::Oeffnung(id, o) => crate::sprache::satz!(sprache, "{o} · Öffnung in {id}"),
            Self::Ebene(e) => crate::sprache::satz!(sprache, "Geschoss · {e}"),
            Self::Versatz(e) => crate::sprache::satz!(sprache, "Gebäudeteil · {e}"),
            Self::Dach(n) => crate::sprache::satz!(sprache, "Dach {}", n.saturating_add(1)),
            Self::Platte(n) => crate::sprache::satz!(sprache, "Platte {}", n.saturating_add(1)),
            Self::Treppe(n) => crate::sprache::satz!(sprache, "Treppe {}", n.saturating_add(1)),
            Self::Aufbau(e) => crate::sprache::satz!(sprache, "Deckenaufbau · {e}"),
            Self::Abschluss => crate::sprache::durch("Abschlussplatte", sprache).into(),
            Self::Teilgeschoss(n) => {
                crate::sprache::satz!(sprache, "Teilgeschoss {}", n.saturating_add(1))
            }
            Self::Dachfenster(i, j) => crate::sprache::satz!(
                sprache,
                "Dach {} · Aussparung {}",
                i.saturating_add(1),
                j.saturating_add(1)
            ),
            Self::Strecke(s) => s.titel(),
        }
    }
    pub fn wand(&self) -> Option<&str> {
        match self {
            Self::Wand(w) | Self::Dicke(w) | Self::Lage(w) | Self::Oeffnung(w, _) => Some(w),
            _ => None,
        }
    }
    pub fn objekt(&self) -> Option<&str> {
        if let Self::Oeffnung(_, o) = self {
            Some(o)
        } else {
            self.wand()
        }
    }
    pub fn bearbeitbar(&self, n: usize) -> bool {
        match self {
            Self::Lage(_) | Self::Strecke(_) => false,
            Self::Dach(_) => n <= 1,
            Self::Treppe(_) => n == 0,
            _ => true,
        }
    }
    fn zulaessig(&self, n: usize, v: f64) -> bool {
        v.is_finite()
            && v.abs() <= 100000.
            && match self {
                Self::Lage(_) | Self::Versatz(_) | Self::Teilgeschoss(_) => true,
                Self::Dachfenster(..) if n < 2 => true,
                Self::Aufbau(_) if n >= 2 => v >= 0.,
                Self::Strecke(s) => s.art.vorzeichen() || v >= 0.,
                Self::Ebene(_) | Self::Platte(_) | Self::Dach(_) if n == 0 => true,
                Self::Oeffnung(..) if n < 2 => v >= 0.,
                Self::Dach(_) if n == 4 => v >= 0.,
                _ => v > 0.,
            }
    }
}

pub(crate) fn digest(v: &impl Serialize) -> String {
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(v).expect("serialisierbare Messwerte"))
    )
}
fn kennung(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn text_ok(s: &str, n: usize) -> bool {
    s.len() <= n && !s.chars().any(|c| c.is_control() && c != '\n' && c != '\t')
}
fn hash_ok(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
impl Buch {
    pub fn leer(&self) -> bool {
        self.reihen.is_empty() && self.bildmasse.is_empty()
    }
    pub fn reserviert(&self, id: &str) -> bool {
        self.bildmasse
            .iter()
            .any(|b| b.ziel.objekt() == Some(id) || b.ziel.wand() == Some(id))
            || self.reihen.iter().any(|r| {
                r.ziel.objekt() == Some(id)
                    || r.ziel.wand() == Some(id)
                    || matches!(&r.ziel,Ziel::Strecke(s) if s.hat(id))
            })
    }
    pub fn letzte(&self, z: &Ziel) -> Option<&Reihe> {
        self.reihen.iter().rev().find(|r| r.ziel == *z)
    }
}

impl Reihe {
    pub fn fuer(&self, k: usize) -> &Beleg {
        self.einzel
            .get(k)
            .and_then(Option::as_ref)
            .unwrap_or(&self.beleg)
    }
    pub fn kennung(&self, kontrolle: bool) -> String {
        let mut namen = vec![];
        for k in 0..self.werte.len() {
            let b = self.fuer(k);
            let name = if kontrolle {
                b.kontrolle.trim()
            } else {
                b.quelle.trim()
            };
            if !name.is_empty() && !namen.contains(&name) {
                namen.push(name);
            }
        }
        namen.join(" / ")
    }
    fn beleg_pruefen(&self, b: &Beleg) -> R<()> {
        if kennung(&b.quelle).is_empty() || b.methode == Methode::Offen {
            return Err("Art und eindeutige Kennung der Messung angeben.".into());
        }
        if !text_ok(&b.quelle, 240)
            || !text_ok(&b.kontrolle, 240)
            || !text_ok(&b.notiz, 4000)
            || !hash_ok(&self.bezug)
        {
            return Err("Belegkennungen und Notiz prüfen.".into());
        }
        if !b.kontrolle.trim().is_empty() && kennung(&b.quelle) == kennung(&b.kontrolle) {
            return Err("Die Kontrolle benötigt einen unabhängigen Beleg.".into());
        }
        if [b.genauigkeit_mm, b.kontrollgenauigkeit_mm, b.grenze_mm]
            .into_iter()
            .flatten()
            .any(|v| !v.is_finite() || v <= 0. || v > 100000.)
        {
            return Err("Unsicherheiten und Prüfgrenze müssen in Millimetern positiv sein.".into());
        }
        Ok(())
    }
    fn gueltig(&self) -> R<()> {
        if self.werte.len() != self.ziel.namen().len()
            || (!self.einzel.is_empty() && self.einzel.len() != self.werte.len())
            || self.zeichnung.len() != self.werte.len()
            || self.werte.iter().all(|p| p.messung.is_none())
        {
            return Err(
                "Mindestens einen Messwert eintragen. Unbekannte Werte leer lassen.".into(),
            );
        }
        if let Some(t) = &self.mobil {
            if !matches!(self.ziel, Ziel::Oeffnung(..))
                || self.einzel.get(1).is_none_or(Option::is_none)
                || [&t.auftrag, &t.messung, &t.kontrolle]
                    .iter()
                    .any(|id| !crate::aufnahme::valid_hex(id, 32))
                || t.messung == t.kontrolle
                || !hash_ok(&t.digest)
            {
                return Err(
                    "Die Verbindung der Brüstung zum mobilen Messpaar ist unvollständig.".into(),
                );
            }
        }
        match (&self.ziel, &self.punkte) {
            (Ziel::Strecke(st), Some(p)) if st.von != st.bis => {
                let [a, b] = p.as_ref();
                if st.art.wert(a.1.xyz, b.1.xyz) != self.zeichnung[0] || self.zeichnung[0].is_none()
                {
                    return Err(
                        "Die gespeicherten Bezugspunkte passen nicht zur Messstrecke.".into(),
                    );
                }
            }
            (Ziel::Strecke(_), _) | (_, Some(_)) => {
                return Err("Beide Endpunkte der Messstrecke prüfen.".into())
            }
            _ => (),
        }
        for (k, p) in self.werte.iter().enumerate() {
            let b = self.fuer(k);
            if p.messung.is_some() || self.einzel.get(k).is_some_and(|b| b.is_some()) {
                self.beleg_pruefen(b)
                    .map_err(|e| format!("{} · {e}", self.ziel.namen()[k]))?;
            }
            if [p.messung, p.kontrolle]
                .into_iter()
                .flatten()
                .any(|v| !self.ziel.zulaessig(k, v))
            {
                return Err(format!(
                    "{} prüfen. Einheit ist Meter.",
                    self.ziel.namen()[k]
                ));
            }
            if p.kontrolle.is_some() && (p.messung.is_none() || b.kontrolle.trim().is_empty()) {
                return Err("Ein Kontrollwert braucht die zugehörige Messung und eine eigene Kontrollkennung.".into());
            }
            if self.zeichnung[k].is_some_and(|v| !v.is_finite() || v.abs() > 1e7) {
                return Err("Ungültiger Ausgangswert.".into());
            }
        }
        Ok(())
    }
    pub fn status(&self, k: usize, wert: Option<f64>, bezug: &str) -> Status {
        if bezug != self.bezug
            || self.zeichnung[k] != wert
            || k == 1 && self.mobil.as_ref().is_some_and(|t| t.veraltet)
        {
            return Status::Veraendert;
        }
        let Some(v) = wert else { return Status::Fehlt };
        let b = self.fuer(k);
        let p = &self.werte[k];
        let Some(a) = p.messung else {
            return Status::Unbelegt;
        };
        if !b.methode.gemessen() {
            return Status::Annahme;
        }
        let Some(grenze) = b.grenze_mm else {
            return Status::Unsicherheit;
        };
        let d = (a - v).abs() * 1000.;
        if d > grenze + 1e-6 {
            return Status::Konflikt;
        }
        let Some(c) = p.kontrolle else {
            return Status::Kontrolle;
        };
        let e = (c - v).abs() * 1000.;
        let f = (c - a).abs() * 1000.;
        if e.max(f) > grenze + 1e-6 {
            return Status::Konflikt;
        }
        let (Some(u), Some(t)) = (b.genauigkeit_mm, b.kontrollgenauigkeit_mm) else {
            return Status::Unsicherheit;
        };
        // Konservative Intervallgrenzen, ohne Annahme einer Fehlerverteilung.
        if (d + u).max(e + t).max(f + u + t) > grenze + 1e-6 {
            Status::Unsicherheit
        } else {
            Status::Geprueft
        }
    }
}

pub(crate) fn pruefen(m: &Modell) -> R<()> {
    let b = &m.messbuch;
    if b.bildmasse.len() > 10000 || b.reihen.len() > 50000 || m.messimporte.len() > 20000 {
        return Err("Zu viele Messrevisionen in einem Entwurf.".into());
    }
    for mass in &b.bildmasse {
        mass.pruefen()?;
    }
    let bildbelege: BTreeSet<_> = b
        .bildmasse
        .iter()
        .enumerate()
        .map(|(i, f)| kennung(&f.beleg(i)))
        .collect();
    let mut quellen = BTreeSet::new();
    let mut kontrollen = BTreeMap::new();
    for r in &b.reihen {
        r.gueltig()?;
        for n in 0..r.werte.len() {
            if r.werte[n].messung.is_none() {
                continue;
            }
            let b = r.fuer(n);
            let q = kennung(&b.quelle);
            let k = kennung(&b.kontrolle);
            if (bildbelege.contains(&q) && b.methode.gemessen()) || bildbelege.contains(&k) {
                return Err("Diese Ablesung ist eine Bildannahme. Für eine Messung oder Kontrolle einen eigenständigen Beleg angeben.".into());
            }
            quellen.insert(q);
            if !k.is_empty()
                && kontrollen
                    .insert(k, &r.ziel)
                    .is_some_and(|ziel| ziel != &r.ziel)
            {
                return Err(format!(
                    "{} · Die Kontrollkennung gehört schon zu einer anderen Maßgruppe.",
                    r.ziel.titel()
                ));
            }
        }
    }
    if let Some(k) = quellen.iter().find(|k| kontrollen.contains_key(*k)) {
        return Err(format!("„{k}“ wurde als Hauptmessung und Kontrolle verwendet. Die Messreihen müssen unabhängig sein."));
    }
    for i in &m.messimporte {
        if i.wand.trim().is_empty()
            || i.objekt.trim().is_empty()
            || !hash_ok(&i.lauf)
            || !hash_ok(&i.stand)
            || !hash_ok(&i.stand_zeichnung)
            || i.oeffnungen.len() > 1024
            || i.bezug.trim().is_empty()
        {
            return Err("Die Verbindung zwischen Messlauf und Zeichnung ist unvollständig.".into());
        }
        if i.vorher
            .as_ref()
            .is_some_and(|w| i.platte || w.id != i.wand)
            || i.platte_vorher
                .as_ref()
                .is_some_and(|p| !i.platte || p.name != i.wand)
            || i.bezug.len() > 4000
        {
            return Err("Früherer Zeichnungsstand passt nicht zum Messobjekt.".into());
        }
    }
    Ok(())
}

pub(crate) fn vorderkante(w: &Wand) -> Option<[f64; 4]> {
    let t = w.dicke?;
    let f = t / (2. * w.laenge());
    let x = f * (w.b[1] - w.a[1]);
    let y = f * (w.a[0] - w.b[0]);
    Some([w.a[0] + x, w.a[1] + y, w.b[0] + x, w.b[1] + y])
}

pub(crate) struct Index<'a> {
    m: &'a Modell,
    waende: BTreeMap<&'a str, usize>,
    loecher: BTreeMap<&'a str, (usize, usize)>,
    letzte: BTreeMap<&'a Ziel, &'a Reihe>,
    bilder: bildmass::Tabelle<'a>,
    annahmen: BTreeMap<&'a str, bool>,
}
pub(crate) struct Pruefung<'a> {
    pub ziel: Ziel,
    pub quelle: &'a str,
    pub werte: Vec<Option<f64>>,
    pub bezug: String,
    pub reihe: Option<&'a Reihe>,
    pub status: Vec<Status>,
    pub bilder: Vec<bildmass::Vergleich<'a>>,
}
impl Pruefung<'_> {
    pub fn stand(&self) -> Status {
        self.status.iter().copied().min().unwrap_or(Status::Fehlt)
    }
    pub fn erledigt(&self) -> usize {
        self.status
            .iter()
            .filter(|v| **v == Status::Geprueft)
            .count()
    }
    pub fn fehler(&self) -> Option<String> {
        self.status
            .iter()
            .position(|v| *v != Status::Geprueft)
            .map(|k| {
                format!(
                    "{} · {} · {}",
                    self.ziel.titel(),
                    self.ziel.namen()[k],
                    self.status[k].text()
                )
            })
    }
}
impl<'a> Index<'a> {
    pub fn neu(m: &'a Modell) -> Self {
        Self {
            m,
            waende: m
                .waende
                .iter()
                .enumerate()
                .map(|(i, w)| (w.id.as_str(), i))
                .collect(),
            loecher: m
                .waende
                .iter()
                .enumerate()
                .flat_map(|(i, w)| {
                    w.oeffnungen
                        .iter()
                        .enumerate()
                        .map(move |(j, o)| (o.id.as_str(), (i, j)))
                })
                .collect(),
            letzte: m.messbuch.reihen.iter().map(|r| (&r.ziel, r)).collect(),
            bilder: bildmass::Tabelle::neu(m),
            annahmen: m
                .fensterbuch
                .iter()
                .flat_map(|e| {
                    e.nachher
                        .iter()
                        .map(move |o| (o.id.as_str(), e.befund == "Annahme"))
                })
                .collect(),
        }
    }
    pub fn ziele(&self) -> Vec<Ziel> {
        let mut aus = Vec::new();
        for w in &self.m.waende {
            aus.push(Ziel::Wand(w.id.clone()));
            aus.push(Ziel::Dicke(w.id.clone()));
            aus.extend(
                w.oeffnungen
                    .iter()
                    .map(|o| Ziel::Oeffnung(w.id.clone(), o.id.clone())),
            );
            aus.push(Ziel::Lage(w.id.clone()));
        }
        aus.extend(self.m.ebenen.iter().map(|e| Ziel::Ebene(e.name.clone())));
        aus.extend(
            self.m
                .staffeln
                .iter()
                .map(|s| Ziel::Versatz(s.name.clone())),
        );
        aus.extend((0..self.m.daecher.len()).map(Ziel::Dach));
        aus.extend((0..self.m.flaechen.len()).map(Ziel::Platte));
        aus.extend((0..self.m.treppen.len()).map(Ziel::Treppe));
        aus.extend(
            self.m
                .ebenen
                .iter()
                .filter(|e| e.aufbau.is_some())
                .map(|e| Ziel::Aufbau(e.name.clone())),
        );
        aus.extend((0..self.m.teilgeschosse.len()).map(Ziel::Teilgeschoss));
        if self.m.decke.is_some() || self.letzte.contains_key(&Ziel::Abschluss) {
            aus.push(Ziel::Abschluss);
        }
        for (i, d) in self.m.daecher.iter().enumerate() {
            aus.extend((0..d.oeffnungen.len()).map(|k| Ziel::Dachfenster(i, k)));
        }
        for &z in self.letzte.keys() {
            if matches!(z, Ziel::Strecke(_)) {
                aus.push(z.clone());
            }
        }
        aus
    }
    pub fn wand(&self, id: &str) -> Option<&'a Wand> {
        self.m.waende.get(*self.waende.get(id)?)
    }
    /// Die Wand umfasst Länge und Höhe, Dicke und Vorderkante. Bei gleichem
    /// Prüfstand zuerst die Wandmaße anbieten, danach Dicke und Lage.
    pub(crate) fn wandpruefung(&self, id: &str) -> Option<Pruefung<'a>> {
        [
            Ziel::Wand(id.into()),
            Ziel::Dicke(id.into()),
            Ziel::Lage(id.into()),
        ]
        .iter()
        .filter_map(|z| self.ergebnis(z))
        .min_by_key(Pruefung::stand)
    }
    pub fn ergebnis(&self, z: &Ziel) -> Option<Pruefung<'a>> {
        let m = self.m;
        let reihe = self.letzte.get(z).copied();
        let anker = |w: &Wand| (&m.id, w.ebene, w.a, w.b, w.staffel.clone(), m.wandfuss(w));
        let summe = |raw: Value| {
            if reihe.is_some() {
                digest(&(&m.id, &m.einheit, z, raw))
            } else {
                String::new()
            }
        };
        let (werte, quelle, bezug): (Vec<Option<f64>>, &str, String) = match z {
            Ziel::Wand(id) | Ziel::Dicke(id) | Ziel::Lage(id) => {
                let w = self.wand(id)?;
                let zahlen = match z {
                    Ziel::Wand(_) => vec![Some(w.laenge()), m.wandhoehe(w)],
                    Ziel::Dicke(_) => vec![w.dicke],
                    _ => {
                        let z = m.wandfuss(w);
                        let [x, y, a, b] = vorderkante(w).map(|p| p.map(Some)).unwrap_or([None; 4]);
                        vec![x, y, z, a, b, z]
                    }
                };
                (
                    zahlen,
                    &w.quelle,
                    if reihe.is_none() {
                        String::new()
                    } else if matches!(z, Ziel::Lage(_)) {
                        summe(json!([anker(w), w.dicke]))
                    } else {
                        summe(json!(anker(w)))
                    },
                )
            }
            Ziel::Oeffnung(id, o) => {
                let (i, k) = *self.loecher.get(o.as_str())?;
                let w = &m.waende[i];
                if w.id != *id {
                    return None;
                }
                let o = &w.oeffnungen[k];
                (
                    vec![Some(o.ab), o.bruestung, Some(o.breite), o.hoehe],
                    &o.quelle,
                    if reihe.is_some() {
                        summe(json!([anker(w), o.art, o.ab, o.weiter_in]))
                    } else {
                        String::new()
                    },
                )
            }
            Ziel::Ebene(id) => {
                let (i, e) = m.ebenen.iter().enumerate().find(|(_, e)| e.name == *id)?;
                (vec![e.z, e.hoehe], &e.quelle, summe(json!(i)))
            }
            Ziel::Versatz(id) => {
                let s = m.staffeln.iter().find(|s| s.name == *id)?;
                let koten = s
                    .bezug
                    .map(|ab| ab.map(|k| m.ebenen.get(k).and_then(|e| e.z)));
                (
                    vec![s.delta(m).ok()],
                    &s.grund,
                    summe(json!([s.bezug, s.anteil, s.gebaeude, koten])),
                )
            }
            Ziel::Dach(i) => {
                let d = m.daecher.get(*i)?;
                (
                    vec![
                        Some(d.traufe + m.dz(&d.staffel)),
                        d.dicke,
                        Some(d.b[0] - d.a[0]),
                        Some(d.b[1] - d.a[1]),
                        d.seiten().first().map(|s| s.hoch),
                    ],
                    &d.quelle,
                    summe(json!([d.staffel, d.art, d.a, d.b, d.drehung])),
                )
            }
            Ziel::Platte(i) => {
                let p = m.flaechen.get(*i)?;
                (
                    vec![Some(p.z + m.dz(&p.staffel)), p.dicke],
                    &p.quelle,
                    summe(json!([p.name, p.ebene, p.staffel, p.kontur])),
                )
            }
            Ziel::Aufbau(name) => {
                let (i, e) = m.ebenen.iter().enumerate().find(|(_, e)| &e.name == name)?;
                let a = e.aufbau.as_ref()?;
                (
                    vec![Some(a.roh), Some(a.aufbau), Some(a.estrich), Some(a.belag)],
                    &a.quelle,
                    summe(json!([i, e.z])),
                )
            }
            Ziel::Abschluss => (
                vec![m.decke],
                &m.herkunft,
                summe(json!(m.ebenen.last().map(|e| (&e.name, e.z, e.hoehe)))),
            ),
            Ziel::Teilgeschoss(n) => {
                let t = m.teilgeschosse.get(*n)?;
                let bezug = if let Some(s) = m.teilbezug(t) {
                    summe(json!([
                        t.name, t.ebene, t.kontur, s.name, t.z, s.bezug, s.anteil, s.versatz
                    ]))
                } else {
                    summe(json!([t.name, t.ebene, t.kontur]))
                };
                (vec![Some(m.teilhoehe(t))], &t.quelle, bezug)
            }
            Ziel::Dachfenster(i, k) => {
                let d = m.daecher.get(*i)?;
                let o = d.oeffnungen.get(*k)?;
                (
                    vec![
                        Some(o.a[0] - d.a[0]),
                        Some(o.a[1] - d.a[1]),
                        Some(o.b[0] - o.a[0]),
                        Some(o.b[1] - o.a[1]),
                    ],
                    &o.quelle,
                    summe(json!([
                        d.art,
                        d.staffel,
                        d.a,
                        d.b,
                        d.drehung,
                        d.prozent,
                        d.traufe + m.dz(&d.staffel),
                        o.art,
                        o.a
                    ])),
                )
            }
            Ziel::Strecke(s) => {
                let (wert, lager) = s.ergebnis(m);
                (
                    vec![wert],
                    "Prüfstrecke zwischen zwei Modellpunkten",
                    summe(lager),
                )
            }
            Ziel::Treppe(i) => {
                let t = m.treppen.get(*i)?;
                (
                    vec![
                        Some(t.breite),
                        Some(t.linie.windows(2).map(|w| super::dist(w[0], w[1])).sum()),
                    ],
                    &t.quelle,
                    summe(json!([t.staffel, t.ebene, t.linie, t.steigungen])),
                )
            }
        };
        let mut status:Vec<Status>=werte.iter().enumerate().map(|(n,v)|{
            match reihe{
                Some(r) if r.werte.len()==werte.len() && r.zeichnung.len()==werte.len()=>r.status(n,*v,&bezug),
                _ if v.is_none()=>Status::Fehlt,
                _ if matches!(z,Ziel::Oeffnung(_,o) if self.annahmen.get(o.as_str())==Some(&true))=>Status::Annahme,
                _=>Status::Unbelegt
            }
        }).collect();
        let bilder = self.bilder.vergleich(z, &werte, reihe, &mut status);
        Some(Pruefung {
            bilder,
            ziel: z.clone(),
            quelle,
            werte,
            bezug,
            reihe,
            status,
        })
    }
    pub fn gesichert(&self, z: &Ziel) -> R<&'a Reihe> {
        let e = self
            .ergebnis(z)
            .ok_or("Bauteil im aktuellen Entwurf nicht gefunden.")?;
        if let Some(f) = e.fehler() {
            return Err(f);
        }
        e.reihe.ok_or_else(|| "Die Messreihe fehlt.".into())
    }
}
#[derive(Default, Serialize)]
pub(crate) struct Bilanz {
    pub masse: usize,
    pub geprueft: usize,
    pub fehlt: usize,
    pub konflikt: usize,
    pub veraendert: usize,
    pub ohne_kontrolle: usize,
}
pub(crate) fn zahlen(m: &Modell) -> Bilanz {
    let mut n = Bilanz::default();
    let i = Index::neu(m);
    for z in i.ziele() {
        if let Some(p) = i.ergebnis(&z) {
            for s in p.status {
                n.masse += 1;
                match s {
                    Status::Fehlt => n.fehlt += 1,
                    Status::Veraendert => n.veraendert += 1,
                    Status::Geprueft => n.geprueft += 1,
                    Status::Konflikt => n.konflikt += 1,
                    _ => n.ohne_kontrolle += 1,
                }
            }
        }
    }
    n
}
pub(crate) fn kurz(m: &Modell) -> String {
    let b = zahlen(m);
    if b.masse == 0 {
        return crate::sprache::t("Keine prüfbaren Maße.").into();
    }
    crate::sprache::satz!("{} von {} Maßen geprüft · {} fehlen · {} ohne abgeschlossene Kontrolle · {} abweichend · {} geändert",b.geprueft,b.masse,b.fehlt,b.ohne_kontrolle,b.konflikt,b.veraendert)
}
pub(crate) fn bericht(m: &Modell) -> Value {
    let index = Index::neu(m);
    let aktueller_stand=index.ziele().iter().filter_map(|z|{
        let p=index.ergebnis(z)?;
        let zeilen:Vec<Value>=z.namen().iter().enumerate().map(|(k,f)|{
            let wert=p.werte[k];
            let messung=p.reihe.and_then(|r|r.werte[k].messung);
            let kontrolle=p.reihe.and_then(|r|r.werte[k].kontrolle);
            json!({"merkmal":f,"modell":wert,"messung_m":messung,"kontrolle_m":kontrolle,"beleg":p.reihe.filter(|_|messung.is_some()).map(|r|r.fuer(k)),
                "modellMinusMessung_mm":wert.zip(messung).map(|(a,b)|1000.*(a-b)),
                "modellMinusKontrolle_mm":wert.zip(kontrolle).map(|(a,b)|1000.*(a-b)),
                "messungMinusKontrolle_mm":messung.zip(kontrolle).map(|(a,b)|1000.*(a-b)),
                "status":p.status[k].text(),"naechsterSchritt":p.status[k].schritt()})
        }).collect();
        let mut eintrag=json!({"ziel":z,"beleg":p.reihe.map(|r|&r.beleg),"quelle":p.quelle,"masse":zeilen});
        if !p.bilder.is_empty(){
            eintrag["bildvergleich"]=Value::Array(p.bilder.iter().map(|v|{
                let b=v.foto;
                let k=b.feld;
                let diff=|q:Option<f64>|q.map(|x|(b.wert-x)*1000.);
                json!({"bildmass":v.index+1,"merkmal":z.namen()[k],"status":v.status(),
                    "bildMinusModell_mm":diff(p.werte[k]),
                    "bildMinusMessung_mm":diff(p.reihe.and_then(|r|r.werte[k].messung)),
                    "bildMinusKontrolle_mm":diff(p.reihe.and_then(|r|r.werte[k].kontrolle))})
            }).collect());
        }
        if let Ziel::Strecke(s)=z{eintrag["modellpunkte"]=s.ergebnis(m).1;}
        Some(eintrag)
    }).collect::<Vec<_>>();
    json!({"einheitModell":m.einheit,"stand":aktueller_stand,"revisionen":m.messbuch.reihen,"bildmasse":m.messbuch.bildmasse,"messlaeufe":m.messimporte,
        "pruefregel":"Die Beträge von Modell minus Messung und Modell minus Kontrolle zuzüglich der jeweiligen Unsicherheit sowie Messung minus Kontrolle mit beiden Unsicherheiten müssen innerhalb der Grenze liegen. Kennungen belegen die vom Anwender erklärte Trennung. Keine automatische Freigabe."})
}

fn einsetzen(m: &mut Modell, z: &Ziel, werte: &[Werte], setzen: &[bool]) -> R<()> {
    let gesetzt = |n: usize| setzen[n].then_some(werte[n].messung).flatten();
    for (k, an) in setzen.iter().enumerate() {
        if *an && (werte[k].messung.is_none() || !z.bearbeitbar(k)) {
            return Err(format!(
                "{} lässt sich hier nicht ersetzen. Geometrie im Modell korrigieren.",
                z.namen()[k]
            ));
        }
    }
    if !setzen.iter().any(|a| *a) {
        return Ok(());
    }
    if let Some(id) = z.wand() {
        let j = m
            .waende
            .iter()
            .position(|w| w.id == id)
            .ok_or("Wand nicht mehr vorhanden.")?;
        if m.waende[j].fixiert {
            return Err("Wand und Öffnungen sind fixiert. Messung nur als Beleg eintragen.".into());
        }
        match z {
            Ziel::Wand(_) => {
                if let Some(laenge) = gesetzt(0) {
                    let w = &m.waende[j];
                    if (w.laenge() - laenge).abs() > 1e-8 {
                        if m.waende.iter().enumerate().any(|(i, other)| {
                            i != j
                                && other.ebene == w.ebene
                                && other.staffel == w.staffel
                                && (super::dist(w.b, other.a) < 1e-6
                                    || super::dist(w.b, other.b) < 1e-6)
                        }) {
                            return Err("Ende B ist mit einer anderen Wand verbunden. Den Anschluss im Grundriss gemeinsam verschieben.".into());
                        }
                        m.waende[j].b = w.punkt(laenge);
                    }
                }
                if let Some(h) = gesetzt(1) {
                    if m.wandfuge(&m.waende[j]).is_some() {
                        return Err(
                            "Diese Wand endet am Fuß der Anschlusswand. Die Höhe dort korrigieren."
                                .into(),
                        );
                    }
                    m.waende[j].hoehe = Some(h)
                }
            }
            Ziel::Dicke(_) => m.waende[j].dicke = gesetzt(0),
            Ziel::Oeffnung(_, id) => {
                let o = m.waende[j]
                    .oeffnungen
                    .iter_mut()
                    .find(|o| o.id == *id)
                    .ok_or("Öffnung nicht mehr vorhanden.")?;
                if let Some(v) = gesetzt(0) {
                    o.ab = v
                }
                if let Some(v) = gesetzt(1) {
                    o.bruestung = Some(v)
                }
                if let Some(v) = gesetzt(2) {
                    o.breite = v
                }
                if let Some(v) = gesetzt(3) {
                    o.hoehe = Some(v)
                }
            }
            _ => return Err("Die Achslage im Grundriss korrigieren.".into()),
        }
    } else {
        match z {
            Ziel::Ebene(name) => {
                let (i, e) = m
                    .ebenen
                    .iter_mut()
                    .enumerate()
                    .find(|(_, e)| e.name == *name)
                    .ok_or("Geschoss fehlt.")?;
                if m.waende
                    .iter()
                    .any(|w| w.fixiert && (w.ebene == i || !w.staffel.is_empty()))
                {
                    return Err("Geschosshöhe beeinflusst möglicherweise fixierte Bauteile. Erst Bezug klären.".into());
                }
                if let Some(v) = gesetzt(0) {
                    e.z = Some(v)
                }
                if let Some(v) = gesetzt(1) {
                    e.hoehe = Some(v)
                }
                m.teilplatten_nachfuehren();
            }
            Ziel::Versatz(name) => {
                if m.waende.iter().any(|w| w.staffel == *name && w.fixiert) {
                    return Err("Der Höhenversatz betrifft fixierte Wände.".into());
                }
                if let Some(v) = gesetzt(0) {
                    let s = m
                        .staffeln
                        .iter_mut()
                        .find(|s| s.name == *name)
                        .ok_or("Gebäudeteil fehlt.")?;
                    s.bezug = None;
                    s.anteil = None;
                    s.versatz = Some(v);
                }
            }
            Ziel::Dach(n) => {
                let dz = m.dz(&m.daecher[*n].staffel);
                let d = &mut m.daecher[*n];
                if let Some(v) = gesetzt(0) {
                    d.traufe = v - dz
                }
                if let Some(v) = gesetzt(1) {
                    d.dicke = Some(v)
                }
            }
            Ziel::Platte(n) => {
                let dz = m.dz(&m.flaechen[*n].staffel);
                let p = &mut m.flaechen[*n];
                if let Some(v) = gesetzt(0) {
                    p.z = v - dz
                }
                if let Some(v) = gesetzt(1) {
                    p.dicke = Some(v)
                }
            }
            Ziel::Aufbau(name) => {
                let a = m
                    .ebenen
                    .iter_mut()
                    .find(|e| &e.name == name)
                    .and_then(|e| e.aufbau.as_mut())
                    .ok_or("Der Geschossaufbau fehlt.")?;
                if let Some(v) = gesetzt(0) {
                    a.roh = v;
                }
                if let Some(v) = gesetzt(1) {
                    a.aufbau = v;
                }
                if let Some(v) = gesetzt(2) {
                    a.estrich = v;
                }
                if let Some(v) = gesetzt(3) {
                    a.belag = v;
                }
            }
            Ziel::Abschluss => m.decke = gesetzt(0),
            Ziel::Teilgeschoss(n) => {
                if let Some(v) = gesetzt(0) {
                    let t = &m.teilgeschosse[*n];
                    if let Some(s) = m.teilbezug(t) {
                        if (v - m.teilhoehe(t)).abs() > 1e-6 {
                            return Err(format!("„{}“ folgt dem Höhenversatz von „{}“. Die Geschosshöhe oder den Versatz korrigieren.",t.name,s.name));
                        }
                    } else {
                        m.teilgeschosse[*n].z = v;
                    }
                }
            }
            Ziel::Dachfenster(i, k) => {
                let d = &mut m.daecher[*i];
                let o = &mut d.oeffnungen[*k];
                for j in 0..2 {
                    let breite = gesetzt(j + 2).unwrap_or(o.b[j] - o.a[j]);
                    if let Some(v) = gesetzt(j) {
                        o.a[j] = d.a[j] + v;
                    }
                    if gesetzt(j).is_some() || gesetzt(j + 2).is_some() {
                        o.b[j] = o.a[j] + breite;
                    }
                }
            }
            Ziel::Treppe(n) => {
                if let Some(v) = gesetzt(0) {
                    m.treppen[*n].breite = v
                }
            }
            _ => return Err("Ziel prüfen.".into()),
        }
    }
    Ok(())
}

pub(crate) fn entwurf(
    m: &Modell,
    z: &Ziel,
    beleg: Beleg,
    werte: Vec<Werte>,
    setzen: &[bool],
) -> R<Modell> {
    entwurf_einzeln(m, z, beleg, vec![], werte, setzen)
}
pub(crate) fn entwurf_einzeln(
    m: &Modell,
    z: &Ziel,
    beleg: Beleg,
    einzel: Vec<Option<Beleg>>,
    werte: Vec<Werte>,
    setzen: &[bool],
) -> R<Modell> {
    if m.einheit != "m" {
        return Err("Zuerst den metrischen Maßstab über eine bekannte Strecke festlegen.".into());
    }
    if werte.len() != z.namen().len() || setzen.len() != werte.len() {
        return Err("Maßgruppe unvollständig.".into());
    }
    if Index::neu(m).ergebnis(z).is_none() {
        return Err("Bauteil inzwischen geändert.".into());
    }
    let mut neu = m.clone();
    let punkte = if let Ziel::Strecke(s) = z {
        let p = s
            .paar(m)
            .ok_or("Zwei unterschiedliche Modellpunkte wählen.")?;
        Some(Box::new(p))
    } else {
        None
    };
    let zeichnung = if let Ziel::Strecke(s) = z {
        vec![Some(
            s.ergebnis(m)
                .0
                .ok_or("Für die gewählte Messart fehlen Koordinaten.")?,
        )]
    } else {
        vec![None; werte.len()]
    };
    let r = Reihe {
        mobil: None,
        ziel: z.clone(),
        beleg,
        einzel,
        zeichnung,
        punkte,
        werte,
        bezug: String::from_iter(std::iter::repeat_n('0', 64)),
        zeit_ms: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_millis() as u64,
    };
    r.gueltig()?;
    einsetzen(&mut neu, z, &r.werte, setzen)?;
    neu.messbuch.reihen.push(r);
    let p = Index::neu(&neu)
        .ergebnis(z)
        .ok_or("Bauteil nicht mehr vorhanden.")?;
    let (werte, bezug) = (p.werte, p.bezug);
    let r = neu.messbuch.reihen.last_mut().unwrap();
    r.zeichnung = werte;
    r.bezug = bezug;
    if let Some(alt) = m.messbuch.letzte(z) {
        if alt.bezug == r.bezug
            && alt.beleg == r.beleg
            && alt.einzel == r.einzel
            && alt.werte == r.werte
            && alt.zeichnung == r.zeichnung
        {
            return Err("Diese Messung ist bereits im aktuellen Stand eingetragen.".into());
        }
    }
    neu.pruefen()?;
    neu.schutz_oben(m)?;
    if setzen.iter().any(|b| *b) {
        super::zeichnung::massfolgen(m, &neu)?;
    }
    Ok(neu)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn wand() -> Modell {
        let mut m = Modell::neu();
        m.ebenen[0].hoehe = Some(3.);
        m.waende.push(Wand {
            id: "W".into(),
            a: [1., 2.],
            b: [5., 2.],
            dicke: Some(0.2),
            oeffnungen: vec![super::super::Oeffnung {
                id: "F".into(),
                art: "Fenster".into(),
                ab: 1.,
                breite: 1.4,
                bruestung: Some(0.85),
                hoehe: Some(1.3),
                ..Default::default()
            }],
            ..Default::default()
        });
        m
    }
    #[test]
    fn messkontrolle_und_revision() {
        let m = wand();
        let z = Ziel::Oeffnung("W".into(), "F".into());
        let b = Beleg {
            methode: Methode::Feld,
            quelle: "M1".into(),
            kontrolle: "K1".into(),
            grenze_mm: Some(10.),
            genauigkeit_mm: Some(2.),
            kontrollgenauigkeit_mm: Some(3.),
            ..Default::default()
        };
        let mut werte = vec![Werte::default(); 4];
        werte[1] = Werte {
            messung: Some(0.92),
            kontrolle: Some(0.925),
        };
        let pruefe = |m: &Modell, b: Beleg, v: Vec<Werte>| {
            entwurf(m, &z, b, v, &[false, true, false, false])
        };
        let mut falsch = b.clone();
        falsch.kontrolle = " m1 ".into();
        assert!(pruefe(&m, falsch, werte.clone()).is_err());
        let mut fix = m.clone();
        fix.waende[0].fixiert = true;
        assert!(pruefe(&fix, b.clone(), werte.clone()).is_err());
        let mut korr = pruefe(&m, b.clone(), werte.clone()).unwrap();
        assert_eq!(m.waende[0].oeffnungen[0].bruestung, Some(0.85));
        assert_eq!(
            Index::neu(&korr).ergebnis(&z).unwrap().status[1],
            Status::Geprueft
        );
        let mut b2 = b.clone();
        b2.grenze_mm = Some(9.);
        let unsicher = pruefe(&korr, b2, werte.clone()).unwrap();
        assert_eq!(
            Index::neu(&unsicher).ergebnis(&z).unwrap().status[1],
            Status::Unsicherheit
        );
        werte[1].kontrolle = Some(0.94);
        let konflikt = pruefe(&korr, b, werte).unwrap();
        assert_eq!(
            Index::neu(&konflikt).ergebnis(&z).unwrap().status[1],
            Status::Konflikt
        );
        korr.waende[0].oeffnungen[0].breite = 1.35;
        let gespeichert: Modell =
            serde_json::from_slice(&serde_json::to_vec(&korr).unwrap()).unwrap();
        let p = Index::neu(&gespeichert).ergebnis(&z).unwrap();
        assert_eq!(p.status[1], Status::Geprueft);
        assert_eq!(p.status[2], Status::Veraendert);
        korr.waende[0].a[0] += 0.01;
        assert_eq!(
            Index::neu(&korr).ergebnis(&z).unwrap().status[1],
            Status::Veraendert
        );
    }
}
