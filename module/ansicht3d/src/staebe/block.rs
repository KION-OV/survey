//! Räumliche Gruppen. Eine ID gilt für ein Bauteil oder eine gesamte Biegeform.
//! SPDX-License-Identifier: AGPL-3.0-only
use super::*;

/// Deckende, beidseitig sichtbare Oberflächen mit gemeinsamer Kennung.
/// Die Dreiecke aus [`crate::Objekt::dreiecke`] lassen sich direkt übernehmen.
/// Linien, Marken und fachliche Verweise verwaltet der Host separat.
#[derive(Clone, Debug)]
pub struct Bauteil {
    /// Eindeutige Nummer im selben Namensraum wie die Bewehrung.
    pub id: u32,
    /// Dreiecksecken in Weltmetern und Grundfarbe in sRGB.
    pub dreiecke: Vec<([Punkt; 3], Rgb)>,
}
#[derive(Debug)]
pub(super) enum Inhalt {
    Gerade(Vec<Stab>),
    Gebogen(Vec<Kontur>, f64),
    Flaechen(Vec<Bauteil>),
}
impl Block {
    /// Baut einen Block mit bis zu 16 384 Biegeformen und 262 144 Mantelabschnitten.
    pub fn gebogen(nummer: u32, daten: Vec<Biegestab>) -> Result<Self, String> {
        let mut b = Self::leer(nummer, daten.len())?;
        let mut ids = HashSet::new();
        let mut fehler: f64 = 0.;
        let mut formen = Vec::with_capacity(daten.len());
        let mut summe = 0;
        for s in daten {
            if s.id == 0 || !ids.insert(s.id) {
                return Err("Ungültige oder doppelte Stabnummer.".into());
            }
            let k = Kontur::neu(s)?;
            summe += k.anzahl();
            if summe > 262144 {
                return Err("Zu viele Biegeabschnitte im Block.".into());
            }
            fehler = fehler.max(k.fehler);
            b.radius = b.radius.max(k.stab.radius);
            let r = f64::from(k.stab.radius);
            for &p in &k.stab.punkte {
                b.erweitern(p, r)
            }
            k.teile(false, |s, _| {
                for p in s.achse {
                    b.erweitern(p, r)
                }
            });
            formen.push(k);
        }
        b.inhalt = Inhalt::Gebogen(formen, fehler);
        Ok(b)
    }
    /// Bündelt bis zu 16 384 Bauteile mit zusammen maximal 262 144 Dreiecken.
    /// Die Flächen nehmen am selben Tiefentest wie die Bewehrung teil.
    pub fn bauteile(nummer: u32, daten: Vec<Bauteil>) -> Result<Self, String> {
        let mut b = Self::leer(nummer, daten.len())?;
        let mut ids = HashSet::new();
        let mut summe = 0;
        for o in &daten {
            summe += o.dreiecke.len();
            if o.id == 0 || !ids.insert(o.id) || o.dreiecke.is_empty() || summe > 262144 {
                return Err("Ungültige Bauteilnummer oder Dreiecksanzahl.".into());
            }
            for &(punkte, _) in &o.dreiecke {
                let [a, x, y] = punkte;
                if punkte
                    .iter()
                    .flatten()
                    .any(|q| !q.is_finite() || q.abs() > 1e9)
                    || norm(crate::kreuz(minus(x, a), minus(y, a))) < 1e-14
                {
                    return Err("Ungültiges Bauteildreieck.".into());
                }
                for p in punkte {
                    b.erweitern(p, 0.)
                }
            }
        }
        b.inhalt = Inhalt::Flaechen(daten);
        Ok(b)
    }
    fn leer(nummer: u32, n: usize) -> Result<Self, String> {
        if !(1..=16384).contains(&n) {
            return Err("Ein Block benötigt 1 bis 16 384 Objekte.".into());
        }
        Ok(Self {
            nummer,
            inhalt: Inhalt::Gerade(vec![]),
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
            radius: 0.,
        })
    }
    fn erweitern(&mut self, p: Punkt, r: f64) {
        for j in 0..3 {
            self.min[j] = self.min[j].min(p[j] - r);
            self.max[j] = self.max[j].max(p[j] + r);
        }
    }
    pub(super) fn len(&self) -> usize {
        match &self.inhalt {
            Inhalt::Gerade(s) => s.len(),
            Inhalt::Gebogen(s, _) => s.len(),
            Inhalt::Flaechen(o) => o.len(),
        }
    }
    pub(super) fn id(&self, i: usize) -> u32 {
        match &self.inhalt {
            Inhalt::Gerade(s) => s[i].id,
            Inhalt::Gebogen(s, _) => s[i].stab.id,
            Inhalt::Flaechen(o) => o[i].id,
        }
    }
    pub(super) fn grob(&self, c: &Camera) -> bool {
        matches!(&self.inhalt,Inhalt::Gebogen(_,fehler) if self.fern(c) && fehler*f64::from(c.scale)<0.5)
    }
}
pub(super) fn helligkeit([a, b, c]: [Punkt; 3]) -> f32 {
    crate::bild::licht(crate::einheit(crate::kreuz(minus(b, a), minus(c, a))))
}
