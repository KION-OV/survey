//! Gebäudezuordnung bleibt ein eigener Vorschlag. Die Karte darf ein Aufmaß
//! weder skalieren noch Messpunkte erzeugen. X nach Osten, Y nach Süden.
use super::{dist, Modell, Punkt};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Zwei Koten desselben Punktes. Die Zuordnung wird nur von Hand erstellt.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Hoehenbezug {
    pub modell_z: f64,
    pub raster_z: f64,
    pub beleg: String,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Lage {
    pub id: String,
    pub ursprung: Punkt,
    pub winkel: f64,
    pub faktor: f64,
    pub grund: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hoehenbezug: Option<Hoehenbezug>,
}
impl Lage {
    pub fn lokal(&self, [x, y]: Punkt) -> Punkt {
        let (s, c) = self.winkel.to_radians().sin_cos();
        let (dx, dy) = (x - self.ursprung[0], y - self.ursprung[1]);
        [
            (dx * c + dy * s) / self.faktor,
            (dy * c - dx * s) / self.faktor,
        ]
    }
    pub fn pruefen(&self, m: &Modell) -> Result<(), String> {
        if let Some(h) = &self.hoehenbezug {
            if m.einheit != "m"
                || !h.modell_z.is_finite()
                || h.modell_z.abs() > 100_000.
                || !h.raster_z.is_finite()
                || h.raster_z.abs() > 10_000.
                || h.beleg.trim().is_empty()
                || h.beleg.len() > 4000
            {
                return Err("Für den Höhenvergleich beide Koten desselben Bezugspunkts und den Beleg angeben.".into());
            }
        }
        if self.id.is_empty()
            || self.grund.trim().is_empty()
            || self.grund.len() > 4000
            || self.winkel.abs() > 360.
            || self.ursprung.iter().any(|v| v.abs() > 100000.)
            || !(0.00001..=10000.).contains(&self.faktor)
            || m.einheit == "m" && (self.faktor - 1.).abs() > 1e-8
            || !m
                .gebaeude()
                .iter()
                .any(|g| g["id"].as_str() == Some(&self.id))
        {
            return Err("Kartenzuordnung, Begründung, Winkel und Darstellungsmaßstab prüfen. Bei Metern ist der Faktor 1.".into());
        }
        Ok(())
    }
    pub fn punkt(&self, [x, y]: Punkt) -> Punkt {
        let (s, c) = self.winkel.to_radians().sin_cos();
        [
            self.ursprung[0] + (x * c - y * s) * self.faktor,
            self.ursprung[1] + (x * s + y * c) * self.faktor,
        ]
    }
    pub fn vergleich(&self, m: &Modell, k: usize) -> Option<(f64, f64, usize)> {
        // Ein zusammenhängender Grundriss kann mehrere Kartenumrisse
        // einschließen. Getrennte Platten haben einen eigenen Vergleich.
        let mut ids = vec![self.id.as_str()];
        ids.extend(
            m.staffeln
                .iter()
                .filter(|s| {
                    !s.gebaeude.is_empty()
                        && !s.eigenstaendig()
                        && s.platten
                            .iter()
                            .any(|t| t.ebene == k && t.teilgeschoss.is_none())
                })
                .map(|s| s.gebaeude.as_str()),
        );
        self.kantenvergleich(m, &ids, &m.ebenen.get(k)?.kontur)
    }
    pub fn ringvergleich(&self, m: &Modell, id: &str, ring: &[Punkt]) -> Option<(f64, f64, usize)> {
        self.kantenvergleich(m, &[id], ring)
    }
    fn kantenvergleich(
        &self,
        m: &Modell,
        ids: &[&str],
        ring: &[Punkt],
    ) -> Option<(f64, f64, usize)> {
        if ring.len() < 3 {
            return None;
        }
        let mut kanten = Vec::new();
        for &id in ids {
            if id.is_empty() {
                return None;
            }
            let ziel = umriss(m.gebaeude().iter().find(|g| g["id"].as_str() == Some(id))?);
            if ziel.len() < 3 {
                return None;
            }
            kanten.extend(
                ziel.iter()
                    .copied()
                    .zip(ziel.iter().copied().cycle().skip(1)),
            );
        }
        let mut sum = 0.;
        let mut max = 0f64;
        for &p in ring {
            let p = self.punkt(p);
            let d = kanten
                .iter()
                .map(|&(a, b)| {
                    let t = (((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1]))
                        / dist(a, b).powi(2).max(1e-12))
                    .clamp(0., 1.);
                    dist(p, super::mix(a, b, t))
                })
                .fold(f64::INFINITY, f64::min);
            sum += d * d;
            max = max.max(d);
        }
        Some(((sum / ring.len() as f64).sqrt(), max, ring.len()))
    }
}
pub fn umriss(g: &Value) -> Vec<Punkt> {
    g["kontur"]
        .as_array()
        .into_iter()
        .flatten()
        .take(2048)
        .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
        .filter(|p| p.iter().all(|v| v.abs() < 1e5))
        .collect()
}
impl Modell {
    pub fn gebaeude(&self) -> &[Value] {
        self.ort
            .as_ref()
            .and_then(|o| o["gebaeude"].as_array())
            .map_or(&[], Vec::as_slice)
    }
}
