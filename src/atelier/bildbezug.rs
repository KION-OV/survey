//! Bezug von fotografierten Blättern zur Zeichenebene. Bildkoordinaten
//! stehen im Intervall 0..1, links oben liegt der Ursprung. Unabhängige
//! Kontrollpunkte kommen erst nach der Ausgleichung in die Rechnung.
use super::{dist, Punkt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bildbezug {
    /// Position in der nummerierten Bildfolge, beginnend mit eins.
    pub bild: usize,
    pub ebene: usize,
    /// Für eine Fassadenaufnahme geben xy die horizontale Station und
    /// die negative absolute Höhe an. Der Bezug bleibt beim Editieren fest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fassade: Option<Fassade>,
    pub punkte: Vec<Passpunkt>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fassade {
    /// Bei einer im Teilmodell registrierten Fassade bleibt das lokale
    /// Koordinatensystem der Pass- und Kontrollpunkte unverändert.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub staffel: String,
    pub a: Punkt,
    pub b: Punkt,
    pub bezug: String,
}
impl Fassade {
    pub fn station(&self, p: Punkt) -> Option<f64> {
        let l = dist(self.a, self.b);
        if l < 1e-5 {
            return None;
        }
        let d = [(self.b[0] - self.a[0]) / l, (self.b[1] - self.a[1]) / l];
        let r = [p[0] - self.a[0], p[1] - self.a[1]];
        if (d[0] * r[1] - d[1] * r[0]).abs() > l * 1e-5 {
            return None;
        }
        Some(r[0] * d[0] + r[1] * d[1])
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Passpunkt {
    pub uv: Punkt,
    pub xy: Punkt,
    pub kontrolle: bool,
}
#[derive(Debug, Clone)]
pub struct Entzerrung {
    koeff: [f64; 8],
    mitte: Punkt,
    skala: f64,
    pub rest: Vec<f64>,
    pub rms: f64,
    pub max_kontrolle: Option<f64>,
}
impl Entzerrung {
    pub fn bild(&self, [x, y]: Punkt) -> Option<Punkt> {
        let [a, b, c, d, e, f, g, h] = self.koeff;
        let u = (x - self.mitte[0]) / self.skala;
        let v = (y - self.mitte[1]) / self.skala;
        let (aa, bb, cc, dd, ee, ff) = (a - u * g, b - u * h, u - c, d - v * g, e - v * h, v - f);
        let det = aa * ee - bb * dd;
        if !det.is_finite() || det.abs() < 1e-10 {
            return None;
        }
        let q = [(cc * ee - bb * ff) / det, (aa * ff - dd * cc) / det];
        if 1. + q[0] * g + q[1] * h <= 1e-5 || q.iter().any(|a| a.abs() > 16.) {
            return None;
        }
        Some([q[0] + 0.5, q[1] + 0.5])
    }
    pub fn ort(&self, [u, v]: Punkt) -> Punkt {
        let [a, b, c, d, e, f, g, h] = self.koeff;
        let (x, y) = (u - 0.5, v - 0.5);
        let faktor = self.skala / (1. + g * x + h * y);
        [
            self.mitte[0] + (a * x + b * y + c) * faktor,
            self.mitte[1] + (d * x + e * y + f) * faktor,
        ]
    }
}
impl Bildbezug {
    pub fn pruefen(&self, geschosse: usize, bilder: usize) -> Result<(), String> {
        if self.fassade.as_ref().is_some_and(|f| {
            f.bezug.trim().is_empty()
                || dist(f.a, f.b) < 1e-5
                || f.a
                    .iter()
                    .chain(&f.b)
                    .any(|x| !x.is_finite() || x.abs() > 1e5)
        }) {
            return Err("Fassadenachse prüfen.".into());
        }
        if self.ebene >= geschosse || !(1..=bilder).contains(&self.bild) || self.punkte.len() > 128
        {
            return Err("Bildbezug, Geschoss oder Anzahl der Passpunkte prüfen.".into());
        }
        for (i, p) in self.punkte.iter().enumerate() {
            if !p.uv.iter().all(|x| (0.0..=1.0).contains(x))
                || !p.xy.iter().all(|x| x.abs() <= 100000.)
            {
                return Err("Bildpunkt oder Modellkoordinate ungültig.".into());
            }
            if self.punkte[..i]
                .iter()
                .any(|q| dist(p.uv, q.uv) < 1e-6 || dist(p.xy, q.xy) < 1e-6)
            {
                return Err("Bild- und Modellpunkte müssen voneinander unabhängig sein.".into());
            }
        }
        Ok(())
    }
    pub fn berechnen(&self) -> Result<Entzerrung, String> {
        let daten: Vec<_> = self.punkte.iter().filter(|p| !p.kontrolle).collect();
        if daten.len() < 4 {
            return Err(format!(
                "{} von 4 Passpunkten. Mindestens vier über das Blatt verteilte Punkte angeben.",
                daten.len()
            ));
        }
        let n = daten.len() as f64;
        let mitte = [0, 1].map(|i| daten.iter().map(|p| p.xy[i]).sum::<f64>() / n);
        let skala = (daten.iter().map(|p| dist(p.xy, mitte).powi(2)).sum::<f64>() / n).sqrt();
        if !skala.is_finite() || skala < 1e-8 {
            return Err("Modellpunkte weiter auseinander wählen.".into());
        }
        // Die zwei Projektionsgleichungen pro Punkt mit Givens-Rotationen
        // in die obere Dreiecksmatrix einfügen. Kein Quadrieren der Kondition.
        let mut r = [[0f64; 9]; 8];
        for p in &daten {
            let (x, y) = (p.uv[0] - 0.5, p.uv[1] - 0.5);
            let (u, v) = ((p.xy[0] - mitte[0]) / skala, (p.xy[1] - mitte[1]) / skala);
            for mut z in [
                [x, y, 1., 0., 0., 0., -x * u, -y * u, u],
                [0., 0., 0., x, y, 1., -x * v, -y * v, v],
            ] {
                for (i, row) in r.iter_mut().enumerate() {
                    let norm = row[i].hypot(z[i]);
                    if norm < 1e-15 {
                        continue;
                    }
                    let (c, s) = (row[i] / norm, z[i] / norm);
                    for k in i..=8 {
                        let old = row[k];
                        row[k] = c * old + s * z[k];
                        z[k] = c * z[k] - s * old;
                    }
                }
            }
        }
        let mut a = [0.; 8];
        for i in (0..8).rev() {
            if r[i][i].abs() < 1e-8 {
                return Err("Die Passpunkte lassen keine eindeutige Entzerrung zu. Vier verschiedene Ecken wählen.".into());
            }
            a[i] = (r[i][8] - (i + 1..8).map(|j| r[i][j] * a[j]).sum::<f64>()) / r[i][i];
        }
        let mut result = Entzerrung {
            koeff: a,
            mitte,
            skala,
            rest: vec![],
            rms: 0.,
            max_kontrolle: None,
        };
        let [ax, b, c, d, e, f, g, h] = a;
        let det = ax * (e - f * h) - b * (d - f * g) + c * (d * h - e * g);
        let kippt = if self.fassade.is_some() {
            self.punkte
                .iter()
                .any(|p| 1. + g * (p.uv[0] - 0.5) + h * (p.uv[1] - 0.5) < 1e-3)
        } else {
            (g.abs() + h.abs()) * 0.5 >= 0.999
        };
        if a.iter().any(|z| !z.is_finite()) || kippt || det < 1e-8 {
            return Err("Die Projektion kippt oder ist gespiegelt. Punktpaare prüfen. Y wächst im Plan nach unten.".into());
        }
        for p in &self.punkte {
            let delta = dist(result.ort(p.uv), p.xy);
            result.rest.push(delta);
            if p.kontrolle {
                result.max_kontrolle = Some(result.max_kontrolle.unwrap_or(0.).max(delta));
            } else {
                result.rms += delta * delta;
            }
        }
        result.rms = (result.rms / n).sqrt();
        Ok(result)
    }
}
#[derive(PartialEq, Eq, Clone, Debug)]
pub struct Aufnahme {
    pub name: String,
    pub sha: String,
    pub zeit: Option<String>,
}
/// Aufgelöste Bildfolge inklusive Einzelbildern eines Films. Die laufende
/// Nummer ist dieselbe, die der Agent im Auftrag gesehen hat.
pub fn bildfolge(quellen: &[String]) -> Vec<Aufnahme> {
    let mut liste = Vec::new();
    for q in quellen {
        let Some((datei, daten)) = q.rsplit_once(" · SHA256 ") else {
            continue;
        };
        if datei.is_empty() || datei.contains(['/', '\\', ':', '\0']) || matches!(datei, "." | "..")
        {
            continue;
        }
        let (sum, zeiten) = daten.split_once(" · ").unwrap_or((daten, ""));
        if sum.len() != 64 || !sum.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let mut aufnahme = |zeit: Option<String>| {
            liste.push(Aufnahme {
                name: datei.into(),
                sha: sum.into(),
                zeit,
            })
        };
        if zeiten.is_empty() {
            aufnahme(None);
        } else {
            for s in zeiten.split(", ").take(48) {
                if s.strip_suffix(" s")
                    .and_then(|v| v.parse::<f64>().ok())
                    .is_some_and(|v| v.is_finite() && v >= 0.)
                {
                    aufnahme(Some(s.into()));
                }
            }
        }
    }
    liste
}
pub fn pruefe_bezuege(
    belege: &[Bildbezug],
    quellen: &[String],
    geschosse: usize,
) -> Result<(), String> {
    if belege.is_empty() {
        return Ok(());
    }
    let bilder = bildfolge(quellen);
    let mut seen = BTreeSet::new();
    for b in belege {
        b.pruefen(geschosse, bilder.len())?;
        if bilder[b.bild - 1].zeit.is_some() && b.fassade.is_none()
            || !seen.insert((b.bild, b.ebene))
        {
            return Err("Je Grundriss und Ebene einen eigenen Bildbezug wählen.".into());
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn perspektive_und_unabhaengige_kontrolle() {
        let mut b = Bildbezug {
            bild: 1,
            ebene: 0,
            punkte: Vec::new(),
            fassade: None,
        };
        for [u, v] in [[0., 0.], [1., 0.], [1., 1.], [0., 1.], [0.2, 0.3]] {
            b.punkte.push(Passpunkt {
                uv: [u, v],
                xy: [
                    2. + 10. * u / (1. + 0.25 * v),
                    4. + 8. * v / (1. + 0.25 * v),
                ],
                kontrolle: false,
            });
        }
        let fit = b.berechnen().unwrap();
        assert!(fit.rms < 1e-10);
        let p = fit.ort([0.6, 0.8]);
        assert!(dist(fit.bild(p).unwrap(), [0.6, 0.8]) < 1e-10);
        b.punkte.push(Passpunkt {
            uv: [0.6, 0.8],
            xy: [p[0] + 0.03, p[1] - 0.04],
            kontrolle: true,
        });
        let k = b.berechnen().unwrap();
        assert!(dist(p, k.ort([0.6, 0.8])) < 1e-12);
        assert!((k.max_kontrolle.unwrap() - 0.05).abs() < 1e-10);
        b.punkte[3].uv = b.punkte[1].uv;
        assert!(b.pruefen(1, 1).is_err());
    }
}
