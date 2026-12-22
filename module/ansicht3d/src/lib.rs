//! Interaktive 3D-Ansicht für KIONOV. Alle Weltpunkte in f64-Metern,
//! rechtshändig Z oben. Der Ursprung wird **vor** der Wandlung in f32 abgezogen.
//! Ein `Modell` ist eine Anzeigegeometrie mit Quellen, keine Projektdatei.
//!
//! Das Standardmerkmal ist reines egui. Für einen WGPU-Renderpass das Merkmal
//! `gpu` aktivieren und im Anwendungsstart `gpu::gpu_init` aufrufen.
//! SPDX-License-Identifier: AGPL-3.0-only
#![forbid(unsafe_code)]
mod ansicht;
mod ausrichtung;
pub mod bau;
mod bild;
#[cfg(feature = "gpu")]
pub mod gpu;
mod kamera;
mod modell;
#[cfg(all(feature = "nativ", not(target_arch = "wasm32")))]
pub mod nativ;
#[cfg(feature = "plan")]
pub mod plan;
pub mod treffer;
mod viewer;
pub use ansicht::Ansicht;
pub use bild::{abstand, Bild, Blick, Darstellung};
pub use kamera::{mix, spans, Camera, Canvas, Rgb, V};
pub use modell::*;
pub use viewer::*;

pub type Punkt = [f64; 3];
pub type Dreieck = ([Punkt; 3], Rgb, u32);
pub type Linie = ([Punkt; 2], Rgb, u32, f32);
pub type Schnitt = Option<(usize, f64, bool)>;

#[derive(Clone, Debug)]
pub struct Marke {
    pub p: Punkt,
    pub id: u32,
    pub v: Option<Punkt>,
    pub farbe: Rgb,
    /// „·“ ist ein geometrischer Punkt. Andere Zeichen werden durch die App überlagert.
    pub symbol: &'static str,
}

/// Die Position im Vektor ist ein kurzlebiger Bildschlüssel. Die Gruppe z. B.
/// eine Bauteilkennung ermöglicht die gemeinsame Hervorhebung vieler Elemente.
pub trait Gruppe {
    fn gruppe(&self) -> &str;
}
pub trait Zuordnung {
    fn anzahl(&self) -> usize;
    fn gruppe_fuer(&self, nummer: u32) -> Option<&str>;
}
impl<T: Gruppe> Zuordnung for Vec<T> {
    fn anzahl(&self) -> usize {
        self.len()
    }
    fn gruppe_fuer(&self, nummer: u32) -> Option<&str> {
        self.get(nummer.checked_sub(1)? as usize)
            .map(|t| t.gruppe())
    }
}

/// Ausgeliehene Daten für Hosts mit eigener Objektverwaltung. Eine gemeinsame
/// Szene für die GPU, das CPU-Bild und den räumlichen Trefferindex.
/// Die Bezüge und Objektindizes dürfen bis zum Szenenwechsel nicht wechseln.
#[derive(Clone, Copy)]
pub struct Szene<'a> {
    pub mitte: Punkt,
    pub herkunft: Herkunft,
    pub mass: f64,
    pub rahmen: &'a [V],
    pub flaechen: &'a [Dreieck],
    pub linien: &'a [Linie],
    pub marken: &'a [Marke],
    pub obj: &'a dyn Zuordnung,
    /// Wertefarben erhalten, auch wenn ein Objekt ausgewählt ist.
    pub fachfarben: bool,
    /// Wahr unterdrückt zusätzlich die Beleuchtung bei farbkodierten Messwerten.
    pub direktfarbe: bool,
}
impl Szene<'_> {
    pub fn punkte(&self) -> impl Iterator<Item = Punkt> + '_ {
        self.flaechen
            .iter()
            .flat_map(|x| x.0)
            .chain(self.linien.iter().flat_map(|x| x.0))
            .chain(self.marken.iter().map(|m| m.p))
    }
}
pub fn welt(q: Punkt, o: Punkt) -> V {
    let [x, y, z] = minus(q, o);
    V(x as f32, y as f32, z as f32)
}
fn mal(a: Punkt, f: f64) -> Punkt {
    a.map(|x| x * f)
}
fn plus(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] + b[i])
}
fn minus(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mitte(a: Punkt, b: Punkt) -> Punkt {
    mal(plus(a, b), 0.5)
}
fn norm(a: Punkt) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
fn einheit(v: Punkt) -> Punkt {
    mal(v, 1. / norm(v))
}
fn kreuz([a, b, c]: Punkt, [x, y, z]: Punkt) -> Punkt {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}
pub fn kamerarahmen(z: &Szene) -> Vec<V> {
    let p = z
        .flaechen
        .iter()
        .flat_map(|x| x.0)
        .chain(z.linien.iter().flat_map(|x| x.0))
        .chain(z.marken.iter().map(|m| m.p))
        .map(|q| welt(q, z.mitte));
    let mut rahmen = if z.flaechen.len() + z.linien.len() + z.marken.len() < 12000 {
        p.collect::<Vec<_>>()
    } else {
        let mut boxen = vec![None; 16 * 16 * 16];
        for V(x, y, h) in p {
            let bin = |v: f32| ((v / (z.mass as f32) * 16. + 8.).clamp(0., 15.)) as usize;
            let (lo, hi) =
                boxen[bin(x) + 16 * bin(y) + 256 * bin(h)].get_or_insert(([x, y, h], [x, y, h]));
            for (i, q) in [x, y, h].into_iter().enumerate() {
                lo[i] = lo[i].min(q);
                hi[i] = hi[i].max(q)
            }
        }
        boxen
            .into_iter()
            .flatten()
            .flat_map(|(lo, hi)| {
                (0..8).map(move |k| {
                    let f = |j: usize| if k & (1 << j) == 0 { lo[j] } else { hi[j] };
                    V(f(0), f(1), f(2))
                })
            })
            .collect()
    };
    if rahmen.len() < 2 || z.mass <= 0.501 {
        let q = z.mass as f32 * 0.5;
        rahmen.extend([V(-q, -q, -q), V(q, q, q)]);
    }
    rahmen
}
pub fn grenzen(p: impl Iterator<Item = Punkt>) -> (Punkt, f64) {
    let mut a = [f64::INFINITY; 3];
    let mut b = [f64::NEG_INFINITY; 3];
    for q in p {
        for i in 0..3 {
            a[i] = a[i].min(q[i]);
            b[i] = b[i].max(q[i]);
        }
    }
    if !a[0].is_finite() {
        return ([0.; 3], 10.);
    }
    (mitte(a, b), norm(minus(b, a)).max(0.5))
}
