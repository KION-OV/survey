//! Befund der Begehung. Räumliche Vermutungen bleiben von einer gebauten
//! Treppe getrennt. Nur bestehende Bauteile werden als Ortsbezug verwendet.
use super::{bildbezug, kamerabild, Modell, Punkt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Videoweg {
    #[default]
    Bildfolge,
    Leser,
    Original,
}
impl Videoweg {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Bildfolge => "Bildfolge",
            Self::Leser => "Lokaler Videoleser",
            Self::Original => "Originalvideo an ChatGPT",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Quelle {
    pub nr: usize,
    pub name: String,
    pub sha: String,
    pub weg: String,
    pub von: f64,
    pub bis: f64,
    pub tonspur: bool,
    pub ton: Vec<[f64; 2]>,
    pub bildzeiten: Vec<f64>,
    pub bilder: Vec<usize>,
    /// Originalzeit des Werkzeugs und zugehöriger lokaler Frame für die Wiedergabe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lokalzeiten: Vec<[f64; 2]>,
    /// Von, bis, Anzahl wirklich gelieferter Bilder. Ein Werkzeugfenster ist
    /// keine Aussage, dass jedes Bild darin betrachtet wurde.
    pub details: Vec<[f64; 3]>,
}

impl Quelle {
    pub fn titel(&self) -> &'static str {
        match self.weg.as_str() {
            "foto" => "Foto",
            "original" => "OpenAI Video Understanding",
            "leser" => "Lokaler Videoleser",
            _ => "Bildfolge",
        }
    }
    pub fn zahl(&self) -> usize {
        match self.weg.as_str() {
            "foto" => 1,
            "original" => self.details.iter().map(|d| d[2] as usize).sum(),
            _ => self.bildzeiten.len(),
        }
    }
    pub fn dauer_ton(&self) -> f64 {
        let mut fenster = self.ton.clone();
        fenster.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut bis = self.von;
        let mut dauer = 0.;
        for [a, b] in fenster {
            dauer += (b - bis.max(a)).max(0.);
            bis = bis.max(b);
        }
        dauer.min(self.bis - self.von)
    }
    pub fn tonluecken(&self) -> Vec<[f64; 2]> {
        let mut aus = Vec::new();
        if self.ton.is_empty() {
            return aus;
        }
        let mut ton = self.ton.clone();
        ton.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut bis = self.von;
        for [anfang, ende] in ton.into_iter().chain([[self.bis, self.bis]]) {
            if anfang - bis > 0.05 {
                aus.push([bis, anfang]);
            }
            bis = bis.max(ende);
        }
        aus
    }
    pub fn kurz(&self) -> String {
        if self.weg == "foto" {
            return format!("{} · Foto", self.name);
        }
        let ton = if !self.tonspur {
            "ohne Tonspur".to_owned()
        } else if self.ton.is_empty() {
            "Ton nicht ausgewertet".to_owned()
        } else {
            format!(
                "{:.1} von {:.1} s Ton",
                self.dauer_ton(),
                self.bis - self.von
            )
        };
        format!(
            "{} · {} {} · {}",
            self.titel(),
            self.zahl(),
            if self.zahl() == 1 { "Bild" } else { "Bilder" },
            ton.replace('.', ",")
        )
    }
    fn pruefen(&self, i: usize, belege: &[bildbezug::Aufnahme]) -> Result<(), String> {
        let zeit = |s: f64| s.is_finite() && s >= self.von - 0.05 && s <= self.bis + 0.05;
        let foto = self.weg == "foto";
        if self.nr != i + 1
            || self.name.is_empty()
            || self.name.contains(['/', ':', '\\', '\0'])
            || !matches!(
                self.weg.as_str(),
                "foto" | "bildfolge" | "leser" | "original"
            )
            || !self.von.is_finite()
            || !self.bis.is_finite()
            || self.von < 0.
            || (if foto {
                self.bis != 0.
                    || self.von != 0.
                    || self.tonspur
                    || !self.bildzeiten.is_empty()
                    || !self.details.is_empty()
            } else {
                self.bis <= self.von
            })
            || self.bilder.is_empty()
            || self.bilder.len() > 8192
            || !gueltig(&self.sha)
            || self.bilder.iter().collect::<BTreeSet<_>>().len() != self.bilder.len()
            || (foto && self.bilder.len() != 1)
            || self.bilder.iter().any(|k| {
                k.checked_sub(1)
                    .and_then(|j| belege.get(j))
                    .is_none_or(|b| {
                        b.sha != self.sha
                            || b.name != self.name
                            || b.zeit.is_none() != foto
                            || if foto {
                                false
                            } else {
                                b.zeit
                                    .as_ref()
                                    .and_then(|t| t.strip_suffix(" s")?.parse::<f64>().ok())
                                    .is_none_or(|t| {
                                        if self.weg == "original" {
                                            !self
                                                .lokalzeiten
                                                .iter()
                                                .any(|[_, u]| (*u - t).abs() <= 0.001)
                                        } else {
                                            !self.bildzeiten.iter().any(|x| (*x - t).abs() <= 0.001)
                                        }
                                    })
                            }
                    })
            })
            || self.details.len() > 512
            || self.ton.len() > 512
            || self.bildzeiten.len() > 8192
            || self.lokalzeiten.len() > self.bildzeiten.len()
            || self.lokalzeiten.iter().any(|[a, b]| {
                self.weg != "original"
                    || !self.bildzeiten.contains(a)
                    || !zeit(*b)
                    || (*a - *b).abs() > 0.126
            })
            || self.bildzeiten.iter().any(|t| !zeit(*t))
            || self.details.iter().any(|[a, b, n]| {
                !zeit(*a) || !zeit(*b) || b <= a || !(0.0..=8192.).contains(n) || n.fract() != 0.
            })
            || self
                .ton
                .iter()
                .any(|[a, b]| !self.tonspur || !zeit(*a) || !zeit(*b) || b <= a)
            || self.zahl() == 0
        {
            return Err(format!(
                "Medium {} · Quelle, Laufzeit, Bild- oder Tonbezug prüfen.",
                self.nr
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Stelle {
    pub medium: usize,
    pub art: String,
    pub von: Option<f64>,
    pub bis: Option<f64>,
    pub text: String,
}
impl Stelle {
    pub fn zeit(&self) -> String {
        if let (Some(a), Some(b)) = (self.von, self.bis) {
            return format!("{a:.1}–{b:.1} s").replace('.', ",");
        }
        format!("Foto {}", self.medium)
    }
    fn pruefen(&self, quelle: &Quelle) -> bool {
        if self.text.trim().is_empty() || self.text.len() > 3600 {
            return false;
        }
        if quelle.weg == "foto" {
            return self.art == "Bild" && self.von.is_none() && self.bis.is_none();
        }
        let (Some(a), Some(b)) = (self.von, self.bis) else {
            return false;
        };
        if !a.is_finite()
            || !b.is_finite()
            || b < a
            || a < quelle.von - 0.05
            || b > quelle.bis + 0.05
        {
            return false;
        }
        match self.art.as_str() {
            "Bild" => quelle
                .bildzeiten
                .iter()
                .any(|t| *t >= a - 0.5 && *t <= b + 0.5),
            "Sprache" | "Geräusch" => {
                let mut teile = quelle.ton.clone();
                teile.sort_by(|a, b| a[0].total_cmp(&b[0]));
                let mut ende = a;
                for [x, y] in teile {
                    if x <= ende + 0.05 && y >= ende - 0.05 {
                        ende = ende.max(y);
                        if ende + 0.05 >= b {
                            return true;
                        }
                    }
                }
                false
            }
            _ => false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Zugang {
    pub name: String,
    pub ort: String,
    pub anker: Vec<String>,
    /// Nummern im ausdrücklich referenzierten Modellstand, ab 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub treppen: Vec<usize>,
    /// 1-basiert, wie in der Anzeige und im Prüfbericht.
    pub stellen: Vec<usize>,
    pub indizien: String,
    pub alternative: String,
    pub nachaufnahme: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Befund {
    pub befund: String,
    pub stellen: Vec<Stelle>,
    pub stiegen: Vec<Zugang>,
    pub offen: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Zuordnung {
    pub stand: String,
    pub nr: usize,
    pub anker: Vec<String>,
    /// Nummern im ausdrücklich referenzierten Modellstand, ab 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub treppen: Vec<usize>,
    pub notiz: String,
    pub verworfen: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Begehung {
    pub lauf: String,
    pub stand: String,
    pub quellen: Vec<Quelle>,
    pub ergebnis: Befund,
    pub mit_ton: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zuordnung: Vec<Zuordnung>,
}

impl Befund {
    /// Nur beim Eingang einer neuen Modellausgabe. Gespeicherte Projekte
    /// werden streng geprüft, nie beim Laden stillschweigend korrigiert.
    pub(crate) fn pruefe_stellen(&mut self, quellen: &[Quelle]) {
        let mut neu = Vec::new();
        let mut ziele = Vec::new();
        let mut verworfen = Vec::new();
        for (i, s) in self.stellen.drain(..).enumerate() {
            let q = s.medium.checked_sub(1).and_then(|j| quellen.get(j));
            if q.is_some_and(|x| s.pruefen(x)) {
                neu.push(s);
                ziele.push(Some(neu.len()));
            } else {
                verworfen.push(format!("{} ({}, {})", i + 1, s.art, s.zeit()));
                ziele.push(None);
            }
        }
        if !verworfen.is_empty() {
            self.offen.push(format!(
                "Quelle oder Zeitabschnitt nicht belegt. Aus der Antwort des Agenten ausgeschlossen · {}",
                verworfen.join(", ")
            ));
        }
        self.stellen = neu;
        self.stiegen.retain_mut(|z| {
            let mut ids = BTreeSet::new();
            let anzahl = z.stellen.len();
            z.stellen = z
                .stellen
                .iter()
                .filter_map(|n| ziele.get(n.checked_sub(1)?).copied().flatten())
                .filter(|n| ids.insert(*n))
                .collect();
            let vorhanden = z
                .stellen
                .iter()
                .any(|n| matches!(self.stellen[*n - 1].art.as_str(), "Bild" | "Sprache"));
            if !vorhanden {
                self.offen.push(format!(
                    "{} · Kein prüfbarer Bild- oder Sprachbeleg. Vermutung nicht zugeordnet.",
                    z.name
                ));
            } else if anzahl != z.stellen.len() {
                self.offen.push(format!(
                    "{} · Belege unvollständig oder doppelt. Zuordnung gegenprüfen.",
                    z.name
                ));
            }
            vorhanden
        });
    }
}

pub struct Lage {
    pub wand: usize,
    pub loch: Option<usize>,
    pub mitte: Punkt,
}
pub fn anker(m: &Modell, kennung: &str) -> Option<Lage> {
    for (i, w) in m.waende.iter().enumerate() {
        if w.id == kennung {
            return Some(Lage {
                wand: i,
                loch: None,
                mitte: w.punkt(w.laenge() * 0.5),
            });
        }
        if let Some((j, o)) = w
            .oeffnungen
            .iter()
            .enumerate()
            .find(|(_, o)| o.id == kennung)
        {
            return Some(Lage {
                wand: i,
                loch: Some(j),
                mitte: w.punkt(o.ab + 0.5 * o.breite),
            });
        }
    }
    None
}

fn gueltig(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|c| c.is_ascii_hexdigit())
}

impl Begehung {
    pub fn wahl(&self, i: usize) -> Option<&Zuordnung> {
        self.zuordnung.iter().rev().find(|z| z.nr == i + 1)
    }
    pub fn bezug(&self, i: usize) -> (&str, &[String]) {
        match self.wahl(i) {
            Some(z) => (&z.stand, &z.anker),
            None => (&self.stand, &self.ergebnis.stiegen[i].anker),
        }
    }
    pub fn modelltreppen(&self, i: usize) -> &[usize] {
        self.wahl(i)
            .map_or(&self.ergebnis.stiegen[i].treppen, |z| &z.treppen)
    }
    pub fn titel(&self) -> String {
        let stellen = &self.ergebnis.stellen;
        let sprache = stellen.iter().filter(|s| s.art == "Sprache").count();
        let anzahl = self.ergebnis.stiegen.len();
        let sprachbefund = match sprache {
            0 if self.quellen.iter().all(|q| q.weg == "foto") => String::new(),
            0 if !self.mit_ton => " · Ton aus".into(),
            0 if self.quellen.iter().all(|q| !q.tonspur) => " · Keine Tonspur".into(),
            0 => " · Keine Sprachaussage".into(),
            1 => " · 1 Sprachhinweis".into(),
            _ => format!(" · {sprache} Sprachhinweise"),
        };
        format!(
            "{}{sprachbefund} · {} {}",
            match anzahl {
                0 => "Stiegenhaus offen".into(),
                1 => "1 Hinweis zur Treppenlage".into(),
                _ => format!("{anzahl} Hinweise zur Treppenlage"),
            },
            stellen.len(),
            if stellen.len() == 1 {
                "Beleg"
            } else {
                "Belege"
            }
        )
    }
    pub fn pruefen(&self, m: &Modell, stand: &str) -> Result<(), String> {
        let alle = bildbezug::bildfolge(&m.quellen);
        let b = &self.ergebnis;
        if !gueltig(&self.stand)
            || self.lauf.is_empty()
            || self.lauf.len() > 256
            || self.quellen.is_empty()
            || self.quellen.len() > 48
            || b.befund.trim().is_empty()
            || b.befund.len() > 12000
            || b.stellen.len() > 240
            || b.stiegen.len() > 64
            || b.offen.len() > 96
            || b.offen.iter().any(|s| s.len() > 2500)
            || self.zuordnung.len() > 2048
        {
            return Err("Umfang und Modellbezug der Begehung prüfen.".into());
        }
        let mut sha = BTreeSet::new();
        for (i, q) in self.quellen.iter().enumerate() {
            q.pruefen(i, &alle)?;
            if !sha.insert(&q.sha) || (!self.mit_ton && !q.ton.is_empty()) {
                return Err("Quelle doppelt oder Ton im Auftrag abgewählt.".into());
            }
        }
        for (i, s) in b.stellen.iter().enumerate() {
            if s.medium
                .checked_sub(1)
                .and_then(|j| self.quellen.get(j))
                .is_none_or(|q| !s.pruefen(q))
            {
                return Err(format!(
                    "Beleg {} · Zeitmarke, Ton oder Quelle stimmt nicht mit der Sichtung überein.",
                    i + 1
                ));
            }
        }
        let pruefe = |h: &str, ids: &[String]| {
            gueltig(h)
                && ids.len() <= 96
                && ids.iter().collect::<BTreeSet<_>>().len() == ids.len()
                && ids.iter().all(|id| {
                    !id.trim().is_empty()
                        && id.len() <= 256
                        && (stand != h || anker(m, id).is_some())
                })
        };
        let lauf_ok = |h: &str, nrn: &[usize]| {
            nrn.len() <= 512
                && nrn.iter().collect::<BTreeSet<_>>().len() == nrn.len()
                && nrn
                    .iter()
                    .all(|n| (1..=512).contains(n) && (stand != h || *n <= m.treppen.len()))
        };
        for (i, e) in b.stiegen.iter().enumerate() {
            if !pruefe(&self.stand, &e.anker)
                || !lauf_ok(&self.stand, &e.treppen)
                || e.stellen.is_empty()
                || e.stellen.len() > 96
                || e.stellen.iter().any(|&n| n == 0 || n > b.stellen.len())
                || !e
                    .stellen
                    .iter()
                    .any(|&n| matches!(b.stellen[n - 1].art.as_str(), "Bild" | "Sprache"))
                || [
                    &e.name,
                    &e.ort,
                    &e.indizien,
                    &e.alternative,
                    &e.nachaufnahme,
                ]
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > 2400)
            {
                return Err(format!(
                    "Stiegenhaus {} · Bauteil, Indizien, Gegenprobe oder Beleg prüfen.",
                    i + 1
                ));
            }
        }
        if self.zuordnung.iter().any(|z| {
            z.nr == 0
                || z.nr > b.stiegen.len()
                || !pruefe(&z.stand, &z.anker)
                || !lauf_ok(&z.stand, &z.treppen)
                || z.notiz.trim().is_empty()
                || z.notiz.len() > 1500
                || z.verworfen && (!z.anker.is_empty() || !z.treppen.is_empty())
        }) {
            return Err("Korrektur der Stiegenhauszuordnung prüfen.".into());
        }
        Ok(())
    }
}
impl Modell {
    pub fn begehungen_pruefen(&self) -> Result<(), String> {
        if self.begehungen.is_empty() {
            return Ok(());
        }
        if self.begehungen.len() > 96 {
            return Err("Höchstens 96 Begehungen je Modellstand.".into());
        }
        let stand = kamerabild::stand(self);
        let mut laeufe = BTreeSet::new();
        for r in &self.begehungen {
            if !laeufe.insert(&r.lauf)
                || !self.protokoll.iter().any(|p| {
                    p.id == r.lauf
                        && r.quellen.iter().all(|q| {
                            q.bilder.iter().all(|n| p.bilder.contains(n))
                                && p.quellen.iter().any(|s| {
                                    s.rsplit_once(" · SHA256 ").is_some_and(|(name, rest)| {
                                        name == q.name && rest.starts_with(&q.sha)
                                    })
                                })
                        })
                })
            {
                return Err("Begehung ohne eindeutiges Aufrufprotokoll.".into());
            }
            r.pruefen(self, &stand)?;
        }
        Ok(())
    }
    pub fn stiege_zuordnen(
        &self,
        lauf: &str,
        nr: usize,
        anker: Vec<String>,
        treppen: Vec<usize>,
        notiz: &str,
        verworfen: bool,
    ) -> Result<Self, String> {
        let mut m = self.clone();
        let stand = kamerabild::stand(self);
        let r = m
            .begehungen
            .iter_mut()
            .find(|r| r.lauf == lauf)
            .ok_or("Begehung nicht vorhanden.")?;
        r.zuordnung.push(Zuordnung {
            stand,
            nr,
            anker,
            treppen,
            notiz: notiz.trim().into(),
            verworfen,
        });
        m.pruefen()?;
        Ok(m)
    }
}

pub fn bericht(m: &Modell) -> serde_json::Value {
    use serde_json::json;
    if m.begehungen.is_empty() {
        return json!([]);
    }
    let stand = kamerabild::stand(m);
    let mut liste = Vec::new();
    for r in &m.begehungen {
        let mut orte = Vec::new();
        for (i, s) in r.ergebnis.stiegen.iter().enumerate() {
            let (h, ids) = r.bezug(i);
            let verworfen = r.wahl(i).is_some_and(|z| z.verworfen);
            let mut bezuege = Vec::new();
            let mut laeufe = Vec::new();
            if h == stand && !verworfen {
                for &nr in r.modelltreppen(i) {
                    if let Some(t) = nr.checked_sub(1).and_then(|j| m.treppen.get(j)) {
                        laeufe.push(json!({"nr":nr,"von":m.ebenen[t.ebene].name,"bis":m.ebenen[t.ebene+1].name,
                            "teil":t.staffel,"lauflinie":t.linie,"modellbreite":t.breite,
                            "steigungenImModell":t.steigungen,"quelle":t.quelle}));
                    }
                }
                for id in ids {
                    if let Some(q) = anker(m, id) {
                        let w = &m.waende[q.wand];
                        bezuege.push(json!({"id":id,"wand":w.id,"ebene":w.ebene,"geschoss":m.ebenen[w.ebene].name,
                            "achspunkt":q.mitte,"teil":w.staffel,"wandfuss":m.wandfuss(w)}));
                    }
                }
            }
            orte.push(
                json!({"nr":i+1,"name":s.name,"aktuell":h==stand,"verworfen":verworfen,
                "zuordnung":r.wahl(i),"bezug":bezuege,"treppenImModell":laeufe}),
            );
        }
        liste.push(json!({"begehung":r,"lage":orte,"einheit":m.einheit,"masskontrolle":false,
            "tonluecken":r.quellen.iter().filter(|q|!q.ton.is_empty()).map(|q|json!({"medium":q.nr,"sekunden":q.tonluecken()})).collect::<Vec<_>>(),
            "hinweis":"Vermutete Erschließung. Achspunkte der verknüpften Bauteile zeigen den Suchbereich. Der Stiegenlauf und seine Innenabmessungen sind dadurch nicht belegt."}));
    }
    json!(liste)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::atelier::{werkzeuge::Lauf, Oeffnung, Wand};
    use serde_json::json;
    pub(crate) fn begehung() -> Modell {
        let mut m = Modell::neu();
        m.waende.push(Wand {
            id: "W".into(),
            b: [8., 0.],
            oeffnungen: vec![Oeffnung {
                id: "E".into(),
                art: "Tür".into(),
                ab: 1.,
                breite: 1.2,
                ..Default::default()
            }],
            ..Default::default()
        });
        let k = "a".repeat(64);
        m.quellen
            .push(format!("Hof.mp4 · SHA256 {k} · 1.000 s, 4.000 s"));
        let lauf = String::from("Testlauf");
        m.protokoll.push(Lauf {
            id: lauf.clone(),
            auftrag: "Zugang?".into(),
            antwort: "Offen".into(),
            internet: false,
            quellen: m.quellen.clone(),
            bilder: vec![1, 2],
            aufrufe: vec![],
            ansichten: 0,
            ueberlagerungen: vec![],
            suche: vec![],
        });
        let q = Quelle {
            nr: 1,
            name: "Hof.mp4".into(),
            sha: k,
            weg: "original".into(),
            von: 0.,
            bis: 10.,
            tonspur: true,
            ton: vec![[3., 7.], [7., 10.], [0., 5.]],
            bildzeiten: vec![1., 4.005],
            bilder: vec![1, 2],
            lokalzeiten: vec![[1., 1.], [4.005, 4.]],
            details: vec![[0., 10., 2.]],
        };
        let b: Befund=serde_json::from_value(json!({"befund":"Podest offen","stellen":[
            {"medium":1,"art":"Bild","von":1.0,"bis":1.0,"text":"Tür"},
            {"medium":1,"art":"Sprache","von":0.0,"bis":10.0,"text":"Hofzugang"}
        ],"stiegen":[{"name":"Hof","ort":"Zugang","anker":["E"],"stellen":[1,2],
        "indizien":"Versatz","alternative":"Wohnung","nachaufnahme":"Innen zum Podest"}],"offen":[]})).unwrap();
        m.begehungen.push(Begehung {
            lauf,
            stand: kamerabild::stand(&m),
            quellen: vec![q],
            ergebnis: b,
            mit_ton: true,
            zuordnung: vec![],
        });
        m
    }

    #[test]
    fn tonueberdeckung_zeitfenster_und_tatsaechliche_bilder() {
        let mut m = begehung();
        m.pruefen().unwrap();
        let r = &mut m.begehungen[0];
        let q = &mut r.quellen[0];
        assert_eq!(q.dauer_ton(), 10.);
        assert!(q.tonluecken().is_empty());
        q.ton.remove(0);
        assert_eq!(q.dauer_ton(), 8.);
        assert_eq!(q.tonluecken(), vec![[5., 7.]]);
        let e = &mut r.ergebnis;
        assert!(!e.stellen[1].pruefen(q));
        let mut s = e.stellen[0].clone();
        s.von = Some(8.);
        s.bis = Some(9.);
        assert!(!s.pruefen(q)); // Abruffenster 0–10 allein belegt kein Bild.
        e.stellen.insert(0, s);
        e.stiegen[0].stellen = vec![0, 1, 2, 2, 3, 7];
        e.pruefe_stellen(&r.quellen);
        assert_eq!(e.stiegen[0].stellen, vec![1]);
        assert_eq!(e.stellen.len(), 1);
        assert_eq!(e.stellen[0].art, "Bild");
        assert!(!e.offen.is_empty());
        m.pruefen().unwrap();
        m.begehungen[0].quellen[0].sha = "b".repeat(64);
        assert!(m.pruefen().is_err());
    }
    #[test]
    fn stiegenlauf_mit_geschossbezug_nur_im_passenden_stand() {
        let mut t = begehung();
        t.ebenen.push(crate::atelier::Ebene {
            name: "OG".into(),
            z: Some(3.),
            ..Default::default()
        });
        t.treppen.push(crate::atelier::Treppe {
            ebene: 0,
            linie: vec![[1., 1.], [1., 4.]],
            breite: 1.,
            steigungen: 12,
            quelle: "Test".into(),
            ..Default::default()
        });
        assert!(t
            .stiege_zuordnen("Testlauf", 1, vec![], vec![2], "Offen", false)
            .is_err());
        assert!(t
            .stiege_zuordnen("Testlauf", 1, vec![], vec![1, 1], "Abgleich", false)
            .is_err());
        t = t
            .stiege_zuordnen("Testlauf", 1, vec![], vec![1], "Abgleich", false)
            .unwrap();
        let mut t: Modell = serde_json::from_slice(&serde_json::to_vec(&t).unwrap()).unwrap();
        t.pruefen().unwrap();
        let d = bericht(&t);
        let treppe = &d[0]["lage"][0]["treppenImModell"][0];
        assert_eq!(treppe["von"], "EG");
        assert_eq!(treppe["bis"], "OG");
        assert_eq!(treppe["nr"], 1);
        t.treppen[0].breite = 1.1;
        t.pruefen().unwrap();
        assert_eq!(bericht(&t)[0]["lage"][0]["treppenImModell"], json!([]));
        assert_eq!(t.begehungen[0].modelltreppen(0), &[1]);
    }

    #[test]
    fn stiegenhaus_zuordnen_ablehnen_und_bei_standwechsel_loesen() {
        let m = begehung();
        assert_eq!(
            bericht(&m)[0]["lage"][0]["bezug"][0]["achspunkt"],
            json!([1.6, 0.0])
        );
        assert!(m
            .stiege_zuordnen("Testlauf", 1, vec!["X".into()], vec![], "Lage", false)
            .is_err());
        let n = m
            .stiege_zuordnen(
                "Testlauf",
                1,
                vec!["W".into()],
                vec![],
                "An der Wand",
                false,
            )
            .unwrap();
        let mut k = n
            .stiege_zuordnen("Testlauf", 1, vec![], vec![], "Gegenbeleg", true)
            .unwrap();
        assert_eq!(bericht(&k)[0]["lage"][0]["bezug"], json!([]));
        assert_eq!(k.waende, m.waende);
        k.begehungen[0].zuordnung.pop();
        assert_eq!(n, k);
        let mut n: Modell = serde_json::from_slice(&serde_json::to_vec(&n).unwrap()).unwrap();
        n.pruefen().unwrap();
        assert_eq!(bericht(&n)[0]["lage"][0]["bezug"][0]["id"], "W");
        n.waende[0].b[1] = 0.1;
        n.pruefen().unwrap();
        assert_eq!(bericht(&n)[0]["lage"][0]["aktuell"], false);
        assert_eq!(bericht(&n)[0]["lage"][0]["bezug"], json!([]));
        assert_ne!(n.begehungen[0].stand, kamerabild::stand(&n));
        n.protokoll.clear();
        assert!(n.pruefen().is_err());
    }
}
