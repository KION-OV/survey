//! Eigenständiger, ungeprüfter Rekonstruktionsentwurf. Keine Freigabe und kein Schreibzugriff auf PLAN.
use crate::plan::{Bezug, Plan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) mod abgleich;
pub mod agentenlauf;
pub(crate) mod alternative;
pub(crate) mod anbau;
pub mod ausbau;
pub(crate) mod balkon;
pub mod begehung;
pub mod bericht;
pub mod bildbezug;
pub(crate) mod durchgang;
pub mod einpassung;
pub(crate) mod fenster;
pub(crate) mod fuge;
pub(crate) mod kamerabild;
pub mod koerper;
pub mod konturen;
pub mod lage;
pub(crate) mod messbuch;
pub mod planexport;
pub(crate) mod raum;
pub(crate) mod sichtluecken;
pub(crate) mod sonne;
pub mod staffel;
#[cfg(test)]
mod tests;
mod werkzeuge;
pub mod zeichnung;
pub(crate) mod zuordnung;
pub use koerper::*;

pub type Punkt = [f64; 2];
pub fn dist(a: Punkt, b: Punkt) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
pub fn mix(a: Punkt, b: Punkt, t: f64) -> Punkt {
    [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Ebene {
    pub name: String,
    pub z: Option<f64>,
    pub hoehe: Option<f64>,
    pub kontur: Vec<Punkt>,
    pub aufbau: Option<Aufbau>,
    pub quelle: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Oeffnung {
    pub id: String,
    pub art: String,
    /// Abstand zum ersten Rand entlang der Achse, ab A.
    pub ab: f64,
    pub breite: f64,
    pub bruestung: Option<f64>,
    pub hoehe: Option<f64>,
    /// Für Zugänge auf Zwischenpodesten. Eine Kennung, eine durchgehende
    /// Laibung und die ausdrücklich gewählte Wand direkt darüber.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub weiter_in: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anschlag: Option<Anschlag>,
    /// Nur für die neue PLAN-Zeichnung. Das Aufmaß bleibt ein Tor.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub plan_als_tuer: bool,
    pub quelle: String,
    pub offen: Vec<String>,
}
impl Oeffnung {
    /// Laibung ab A, Breite, Laibung ab B in Richtung der Wandachse.
    /// Bei einer ungültigen Lage bleibt das Gegenmaß offen.
    pub(crate) fn masskette(&self, laenge: f64) -> Option<[f64; 3]> {
        let rest = laenge - self.ab - self.breite;
        if !rest.is_finite() || self.ab < 0. || rest < -1e-8 || self.breite <= 0. {
            return None;
        }
        Some([self.ab, self.breite, rest.max(0.)])
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Anschlag {
    /// Band an der zweiten Laibung in Richtung der Wandachse.
    pub band_b: bool,
    /// Entspricht back_swing in PLAN, bezogen auf Band -> Gegenseite.
    pub umgekehrt: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Wand {
    pub id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub staffel: String,
    pub ebene: usize,
    pub a: Punkt,
    pub b: Punkt,
    pub dicke: Option<f64>,
    pub hoehe: Option<f64>,
    pub quelle: String,
    pub oeffnungen: Vec<Oeffnung>,
    pub offen: Vec<String>,
    pub fixiert: bool,
}
impl Wand {
    pub fn laenge(&self) -> f64 {
        dist(self.a, self.b)
    }
    pub fn punkt(&self, ab: f64) -> Punkt {
        mix(self.a, self.b, ab / self.laenge().max(1e-10))
    }
    pub fn station(&self, p: Punkt) -> f64 {
        ((p[0] - self.a[0]) * (self.b[0] - self.a[0])
            + (p[1] - self.a[1]) * (self.b[1] - self.a[1]))
            / self.laenge().max(1e-10)
    }
    pub fn drehen(&mut self) {
        let l = self.laenge();
        std::mem::swap(&mut self.a, &mut self.b);
        for o in &mut self.oeffnungen {
            o.ab = (l - o.ab - o.breite).max(0.);
            if let Some(a) = &mut o.anschlag {
                a.band_b = !a.band_b;
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Modell {
    pub name: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub beispiel: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub adresse: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ort: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lage: Option<lage::Lage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sonne: Option<sonne::Studie>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub einpassungen: Vec<einpassung::Nachweis>,
    #[serde(skip_serializing_if = "messbuch::Buch::leer")]
    pub(crate) messbuch: messbuch::Buch,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) messimporte: Vec<messbuch::Import>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) bezugspaare: Vec<abgleich::Bezugspaar>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub protokoll: Vec<werkzeuge::Lauf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ausbau: Option<ausbau::Ausbau>,
    pub id: String,
    pub einheit: String,
    pub herkunft: String,
    pub ebenen: Vec<Ebene>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub staffeln: Vec<staffel::Stufe>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wandfugen: Vec<fuge::Fuge>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hauptteil: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub zuordnungen: Vec<zuordnung::Nachweis>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub alternativen: Vec<alternative::Alternative>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fensterbuch: Vec<fenster::Eintrag>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sichtluecken: Vec<sichtluecken::Luecke>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ausladungen: Vec<balkon::Aenderung>,
    pub waende: Vec<Wand>,
    pub hinweise: Vec<String>,
    pub quellen: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bildbezuege: Vec<bildbezug::Bildbezug>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kameralaeufe: Vec<kamerabild::Serie>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub begehungen: Vec<begehung::Begehung>,
    pub lauf: String,
    pub decke: Option<f64>,
    pub daecher: Vec<Dach>,
    pub raeume: Vec<Raum>,
    pub flaechen: Vec<Flaeche>,
    pub treppen: Vec<Treppe>,
    pub teilgeschosse: Vec<Teilgeschoss>,
}
impl Modell {
    pub fn neu() -> Self {
        let key = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        Self {
            name: "Neues Aufmaß".into(),
            id: format!("survey-{key:x}"),
            einheit: "m".into(),
            herkunft: "Feldaufmaß".into(),
            ebenen: vec![Ebene {
                name: "EG".into(),
                z: Some(0.),
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    pub fn referenz(p: &Plan) -> Self {
        let mut m = Self {
            name: p.name.clone(),
            beispiel: p.bezug.beispiel,
            id: p.bezug.projekt_id.clone(),
            einheit: "m".into(),
            herkunft: if p.bezug.beispiel {
                "Beispieldaten"
            } else {
                "PLAN · nur lesen"
            }
            .into(),
            ..Default::default()
        };
        for (ix, name) in p.ebenen.iter().enumerate() {
            let e = p.hoehen.geschosse.get(ix);
            m.ebenen.push(Ebene {
                name: name.clone(),
                z: e.and_then(|e| e.z),
                hoehe: e.and_then(|e| e.clear),
                kontur: e
                    .and_then(|e| e.plate.as_ref())
                    .map(|e| e.outline.iter().map(|p| [p.x, p.y]).collect())
                    .unwrap_or_default(),
                ..Default::default()
            });
        }
        for t in p
            .teile
            .iter()
            .filter(|o| o.art == "Wand" && o.laenge() > 1e-7)
        {
            let mut w = Wand {
                id: t.token.clone(),
                a: [t.a.x, t.a.y],
                b: [t.b.x, t.b.y],
                dicke: (t.dicke > 0.).then_some(t.dicke),
                hoehe: (t.hoehe > 0.).then_some(t.hoehe),
                ebene: t.geschoss,
                quelle: m.herkunft.clone(),
                fixiert: true,
                ..Default::default()
            };
            for o in p
                .teile
                .iter()
                .filter(|o| o.bezug.as_ref() == Some(&t.token))
            {
                w.oeffnungen.push(Oeffnung {
                    id: o.token.clone(),
                    art: o.art.clone(),
                    ab: w.station([o.a.x, o.a.y]).min(w.station([o.b.x, o.b.y])),
                    breite: o.laenge(),
                    anschlag: (o.art == "Tür").then(|| Anschlag {
                        band_b: w.station([o.a.x, o.a.y]) > w.station([o.b.x, o.b.y]),
                        umgekehrt: p.rueckanschlag.contains(&o.token),
                    }),
                    bruestung: p.laibungen.get(&o.token).and_then(|(_, s)| *s),
                    hoehe: (o.hoehe > 0.).then_some(o.hoehe),
                    quelle: m.herkunft.clone(),
                    ..Default::default()
                });
            }
            if p.formen.contains_key(&t.token) {
                w.offen
                    .push("Profilwand · nur Bezugssehne, Details im Profilvergleich".into());
            }
            m.waende.push(w);
        }
        m
    }
    pub fn quelle(&self) -> Bezug {
        Bezug {
            projekt_id: self.id.clone(),
            revision: "SURVEY · eigener Entwurf".into(),
            digest: format!("survey/1/{}", self.id),
            beispiel: self.beispiel,
        }
    }
    pub fn plan(&self) -> Plan {
        Plan {
            raummodell: Default::default(),
            raumkennung: String::new(),
            path: None,
            name: self.name.clone(),
            bezug: self.quelle(),
            teile: vec![],
            ebenen: self.ebenen.iter().map(|e| e.name.clone()).collect(),
            hoehen: Default::default(),
            dachkoerper: vec![],
            formen: Default::default(),
            laibungen: Default::default(),
            rueckanschlag: Default::default(),
            decken: vec![],
            aktiv: 0,
        }
    }
    pub fn id_frei(&self, prefix: &str) -> String {
        let mut n = self
            .waende
            .iter()
            .map(|w| 1 + w.oeffnungen.len())
            .sum::<usize>()
            + 1;
        loop {
            let id = format!("{prefix}-{n:03}");
            if !self
                .waende
                .iter()
                .any(|w| w.id == id || w.oeffnungen.iter().any(|o| o.id == id))
                && !self.zuordnungen.iter().any(|v| v.vorher.id == id)
                && !self.reserviert(&id)
                && !self.messbuch.reserviert(&id)
                && !self
                    .messimporte
                    .iter()
                    .any(|e| e.wand == id || e.oeffnungen.values().any(|s| s == &id))
            {
                return id;
            }
            n += 1;
        }
    }
    pub fn pruefen(&self) -> Result<(), String> {
        if self.hauptteil.chars().count() > 80 || self.hauptteil.chars().any(|c| c.is_control()) {
            return Err(
                "Für den Bezugsteil eine kurze Bezeichnung auf einer Zeile eingeben.".into(),
            );
        }
        let pos = |n: f64| n.is_finite() && n.abs() <= 100000.;
        let dim = |n: f64| pos(n) && n > 0.;
        let mut ids = BTreeSet::new();
        if self.id.trim().is_empty()
            || self.name.trim().is_empty()
            || !matches!(self.einheit.as_str(), "m" | "relativ")
            || self.ebenen.is_empty()
            || self.ebenen.len() > 512
            || self.waende.len() > 10000
        {
            return Err("Projektkennung, Name, Einheit und Geschosse prüfen.".into());
        }
        let mut levels = BTreeSet::new();
        for e in &self.ebenen {
            if e.name.trim().is_empty()
                || !levels.insert(e.name.trim().to_lowercase())
                || !e.z.is_none_or(pos)
                || !e.hoehe.is_none_or(dim)
                || e.kontur.iter().flatten().any(|v| !pos(*v))
            {
                return Err("Eindeutigen Geschossnamen und gültige Maße eingeben.".into());
            }
        }
        for w in &self.waende {
            if !ids.insert(&w.id)
                || w.id.trim().is_empty()
                || w.ebene >= self.ebenen.len()
                || w.a.iter().chain(&w.b).any(|x| !pos(*x))
                || w.laenge() < 1e-5
                || !w.hoehe.is_none_or(dim)
                || !w.dicke.is_none_or(dim)
            {
                return Err(format!("{} · Wandbezug, Grundkante und Maße prüfen.", w.id));
            }
            if w.oeffnungen.len() > 1024 {
                return Err("Zu viele Öffnungen an einer Wand.".into());
            }
            for (j, o) in w.oeffnungen.iter().enumerate() {
                if o.id.trim().is_empty()
                    || !ids.insert(&o.id)
                    || !matches!(o.art.as_str(), "Tür" | "Fenster" | "Tor" | "Öffnung")
                    || o.art != "Tor" && o.plan_als_tuer
                    || o.art != "Tür" && o.anschlag.is_some()
                    || !dim(o.breite)
                    || !pos(o.ab)
                    || o.ab < 0.
                    || o.ab + o.breite > w.laenge() + 1e-6
                    || !o.hoehe.is_none_or(dim)
                    || !o.bruestung.is_none_or(|v| pos(v) && v >= 0.)
                    || o.weiter_in.is_empty()
                        && o.bruestung
                            .zip(o.hoehe)
                            .zip(w.hoehe.or(self.ebenen[w.ebene].hoehe))
                            .is_some_and(|((z, h), max)| z + h > max + 1e-6)
                {
                    return Err(format!("{} · Öffnungsmaße und Wandgrenzen prüfen.", o.id));
                }
                for b in &w.oeffnungen[..j] {
                    let getrennt = |a: &Oeffnung, b: &Oeffnung| {
                        a.bruestung
                            .zip(a.hoehe)
                            .zip(b.bruestung)
                            .is_some_and(|((z, h), k)| z + h <= k + 1e-6)
                    };
                    if o.ab < b.ab + b.breite - 1e-6
                        && b.ab < o.ab + o.breite - 1e-6
                        && !getrennt(o, b)
                        && !getrennt(b, o)
                    {
                        return Err(format!("{} und {} überlagern sich.", o.id, b.id));
                    }
                }
            }
        }
        if self.zuordnungen.len() > 20000
            || self.zuordnungen.iter().any(|v| {
                v.beleg.trim().is_empty()
                    || v.vorher.id.trim().is_empty()
                    || v.nachher.trim().is_empty()
                    || v.zusammengefasst && ids.contains(&v.vorher.id)
            })
        {
            return Err("Historie der Öffnungszuordnung prüfen. Eine zusammengefasste Kennung ist für den Nachweis reserviert.".into());
        }
        if self.quellen.len() > 2048 || self.quellen.iter().any(|q| q.len() > 8192) {
            return Err("Zu viele Quellen oder zu langer Herkunftstext.".into());
        }
        bildbezug::pruefe_bezuege(&self.bildbezuege, &self.quellen, self.ebenen.len())?;
        if self.adresse.chars().count() > 240 || self.adresse.chars().any(|c| c.is_control()) {
            return Err("Bitte die Adresse auf einer Zeile angeben.".into());
        }
        if let Some(ort) = &self.ort {
            if self.adresse.is_empty()
                || ort["adresse"].as_str() != Some(self.adresse.as_str())
                || ort.to_string().len() > 600_000
            {
                return Err("Ortsbezug gehört zu einer anderen Adresse oder ist zu groß.".into());
            }
        }
        if let Some(a) = &self.ausbau {
            a.pruefen(self)?;
        }
        if let Some(l) = &self.lage {
            l.pruefen(self)?;
        }
        if let Some(s) = &self.sonne {
            s.pruefen()?;
        }
        self.kameras_pruefen()?;
        self.begehungen_pruefen()?;
        self.koerper_pruefen()?;
        self.fortsetzungen()?;
        self.staffeln_pruefen()?;
        self.fugen_pruefen()?;
        self.fensterbuch_pruefen()?;
        self.luecken_pruefen()?;
        self.ausladungen_pruefen()?;
        messbuch::pruefen(self)?;
        abgleich::pruefen(self)?;
        self.alternativen_pruefen()
    }
}
impl Modell {
    pub fn skalieren(&mut self, f: f64, beleg: &str) {
        if self.sonne.take().is_some() {
            self.hinweise.push("Der Maßstab hat sich geändert. Sonnenstand, Lage und Höhenkorrekturen bitte erneut prüfen.".into());
        }
        if self.lage.take().is_some() {
            self.hinweise.push("Neue Messreferenz · Visuelle Kartenzuordnung vor dem nächsten Vergleich neu einpassen.".into());
        }
        if let Some(a) = &mut self.ausbau {
            a.skalieren(f);
        }
        let xy = |p: &mut Punkt| {
            p[0] *= f;
            p[1] *= f;
        };
        let z = |v: &mut Option<f64>| {
            if let Some(k) = v {
                *k *= f;
            }
        };
        for e in &mut self.ebenen {
            z(&mut e.z);
            z(&mut e.hoehe);
            for p in &mut e.kontur {
                xy(p);
            }
        }
        for s in &mut self.staffeln {
            z(&mut s.versatz);
            for p in &mut s.platten {
                for k in p.weg.iter_mut().chain(&mut p.anbau) {
                    xy(k)
                }
            }
        }
        for w in &mut self.waende {
            xy(&mut w.a);
            xy(&mut w.b);
            z(&mut w.dicke);
            z(&mut w.hoehe);
            for o in &mut w.oeffnungen {
                o.ab *= f;
                o.breite *= f;
                z(&mut o.bruestung);
                z(&mut o.hoehe);
            }
        }
        for p in self.alternativen.iter_mut().flat_map(|a| &mut a.objekte) {
            xy(&mut p.a);
            xy(&mut p.b);
            p.oeffnung.ab *= f;
            p.oeffnung.breite *= f;
            z(&mut p.oeffnung.bruestung);
            z(&mut p.oeffnung.hoehe);
        }
        for e in &mut self.ebenen {
            if let Some(a) = &mut e.aufbau {
                a.roh *= f;
                a.belag *= f;
                a.estrich *= f;
                a.aufbau *= f;
            }
        }
        for d in &mut self.daecher {
            xy(&mut d.a);
            xy(&mut d.b);
            d.traufe *= f;
            z(&mut d.dicke);
        }
        for r in &mut self.raeume {
            xy(&mut r.mitte);
            // Der Aufdruck in m² ist ein eigener Beleg und bleibt beim
            // Kalibrieren der Zeichnung für den Soll-Ist-Vergleich erhalten.
        }
        for a in &mut self.flaechen {
            for p in &mut a.kontur {
                xy(p);
            }
            a.z *= f;
            z(&mut a.dicke);
        }
        for t in &mut self.treppen {
            for p in &mut t.linie {
                xy(p);
            }
            t.breite *= f;
            t.rand *= f;
        }
        for t in &mut self.teilgeschosse {
            for p in &mut t.kontur {
                xy(p);
            }
            t.z *= f;
        }
        for d in &mut self.daecher {
            for o in &mut d.oeffnungen {
                xy(&mut o.a);
                xy(&mut o.b);
            }
        }
        for b in &mut self.bildbezuege {
            for p in &mut b.punkte {
                xy(&mut p.xy);
            }
            if let Some(f) = &mut b.fassade {
                xy(&mut f.a);
                xy(&mut f.b);
            }
        }
        z(&mut self.decke);
        self.hinweise.push(format!(
            "Skalierung · Faktor {f:.9} · {beleg}. Unabhängig kontrollieren."
        ));
        self.einheit = "m".into();
    }
    /// Mehrere Bildfolgen desselben Videos sind eine Quelle. Alteinträge
    /// ohne vollständigen Prüfsummenbezug zählen weiterhin einzeln.
    pub fn quellzahl(&self) -> usize {
        let mut gesehen = BTreeSet::new();
        self.quellen
            .iter()
            .filter(|q| {
                let Some((_, rest)) = q.rsplit_once(" · SHA256 ") else {
                    return true;
                };
                let sha = rest.split_once(" · ").map_or(rest, |(s, _)| s);
                sha.len() != 64
                    || !sha.bytes().all(|b| b.is_ascii_hexdigit())
                    || gesehen.insert(sha.to_ascii_lowercase())
            })
            .count()
    }
    pub fn uebersicht(&self) -> serde_json::Value {
        let mut ohne_hoehe = 0;
        let mut ohne_dicke = 0;
        let mut offen = 0;
        let mut arten = std::collections::BTreeMap::new();
        let mut als_tuer = 0usize;
        for w in &self.waende {
            for o in &w.oeffnungen {
                *arten.entry(o.art.as_str()).or_insert(0usize) += 1;
                als_tuer += usize::from(o.plan_als_tuer);
            }
            ohne_hoehe += usize::from(w.hoehe.or(self.ebenen[w.ebene].hoehe).is_none());
            ohne_dicke += usize::from(w.dicke.is_none());
            offen += w
                .oeffnungen
                .iter()
                .filter(|o| o.hoehe.zip(o.bruestung).is_none())
                .count();
        }
        serde_json::json!({"projekt":self.name,"adresse":self.adresse,"ort":self.ort.as_ref().and_then(|o|o["treffer"].as_object()),"einheit":self.einheit,"lauf":self.lauf,"geschosse":self.ebenen.len(),"waende":self.waende.len(),
            "agent":self.protokoll.len(),"details":self.ausbau.as_ref().map_or(0,|a|a.details.len()),
            "messstatus":messbuch::zahlen(self),"messimporte":self.messimporte.len(),"modellbezuege":self.bezugspaare.len(),
            "oeffnungen":self.waende.iter().map(|w|w.oeffnungen.len()).sum::<usize>(),
            "fensterbefunde":self.fensterbuch.len(),
            "waendeZurNachaufnahme":self.sichtauftraege(),
            "geteilteOeffnungen":self.fenstergruppen().iter().filter(|v|v.aktuell).count(),
            "zurueckgestellt":self.alternativen.iter().map(|a|a.objekte.len()).sum::<usize>(),
            "geschossuebergreifend":self.waende.iter().flat_map(|w|&w.oeffnungen).filter(|o|!o.weiter_in.is_empty()).count(),"wandfugen":self.wandfugen.len(),
            "oeffnungsarten":arten,"toreInPlanAlsTuer":als_tuer,"quellen":self.quellzahl(),"bildanzahl":bildbezug::bildfolge(&self.quellen).len(),
            "ohneWandhoehe":ohne_hoehe,"ohneDicke":ohne_dicke,"ohneOeffnungshoehen":offen,"raeume":self.raeume.len(),"daecher":self.daecher.len(),"freigabe":false})
    }
}
