//! Ausschnitt und Arbeitsmenge sind unabhängig. Beim Drehen sollen bereits
//! geladene Nachbarfelder im Speicher bleiben können.
//! SPDX-License-Identifier: AGPL-3.0-only
use super::*;

/// Achsenparalleler Schnittkasten mit sechs inklusiven Grenzen in Weltmetern.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kasten {
    pub(super) min: Punkt,
    pub(super) max: Punkt,
}
impl Kasten {
    /// Verwirft nicht endliche Koordinaten und leere Intervalle.
    pub fn neu(min: Punkt, max: Punkt) -> Result<Self, String> {
        if (0..3).any(|j| !min[j].is_finite() || !max[j].is_finite() || min[j] >= max[j]) {
            return Err("Ungültiger Schnittkasten.".into());
        }
        Ok(Self { min, max })
    }
    /// Beide Ecken, jeweils in der Reihenfolge X, Y, Z.
    pub fn grenzen(self) -> [Punkt; 2] {
        [self.min, self.max]
    }
    /// Gemeinsame Punkte mit der angegebenen Hülle, einschließlich Berührung.
    pub fn schneidet(self, min: Punkt, max: Punkt) -> bool {
        (0..3).all(|j| self.min[j] <= max[j] && self.max[j] >= min[j])
    }
}
impl Bestand {
    /// Beschneidet alle Objekte zusätzlich zur einzelnen Schnittebene.
    /// None stellt die unbeschnittene Ansicht wieder her.
    pub fn schneiden(&mut self, kasten: Option<Kasten>) {
        if self.kasten != kasten {
            self.kasten = kasten;
            self.stand = Arc::new(())
        }
    }
    /// Der Host bestätigt, dass die genannten massiven Blöcke zusammen
    /// den Stabblock vollständig umschließen. Die Engine prüft den Einschluss
    /// geometrisch nicht. Sie überspringt den Stahl nur ohne Schnitt, Isolation
    /// oder Durchsicht und nur solange alle Hüllen unverändert sichtbar sind.
    /// Eine leere Liste entfernt die Zuordnung.
    pub fn eingeschlossen(&mut self, stahl: u32, beton: &[u32]) -> Result<(), String> {
        if !self
            .bloecke
            .get(&stahl)
            .is_some_and(|b| !matches!(b.inhalt, Inhalt::Flaechen(_)))
        {
            return Err("Stabblock fehlt.".into());
        }
        let mut h = Vec::new();
        for nr in beton {
            let b = self
                .bloecke
                .get(nr)
                .filter(|b| matches!(b.inhalt, Inhalt::Flaechen(_)))
                .ok_or("Bauteilblock fehlt.")?;
            h.push((*nr, Arc::downgrade(b)));
        }
        if h.is_empty() {
            self.huellen.remove(&stahl);
        } else {
            self.huellen.insert(stahl, h);
        }
        self.stand = Arc::new(());
        Ok(())
    }
    /// Aktive sechs Grenzen des Modells.
    pub fn kasten(&self) -> Option<Kasten> {
        self.kasten
    }
    /// Zeichnet die Dreiecke eines Blocks mit 16 % Deckkraft je Fläche.
    /// Die Auswahl geht durch diese Flächen hindurch. Bei Isolation bleibt ein
    /// einzelnes Bauteil deckend. Gibt bei unbekanntem Block oder Stäben false zurück.
    pub fn durchsicht(&mut self, nr: u32, an: bool) -> bool {
        if !self
            .bloecke
            .get(&nr)
            .is_some_and(|b| matches!(b.inhalt, Inhalt::Flaechen(_)))
        {
            return false;
        }
        let wechsel = if an {
            self.glas.insert(nr)
        } else {
            self.glas.remove(&nr)
        };
        if wechsel {
            self.stand = Arc::new(())
        }
        true
    }
    pub(super) fn transparent(&self, b: &Block) -> bool {
        self.einzeln.is_none() && self.glas.contains(&b.nummer)
    }
    /// Richtungslicht am Stabmantel mit atmosphärischer Tiefenstaffelung.
    /// Der ID-Modus behält die unveränderten Kennfarben.
    pub fn raumlicht(&mut self, an: bool) {
        if self.licht != an {
            self.licht = an;
            self.stand = Arc::new(())
        }
    }
    /// Liefert den räumlichen Block eines geladenen Objekts, auch bei Verdeckung.
    pub fn blocknummer(&self, id: u32) -> Option<u32> {
        self.objekt.get(&id).map(|p| p.0)
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Ladung {
    /// Wechselt die Arbeitsmenge. Entfernt nicht angeforderte Blöcke und lädt
    /// nur fehlende Nummern im Hintergrund. Eine ältere Ladung vor dem Wechsel
    /// verwerfen. Der Aufrufer wählt z. B. mit [`Kasten::schneidet`] aus seinem
    /// räumlichen Verzeichnis aus. Ein Fehler lässt bereits geladene Blöcke stehen.
    pub fn wechsel(
        m: &mut Bestand,
        nummern: impl IntoIterator<Item = u32>,
        mut quelle: impl FnMut(u32) -> Result<Block, String> + Send + 'static,
    ) -> Self {
        let ziel: std::collections::BTreeSet<_> = nummern.into_iter().collect();
        let weg: Vec<_> = m
            .bloecke
            .keys()
            .copied()
            .filter(|n| !ziel.contains(n))
            .collect();
        for n in weg {
            m.entfernen(n);
        }
        if m.objekt.capacity() > m.objekt.len().saturating_mul(4) {
            m.objekt.shrink_to_fit()
        }
        let neu: Vec<_> = ziel
            .into_iter()
            .filter(|n| !m.bloecke.contains_key(n))
            .collect();
        Self::gepuffert(
            neu.into_iter().map(move |n| {
                let b = quelle(n)?;
                if b.nummer != n {
                    return Err("Ladequelle lieferte einen falschen Block.".into());
                }
                Ok(b)
            }),
            32,
        )
    }
}
