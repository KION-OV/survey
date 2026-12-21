//! Zweite, vom Modellmittelpunkt unabhängige Winkelprüfung. Für jede
//! sichtbare Ecke zählen nur die zugehörigen Bildpunkte zweier Originale.
//! Die Strahlenprobe liefert weder ein Aufmaß noch eine neue Wandebene.
use super::{Bild, Korrektur, Marke, Projektion, Serie, Welt};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize)]
pub struct Zielblick {
    pub id: String,
    /// Nur bestätigte Raumkameras mit eigenen, nicht eingepassten Zielmarken.
    pub standorte: Vec<usize>,
    pub paar: Option<Blickpaar>,
}

#[derive(Debug, Serialize)]
pub struct Blickpaar {
    pub bilder: [usize; 2],
    /// In Modelleinheiten. Auch ein relatives Projekt kann geprüft werden.
    pub basis: f64,
    pub grenze_grad: f64,
    /// Oben A, oben B, unten B, unten A. None bedeutet keine gemeinsame Sicht.
    pub ecken: [Option<Probe>; 4],
}

#[derive(Debug, Serialize)]
pub struct Probe {
    pub winkel_grad: f64,
    /// Rest des nächstgelegenen gemeinsamen Punkts in beiden Originalen.
    pub rest_px: Option<[f64; 2]>,
    pub ausreichend: bool,
}

fn mal(a: Welt, b: Welt) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn ab(a: Welt, b: Welt) -> Welt {
    std::array::from_fn(|i| a[i] - b[i])
}
fn norm(a: Welt) -> f64 {
    mal(a, a).sqrt()
}

struct Kamera<'a> {
    bild: &'a Bild,
    p: &'a Projektion,
    ort: Welt,
    toleranz: f64,
    winkel: f64,
}

impl<'a> Kamera<'a> {
    fn neu(b: &'a Bild) -> Option<Self> {
        let p = b.projektion.as_ref()?;
        let f = p.brennweite_px?;
        let ort = p.standort?;
        if !p.belastbar || p.ebene.is_some() || p.kontrollen < 2 || f <= 0. {
            return None;
        }
        let toleranz = 2. * p.kontrolle_px?.max(p.rms_px).max(1.);
        let winkel = (toleranz / f).atan().to_degrees();
        Some(Self {
            bild: b,
            p,
            ort,
            toleranz,
            winkel,
        })
    }
    fn strahl(&self, m: &Marke) -> Option<Welt> {
        // Schnitt zweier rückprojizierter Ebenen, unabhängig von der
        // Händigkeit des Modellkoordinatensystems und von der Bildgröße.
        let z = self.p.matrix;
        let [a, b]: [Welt; 2] = [0, 1].map(|i| {
            let u = m.uv[i] * self.bild.pixel[i] as f64;
            std::array::from_fn(|j| z[i][j] - u * z[2][j])
        });
        let r = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let v = mal(r, [z[2][0], z[2][1], z[2][2]]);
        let d = norm(r);
        if d < 1.0e-12 || v.abs() < 1.0e-12 || !v.is_finite() {
            return None;
        }
        Some(r.map(|x| x * v.signum() / d))
    }
    fn rest(&self, p: Welt, m: &Marke) -> Option<f64> {
        let uv = self.p.bild(p, self.bild.pixel)?;
        let [x, y] = [0, 1].map(|i| (uv[i] - m.uv[i]) * self.bild.pixel[i] as f64);
        Some(x.hypot(y))
    }
}

fn probe(a: &Kamera<'_>, b: &Kamera<'_>, m: &Marke, n: &Marke, grenze: f64) -> Option<Probe> {
    let (u, v) = (a.strahl(m)?, b.strahl(n)?);
    let dot = mal(u, v).clamp(-1., 1.);
    // Auch fast antiparallele Strahlen sind ungeeignet.
    let winkel_grad = dot.abs().acos().to_degrees();
    let mut q = Probe {
        winkel_grad,
        rest_px: None,
        ausreichend: false,
    };
    if winkel_grad < grenze {
        return Some(q);
    }
    let basis = ab(b.ort, a.ort);
    let (d, e) = (mal(basis, u), mal(basis, v));
    let nenner = 1. - dot * dot;
    let (t, s) = ((d - dot * e) / nenner, (dot * d - e) / nenner);
    if t <= 0. || s <= 0. {
        return Some(q);
    }
    let mitte = std::array::from_fn(|i| 0.5 * (a.ort[i] + t * u[i] + b.ort[i] + s * v[i]));
    if let (Some(x), Some(y)) = (a.rest(mitte, m), b.rest(mitte, n)) {
        if x.is_finite() && y.is_finite() {
            q.rest_px = Some([x, y]);
            q.ausreichend = x <= a.toleranz && y <= b.toleranz;
        }
    }
    Some(q)
}

