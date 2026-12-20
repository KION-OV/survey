//! Eine Verdeckung ist kein Beweis für eine geschlossene Wand. Der
//! Prüfauftrag hat deshalb keinen Ausschnitt und keine eigene Geometrie.
use super::{bildbezug, Modell, Punkt, Wand};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Vorschlag {
    pub waende: Vec<String>,
    pub bilder: Vec<usize>,
    pub beleg: String,
    pub blick: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Feld {
    id: String,
    art: String,
    ab: f64,
    breite: f64,
    bruestung: Option<f64>,
    hoehe: Option<f64>,
    weiter_in: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Stand {
    einheit: String,
    achse: [Punkt; 2],
    ebene: usize,
    staffel: String,
    fuss: Option<f64>,
    hoehe: Option<f64>,
    dicke: Option<f64>,
    felder: Vec<Feld>,
}
impl Stand {
    fn neu(m: &Modell, w: &Wand) -> Self {
        Self {
            einheit: m.einheit.clone(),
            achse: [w.a, w.b],
            ebene: w.ebene,
            staffel: w.staffel.clone(),
            fuss: m.wandfuss(w),
            hoehe: m.wandhoehe(w),
            dicke: w.dicke,
            felder: w
                .oeffnungen
                .iter()
                .map(|o| Feld {
                    id: o.id.clone(),
                    art: o.art.clone(),
                    ab: o.ab,
                    breite: o.breite,
                    bruestung: o.bruestung,
                    hoehe: o.hoehe,
                    weiter_in: o.weiter_in.clone(),
                })
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Vermerk {
    stand: Stand,
    pub geklaert: bool,
    pub begruendung: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Luecke {
    pub wand: String,
    pub bilder: Vec<usize>,
    pub beleg: String,
    pub blick: String,
    pub manuell: bool,
    stand: Stand,
    pub verlauf: Vec<Vermerk>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Offen,
    Geaendert,
    Fehlt,
    Geklaert,
}
impl Status {
    pub fn text(self) -> &'static str {
        match self {
            Self::Offen => "Nachaufnahme",
            Self::Geaendert => "Wand geändert",
            Self::Fehlt => "Wand fehlt",
            Self::Geklaert => "Geklärt",
        }
    }
}
impl Luecke {
    pub fn status(&self, m: &Modell) -> Status {
        let Some(w) = m.waende.iter().find(|w| w.id == self.wand) else {
            return Status::Fehlt;
        };
        let alt = self.verlauf.last();
        if Stand::neu(m, w) != *alt.map_or(&self.stand, |v| &v.stand) {
            Status::Geaendert
        } else if alt.is_some_and(|p| p.geklaert) {
            Status::Geklaert
        } else {
            Status::Offen
        }
    }
}

fn text_ok(t: &str) -> bool {
    !t.trim().is_empty() && t.len() <= 4096 && !t.contains('\0')
}
impl Modell {
    pub fn luecke(&self, wand: &str) -> Option<&Luecke> {
        self.sichtluecken.iter().find(|v| v.wand == wand)
    }
    pub fn sichtauftraege(&self) -> usize {
        self.sichtluecken
            .iter()
            .filter(|v| v.status(self) != Status::Geklaert)
            .count()
    }
    pub(super) fn luecken_pruefen(&self) -> Result<(), String> {
        if self.sichtluecken.is_empty() {
            return Ok(());
        }
        let n = bildbezug::bildfolge(&self.quellen).len();
        let mut gesehen = BTreeSet::new();
        if self.sichtluecken.len() > 4096 {
            return Err("Zu viele Wände zur Nachaufnahme.".into());
        }
        for v in &self.sichtluecken {
            if v.wand.trim().is_empty()
                || !gesehen.insert(&v.wand)
                || !text_ok(&v.beleg)
                || !text_ok(&v.blick)
                || (!v.manuell && v.bilder.is_empty())
                || v.bilder.len() > 48
                || v.bilder.iter().any(|&i| i == 0 || i > n)
                || v.bilder.iter().collect::<BTreeSet<_>>().len() != v.bilder.len()
                || v.verlauf.len() > 256
                || v.verlauf.iter().any(|e| !text_ok(&e.begruendung))
            {
                return Err(format!("{} · Für jede Wand genau einen Prüfauftrag mit Befund, gültigen Bildern und benötigtem Blick angeben.",v.wand));
            }
        }
        Ok(())
    }
    pub fn nachaufnahme(&mut self, auftraege: Vec<Vorschlag>, manuell: bool) -> Result<(), String> {
        if auftraege.is_empty()
            || auftraege.iter().any(|a| a.waende.is_empty())
            || auftraege.iter().map(|a| a.waende.len()).sum::<usize>() > 512
        {
            return Err("Für die Nachaufnahme 1 bis 512 eindeutige Wände angeben.".into());
        }
        let mut neu = Vec::new();
        for a in auftraege {
            for id in a.waende {
                let w = self
                    .waende
                    .iter()
                    .find(|w| w.id == id)
                    .ok_or_else(|| format!("{id} · Wand für die Nachaufnahme fehlt."))?;
                let stand = Stand::neu(self, w);
                neu.push(Luecke {
                    wand: id,
                    stand,
                    bilder: a.bilder.clone(),
                    beleg: a.beleg.trim().into(),
                    blick: a.blick.trim().into(),
                    manuell,
                    verlauf: Vec::new(),
                });
            }
        }
        let n = self.sichtluecken.len();
        self.sichtluecken.extend(neu);
        if let Err(e) = self.luecken_pruefen() {
            self.sichtluecken.truncate(n);
            return Err(e);
        }
        Ok(())
    }
    /// Nur die bewusste Entscheidung in der Oberfläche schließt einen Auftrag.
    /// Bei einer neuen Geometrie muss der Bezug erneut geprüft werden.
    pub fn sichtvermerk(
        &mut self,
        id: &str,
        geklaert: bool,
        begruendung: &str,
    ) -> Result<(), String> {
        if !text_ok(begruendung) {
            return Err("Befund und Beleg für die Entscheidung angeben.".into());
        }
        let w = self
            .waende
            .iter()
            .find(|w| w.id == id)
            .ok_or("Bitte die zugehörige Wand wiederherstellen.")?;
        let stand = Stand::neu(self, w);
        let v = self
            .sichtluecken
            .iter_mut()
            .find(|v| v.wand == id)
            .ok_or("Der Prüfauftrag fehlt.")?;
        if v.verlauf.len() >= 256 {
            return Err("Die Höchstzahl der Prüfvermerke wurde erreicht.".into());
        }
        v.verlauf.push(Vermerk {
            stand,
            geklaert,
            begruendung: begruendung.trim().into(),
        });
        Ok(())
    }
    pub fn sichtbericht(&self) -> Vec<serde_json::Value> {
        self.sichtluecken.iter().map(|v|{
            let s=v.status(self);
            serde_json::json!({"wand":v.wand,"status":s.text(),"offen":s!=Status::Geklaert,
                "auftrag":v, "hinweis":"Keine zusätzliche Öffnungsfläche berechnet. An der Wand gelten nur bereits modellierte Felder."})
        }).collect()
    }
}
