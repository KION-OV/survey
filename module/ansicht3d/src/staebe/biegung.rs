//! Tangentiale Kreisbögen und durchgehende Querschnitte in Weltmetern.
//! SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use crate::{einheit, kreuz, mal, plus};

/// Ein einziger Stab mit tangential gerundeten Ecken. Die Punkte beschreiben
/// die Schnittpunkte der geraden Schenkel, nicht die Berührpunkte des Bogens.
/// Für einen geschlossenen ebenen Bügel den Startpunkt am Ende wiederholen.
/// Offene Formen dürfen den Biegeraum wechseln. Für eine 180°-Kehre zwei
/// Ecken mit passendem Abstand verwenden. Keine Prüfung der Bemessung.
#[derive(Clone, Debug)]
pub struct Biegestab {
    /// Gemeinsame, von null verschiedene Objektkennung aller Schenkel und Bögen.
    pub id: u32,
    /// 3 bis 257 Weltpunkte in Metern einschließlich der beiden Enden.
    pub punkte: Vec<Punkt>,
    /// Radius des Stahls in Metern.
    pub radius: f32,
    /// Radius der gebogenen Mittellinie in Metern, größer als der Stahlradius.
    pub biegeradius: f64,
    /// Grundfarbe in sRGB.
    pub farbe: Rgb,
}

#[derive(Clone, Copy, Debug)]
struct Ring {
    p: Punkt,
    u: [f32; 3],
    v: [f32; 3],
}

#[derive(Debug)]
pub(super) struct Kontur {
    pub stab: Biegestab,
    ringe: Vec<Ring>,
    pub fehler: f64,
}
#[derive(Clone, Copy)]
pub(super) struct Rahmen {
    pub basis: [[f32; 3]; 4],
    pub anfang: bool,
    pub ende: bool,
}
fn dot(a: Punkt, b: Punkt) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Kontur {
    pub fn neu(stab: Biegestab) -> Result<Self, String> {
        let p = &stab.punkte;
        let r = stab.biegeradius;
        if !(3..=257).contains(&p.len())
            || p.iter().flatten().any(|x| !x.is_finite() || x.abs() > 1e9)
            || !stab.radius.is_finite()
            || stab.radius <= 0.
            || !r.is_finite()
            || r <= f64::from(stab.radius)
        {
            return Err("Ungültige Biegepunkte oder Radien.".into());
        }
        let zu = p.first() == p.last();
        let n = p.len() - usize::from(zu);
        let mut rest: Vec<_> = p.windows(2).map(|w| norm(minus(w[1], w[0]))).collect();
        if n < 3 || rest.iter().any(|x| *x < 1e-6) {
            return Err("Zu kurzer Schenkel.".into());
        }
        let mut ringe = Vec::new();
        let mut fehler: f64 = 0.;
        let mut normal = None;
        // Paralleler Transport ohne Sprung an der Polrichtung. Ein Ring ist
        // Endring des vorherigen und Startring des nächsten Mantelstücks.
        let mut vorher: Option<(Punkt, Punkt)> = None;
        let mut ring = |ort: Punkt, t: Punkt| {
            let u = if let Some((alt, u)) = vorher {
                einheit(minus(u, mal(plus(alt, t), dot(u, t) / (1. + dot(alt, t)))))
            } else {
                einheit(kreuz(
                    if t[2].abs() > 0.99 {
                        [0., 1., 0.]
                    } else {
                        [0., 0., 1.]
                    },
                    t,
                ))
            };
            vorher = Some((t, u));
            ringe.push(Ring {
                p: ort,
                u: u.map(|x| x as f32),
                v: kreuz(t, u).map(|x| x as f32),
            });
        };
        if !zu {
            ring(p[0], einheit(minus(p[1], p[0])))
        }
        for i in usize::from(!zu)..n - usize::from(!zu) {
            let j = (i + n - 1) % n;
            let a = einheit(minus(p[i], p[j]));
            let b = einheit(minus(p[(i + 1) % n], p[i]));
            let ax = kreuz(a, b);
            if norm(ax) < 1e-8 {
                return Err("Kollineare Biegepunkte oder direkte Umkehr.".into());
            }
            let k = einheit(ax);
            if zu && dot(*normal.get_or_insert(k), k).abs() < 1. - 1e-10 {
                return Err("Geschlossene Bügel müssen eben sein.".into());
            }
            let winkel = norm(ax).atan2(dot(a, b));
            let rueck = r * (winkel * 0.5).tan();
            rest[j] -= rueck;
            rest[i] -= rueck;
            // Die Ecke der vereinfachten Fernansicht darf höchstens einen
            // halben Bildpunkt vom wirklichen Bogen entfernt liegen.
            fehler = fehler.max(r * ((winkel * 0.5).cos().recip() - 1.));
            let start = minus(p[i], mal(a, rueck));
            let quer = kreuz(k, a);
            let teile = (winkel / std::f64::consts::FRAC_PI_2 * 6.).ceil() as usize;
            for h in 0..=teile {
                let (s, c) = (winkel * h as f64 / teile as f64).sin_cos();
                let ort = plus(start, plus(mal(a, r * s), mal(quer, r * (1. - c))));
                ring(ort, plus(mal(a, c), mal(quer, s)));
            }
        }
        if rest.iter().any(|l| *l < -1e-8) {
            return Err("Biegeradien passen nicht auf die Schenkel.".into());
        }
        if zu {
            ringe.push(ringe[0])
        } else {
            ring(p[n - 1], einheit(minus(p[n - 1], p[n - 2])))
        }
        // Zwei Viertelkreise dürfen sich zu einem Halbkreis berühren.
        ringe.dedup_by(|a, b| norm(minus(a.p, b.p)) < 1e-8);
        Ok(Self {
            stab,
            ringe,
            fehler,
        })
    }
    pub fn anzahl(&self) -> usize {
        self.ringe.len() - 1
    }
    pub fn teile(&self, grob: bool, mut f: impl FnMut(Stab, Option<Rahmen>)) {
        let s = &self.stab;
        let segment = |a, b| Stab {
            id: s.id,
            farbe: s.farbe,
            radius: s.radius,
            achse: [a, b],
        };
        if grob {
            for w in s.punkte.windows(2) {
                f(segment(w[0], w[1]), None)
            }
        } else {
            let offen = s.punkte.first() != s.punkte.last();
            for (i, w) in self.ringe.windows(2).enumerate() {
                f(
                    segment(w[0].p, w[1].p),
                    Some(Rahmen {
                        basis: [w[0].u, w[0].v, w[1].u, w[1].v],
                        anfang: offen && i == 0,
                        ende: offen && i + 2 == self.ringe.len(),
                    }),
                )
            }
        }
    }
}