const KANTEN: [&str; 4] = ["Sturz", "Ende", "Brüstung", "Anfang"];
impl Blickpaar {
    fn kante(&self, i: usize) -> Option<f64> {
        let a = self.ecken[i].as_ref()?;
        let b = self.ecken[(i + 1) % 4].as_ref()?;
        (a.ausreichend && b.ausreichend).then(|| a.winkel_grad.min(b.winkel_grad))
    }
    pub fn kanten(&self) -> Vec<&'static str> {
        (0..4)
            .filter_map(|i| self.kante(i).map(|_| KANTEN[i]))
            .collect()
    }
    fn guete(&self) -> (usize, usize, u64) {
        let e = self.ecken.iter().flatten();
        let anzahl = (0..4).filter(|&i| self.kante(i).is_some()).count();
        let geeignet = e.clone().filter(|v| v.ausreichend).count();
        let winkel = e.map(|v| v.winkel_grad).fold(90_f64, f64::min);
        (anzahl, geeignet, winkel.to_bits())
    }
    pub fn winkel(&self) -> String {
        let min = self
            .ecken
            .iter()
            .flatten()
            .map(|q| q.winkel_grad)
            .fold(90., f64::min);
        let max = self
            .ecken
            .iter()
            .flatten()
            .map(|q| q.winkel_grad)
            .fold(0., f64::max);
        if max - min < 0.05 {
            format!("{min:.1}°")
        } else {
            format!("{min:.1}–{max:.1}°")
        }
    }
}
impl Zielblick {
    pub fn hinweis(&self) -> String {
        let Some(p) = &self.paar else {
            return if self.standorte.len() < 2 {
                format!("{} · Weniger als zwei geprüfte Standorte. Seitlich versetzt mit Gebäudeecke und beiden Laibungen aufnehmen.",self.id)
            } else {
                format!("{} · Keine gemeinsame Ecke aus einem widerspruchsfreien Bildpaar. Dieselbe Kante aus zwei Blickrichtungen aufnehmen.",self.id)
            };
        };
        let [a, b] = p.bilder;
        let prefix = format!("{} · #{a} / #{b} · {}", self.id, p.winkel());
        let kanten = p.kanten();
        if !kanten.is_empty() {
            format!("{prefix} · Strahlenprobe für {}", kanten.join(", "))
        } else if p
            .ecken
            .iter()
            .flatten()
            .any(|q| q.winkel_grad < p.grenze_grad)
        {
            format!("{prefix} · Seitlich weiter versetzt aufnehmen. Beide Ecken benötigen mindestens {:.1}°.",p.grenze_grad)
        } else {
            format!("{prefix} · Keine beidseitig bestätigte Kante. Gleiche Ecken und Kameralage prüfen.")
        }
    }
}

