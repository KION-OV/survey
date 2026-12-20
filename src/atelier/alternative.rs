//! Zwei Erklärungen für dasselbe Bildmotiv sind keine zwei gezählten
//! Öffnungen. Eine ausdrücklich zurückgestellte Alternative bleibt am
//! eigenen Wandbezug gespeichert und kann einzeln wieder aufgenommen werden.
use super::{Modell, Oeffnung, Punkt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Paar {
    pub wand: String,
    pub id: String,
    pub stattdessen: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Detail {
    pub index: usize,
    pub name: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Vorschlag {
    pub paare: Vec<Paar>,
    pub beleg: String,
    #[serde(default)]
    pub details: Vec<Detail>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Ablage {
    pub wand: String,
    pub index: usize,
    pub a: Punkt,
    pub b: Punkt,
    pub oeffnung: Oeffnung,
    pub stattdessen: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Alternative {
    pub beleg: String,
    pub details: Vec<Detail>,
    pub objekte: Vec<Ablage>,
}

impl Modell {
    pub(crate) fn reserviert(&self, id: &str) -> bool {
        self.alternativen
            .iter()
            .flat_map(|a| &a.objekte)
            .any(|p| p.oeffnung.id == id)
    }
    pub(crate) fn zurueckstellen(&mut self, v: Vorschlag) -> Result<(), String> {
        if v.paare.is_empty()
            || v.paare.len() > 128
            || v.details.len() > 128
            || v.beleg.trim().is_empty()
            || v.beleg.len() > 6000
        {
            return Err(
                "Öffnungspaare und nachvollziehbare Begründung der Rückstellung angeben.".into(),
            );
        }
        let mut neu = self.clone();
        let mut ids = BTreeSet::new();
        let mut objekte = Vec::new();
        for p in v.paare {
            if !ids.insert(p.id.clone()) || !ids.insert(p.stattdessen.clone()) {
                return Err("Jede Kennung in der Gegenüberstellung nur einmal verwenden.".into());
            }
            let w = self
                .waende
                .iter()
                .find(|w| w.id == p.wand)
                .ok_or("Trägerwand der Alternative fehlt.")?;
            let (index, o) = w
                .oeffnungen
                .iter()
                .enumerate()
                .find(|(_, o)| o.id == p.id)
                .ok_or_else(|| format!("{} · Öffnung an {} fehlt.", p.id, w.id))?;
            let (ziel, a) = self
                .waende
                .iter()
                .find_map(|x| {
                    x.oeffnungen
                        .iter()
                        .find(|q| q.id == p.stattdessen)
                        .map(|q| (x, q))
                })
                .ok_or_else(|| format!("{} · Aktive Öffnung fehlt.", p.stattdessen))?;
            if w.id == ziel.id
                || w.fixiert
                || ziel.fixiert
                || o.art != a.art
                || o.anschlag.is_some()
                || o.plan_als_tuer
                || !o.weiter_in.is_empty()
                || !a.weiter_in.is_empty()
            {
                return Err(format!("{} und {} · Gleiche Art, verschiedene Wände, Fixierung, Anschläge und PLAN-Zuordnung prüfen. Geschossübergreifende Öffnungen separat klären.",o.id,a.id));
            }
            objekte.push(Ablage {
                wand: p.wand,
                index,
                a: w.a,
                b: w.b,
                oeffnung: o.clone(),
                stattdessen: p.stattdessen,
            });
        }
        let weg = objekte
            .iter()
            .map(|q| q.oeffnung.id.as_str())
            .collect::<BTreeSet<_>>();
        for w in &mut neu.waende {
            w.oeffnungen.retain(|o| !weg.contains(o.id.as_str()));
        }
        for e in &v.details {
            let d = neu
                .ausbau
                .as_mut()
                .and_then(|a| a.details.get_mut(e.index))
                .ok_or_else(|| format!("Detail {} fehlt.", e.index))?;
            if d.name != e.name || d.verdeckt || d.dach {
                return Err(format!(
                    "Detail {} · Name und Sichtbarkeit prüfen. Dachflächen bleiben geschützt.",
                    e.index
                ));
            }
            d.verdeckt = true;
        }
        neu.alternativen.push(Alternative {
            beleg: v.beleg,
            details: v.details,
            objekte,
        });
        neu.pruefen()?;
        neu.schutz_oben(self)?;
        *self = neu;
        Ok(())
    }
    /// Rekonstruktion aus gespeicherten Einzelwerten. Kein Rücksetzen
    /// zwischenzeitlicher Korrekturen am restlichen Projekt.
    fn wiederherstellen(&mut self, mut a: Alternative, fixierung: bool) -> Result<(), String> {
        for e in &a.details {
            let d = self
                .ausbau
                .as_mut()
                .and_then(|a| a.details.get_mut(e.index))
                .ok_or("Detail der Alternative fehlt.")?;
            if d.name != e.name || !d.verdeckt || d.dach {
                return Err(format!("Detail {} gehört zu einem zurückgestellten Vorschlag. Zuerst diesen wieder aufnehmen.",e.index));
            }
            d.verdeckt = false;
        }
        a.objekte.sort_by_key(|e| e.index);
        for e in a.objekte {
            let w = self
                .waende
                .iter_mut()
                .find(|w| w.id == e.wand)
                .ok_or_else(|| format!("{} · Wand des zurückgestellten Ansatzes fehlt.", e.wand))?;
            if fixierung && w.fixiert {
                return Err(format!(
                    "{} ist fixiert. Vor dem Wiederaufnehmen die Fixierung lösen.",
                    w.id
                ));
            }
            let mut o = e.oeffnung;
            if (e.b[0] - e.a[0]) * (w.b[0] - w.a[0]) + (e.b[1] - e.a[1]) * (w.b[1] - w.a[1]) < 0. {
                o.ab = w.laenge() - o.ab - o.breite;
                if o.ab.abs() <= 1e-8 {
                    o.ab = 0.;
                }
            }
            w.oeffnungen.insert(e.index.min(w.oeffnungen.len()), o);
        }
        Ok(())
    }
    pub(crate) fn wieder_aufnehmen(&mut self, index: usize) -> Result<(), String> {
        if index >= self.alternativen.len() {
            return Err("Die Rückstellung ist nicht mehr vorhanden.".into());
        }
        let mut neu = self.clone();
        let a = neu.alternativen.remove(index);
        neu.wiederherstellen(a, true)?;
        neu.pruefen()?;
        neu.schutz_oben(self)?;
        *self = neu;
        Ok(())
    }
    pub(super) fn alternativen_pruefen(&self) -> Result<(), String> {
        if self.alternativen.is_empty() {
            return Ok(());
        }
        if self.alternativen.len() > 512 {
            return Err("Zu viele zurückgestellte Gruppen.".into());
        }
        let mut alle = self.clone();
        let mut ziel = BTreeSet::new();
        for a in std::mem::take(&mut alle.alternativen).into_iter().rev() {
            if a.beleg.trim().is_empty()
                || a.beleg.len() > 6000
                || a.objekte.is_empty()
                || a.objekte.len() > 128
                || a.details.len() > 128
            {
                return Err("Umfang und Beleg der Rückstellung prüfen.".into());
            }
            for e in &a.objekte {
                if !ziel.insert(e.stattdessen.clone())
                    || e.oeffnung.anschlag.is_some()
                    || !e.oeffnung.weiter_in.is_empty()
                    || e.oeffnung.plan_als_tuer
                    || e.a.iter().chain(&e.b).any(|v| !v.is_finite())
                    || super::dist(e.a, e.b) < 1e-5
                    || !self.waende.iter().any(|w| {
                        w.id != e.wand && w.oeffnungen.iter().any(|o| o.id == e.stattdessen)
                    })
                {
                    return Err(format!("{} · Die aktive Alternative {} muss eindeutig auf einer anderen Wand erhalten bleiben.",e.oeffnung.id,e.stattdessen));
                }
            }
            alle.wiederherstellen(a, false)?;
        }
        // Ohne die beiseitegelegten Gruppen läuft die normale Prüfung
        // genau einmal. Auch die Rücknahme muss geometrisch möglich sein.
        alle.pruefen().map_err(|e| {
            format!("Die Änderung kollidiert mit einer Rückstellung. Zuerst wieder aufnehmen. {e}")
        })
    }
}