type Ecken<'a> = [Option<&'a Marke>; 4];
impl Serie {
    pub fn zielblicke(&self) -> Vec<Zielblick> {
        self.blicke(None)
    }
    pub fn strahlenprobe(&self, k: &Korrektur) -> Result<(), String> {
        if self.blicke(Some(k)).into_iter().any(|q| q.paar.is_some()) {
            return Ok(());
        }
        Err(format!("{} · {} bleibt unverändert. Kein geprüftes Bildpaar bestätigt beide Ecken aus hinreichend verschiedenen Blickrichtungen.",k.id,k.kante))
    }
    fn blicke(&self, pruefen: Option<&Korrektur>) -> Vec<Zielblick> {
        let mut gruppen = BTreeMap::<&str, BTreeMap<usize, Ecken<'_>>>::new();
        let mut kameras = BTreeMap::new();
        let sperre = self
            .verbindungen
            .iter()
            .filter(|v| !v.konsistent)
            .map(|v| v.bilder)
            .collect::<BTreeSet<_>>();
        for b in &self.bilder {
            if pruefen.is_some_and(|k| !k.bilder.contains(&b.bild)) {
                continue;
            }
            let kamera = Kamera::neu(b);
            let mut benutzt = b
                .marken
                .iter()
                .filter(|q| q.genutzt)
                .map(|m| m.id.as_str())
                .collect::<BTreeSet<_>>();
            let mut gesehen = BTreeSet::new();
            for m in b
                .marken
                .iter()
                .filter(|m| m.quelle == "Astra" && m.rolle == "Ziel")
            {
                if !gesehen.insert((&m.id, m.ecke)) {
                    benutzt.insert(&m.id);
                }
            }
            for m in &b.marken {
                if m.quelle != "Astra"
                    || m.rolle != "Ziel"
                    || m.ecke >= 4
                    || pruefen.is_some_and(|k| m.id != k.id)
                {
                    continue;
                }
                let gruppe = gruppen.entry(&m.id).or_default();
                if kamera.is_some() && !benutzt.contains(m.id.as_str()) {
                    gruppe.entry(b.bild).or_default()[m.ecke] = Some(m);
                }
            }
            if let Some(k) = kamera {
                kameras.insert(b.bild, k);
            }
        }
        gruppen
            .into_iter()
            .map(|(id, gruppe)| {
                let standorte = gruppe.keys().copied().collect::<Vec<_>>();
                let mut paar: Option<Blickpaar> = None;
                for (i, &na) in standorte.iter().enumerate() {
                    let a = &kameras[&na];
                    for &nb in &standorte[i + 1..] {
                        let b = &kameras[&nb];
                        let bilder = [na, nb];
                        let basis = norm(ab(a.ort, b.ort));
                        if sperre.contains(&bilder)
                            || (a.bild.sha == b.bild.sha && a.bild.zeit == b.bild.zeit)
                            || basis < 1.0e-7
                        {
                            continue;
                        }
                        let grenze_grad = (a.winkel + b.winkel).max(3.);
                        let ecken = std::array::from_fn(|j| {
                            probe(a, b, gruppe[&na][j]?, gruppe[&nb][j]?, grenze_grad)
                        });
                        if ecken.iter().all(Option::is_none) {
                            continue;
                        }
                        let wert = Blickpaar {
                            bilder,
                            basis,
                            grenze_grad,
                            ecken,
                        };
                        if let Some(k) = pruefen {
                            if KANTEN
                                .iter()
                                .position(|v| *v == k.kante)
                                .and_then(|j| wert.kante(j))
                                .is_none()
                            {
                                continue;
                            }
                        }
                        if paar.as_ref().is_none_or(|q| wert.guete() > q.guete()) {
                            paar = Some(wert);
                        }
                    }
                }
                Zielblick {
                    id: id.to_owned(),
                    standorte,
                    paar,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atelier::kamerabild::Verbindung;
    fn bild(n: usize, x: f64) -> Bild {
        let p = Projektion {
            matrix: [
                [1000., 0., 500., -1000. * x],
                [0., 1000., 350., 0.],
                [0., 0., 1., 0.],
            ],
            standort: Some([x, 0., 0.]),
            brennweite_px: Some(1000.),
            optik: String::new(),
            ebene: None,
            passpunkte: 8,
            rms_px: 0.6,
            kontrollen: 3,
            kontrolle_px: Some(0.7),
            belastbar: true,
            spannweite: 1.,
        };
        let marken = [-1., 1.]
            .into_iter()
            .enumerate()
            .map(|(i, x)| {
                let xyz = [x, 0., 10.];
                Marke {
                    id: "Fenster".to_owned(),
                    ecke: i,
                    xyz,
                    uv: p.bild(xyz, [1000, 700]).unwrap(),
                    rolle: "Ziel".to_owned(),
                    genutzt: false,
                    rest_px: Some(0.),
                    quelle: "Astra".to_owned(),
                }
            })
            .collect();
        Bild {
            bild: n,
            sha: format!("{n:064}"),
            zeit: None,
            pixel: [1000, 700],
            befund: String::new(),
            gelaende: None,
            marken,
            projektion: Some(p),
            linien: vec![],
            vorher: vec![],
        }
    }
    #[test]
    fn prueft_echte_strahlen_und_haelt_die_endpunkte_zusammen() {
        let mut s = Serie {
            basis: String::new(),
            stand: String::new(),
            lauf: String::new(),
            bilder: vec![bild(1, -2.), bild(2, -1.95), bild(3, 2.)],
            verbindungen: vec![],
            bildpunkte_von: None,
            kontrollgrund: None,
            korrekturen: vec![],
            offen: vec![],
        };
        let paar = |s: &Serie| s.zielblicke().remove(0).paar.unwrap();
        let p = paar(&s);
        assert_eq!(p.bilder, [1, 3]);
        assert_eq!(p.kanten(), ["Sturz"]);
        assert!((p.ecken[0].as_ref().unwrap().winkel_grad - 22.4098).abs() < 0.01);
        // Falsche Zuordnung an nur einer Ecke reicht zur Sperre.
        s.bilder[2].marken[1].uv[1] += 0.04;
        assert!(paar(&s).kanten().is_empty());
        s.bilder[2] = bild(3, 2.);
        for n in [1, 2] {
            s.verbindungen.push(Verbindung {
                bilder: [n, 3],
                passpaare: 24,
                kontrollpaare: 8,
                vorher_px: 30.,
                nachher_px: 30.,
                grenze_px: 2.,
                gemeinsam: false,
                konsistent: false,
            });
        }
        let p = paar(&s);
        assert_eq!(p.bilder, [1, 2]);
        assert!(p.kanten().is_empty());
        assert!(p.ecken[0].as_ref().unwrap().winkel_grad < 0.3);
        s.bilder[0].marken[0].genutzt = true;
        assert!(s.zielblicke()[0].paar.is_none());
    }
}
