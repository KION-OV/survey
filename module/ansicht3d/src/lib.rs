//! Interaktive 3D-Ansicht für KIONOV. Alle Weltpunkte in f64-Metern,
//! rechtshändig Z oben. Der Ursprung wird **vor** der Wandlung in f32 abgezogen.
//! Ein `Modell` ist eine Anzeigegeometrie mit Quellen, keine Projektdatei.
//!
//! Das Standardmerkmal ist reines egui. Für einen WGPU-Renderpass das Merkmal
//! `gpu` aktivieren und im Anwendungsstart `gpu::gpu_init` aufrufen.
//!
//! # Einstieg
//!
//! [`Paket`] enthält die Geometrie, [`Modell`] die nach Ebenen gefilterte Darstellung.
//! Für eine interaktive Oberfläche [`Ansicht`] über alle Frames behalten.
//! Für Stapelverarbeitung liefert [`Modell::rendern`] RGB, Tiefe und Auswahl ohne Fenster.
//!
//! ```
//! use kionov_ansicht3d::{Blick, Modell};
//! let leer = Modell::default();
//! let bild = leer.rendern(Blick::default(), [64, 32], None)?;
//! assert_eq!(bild.farben().len(), 64 * 32);
//! assert!(bild.auswahl([32, 16]).is_none());
//! # Ok::<(), String>(())
//! ```
//!
//! # Von der Welt zum Bildschirm und zurück
//!
//! ```
//! use kionov_ansicht3d::{Camera, welt};
//! let ursprung = [100_000., 500_000., 0.];
//! let kamera = Camera::new(&[], 0., 0., 800, 600);
//! let pixel = kamera.screen(welt(ursprung, ursprung));
//! assert_eq!(kamera.schnitt(pixel, 1, ursprung[1], ursprung), Some(ursprung));
//! ```
//!
//! SPDX-License-Identifier: AGPL-3.0-only
#![forbid(unsafe_code)]
#![deny(missing_docs)]
mod cpu;
pub use cpu::CpuBild;
/// Dieselbe egui-Version wie im Viewer. Schriften liefert die Anwendung.
pub use egui;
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
pub mod staebe;
pub mod treffer;
mod viewer;
pub use ansicht::Ansicht;
pub use bild::{abstand, Bild, Blick, Darstellung};
pub use kamera::{mix, spans, Camera, Canvas, Rgb, V};
pub use modell::*;
pub use viewer::*;

/// Weltkoordinaten `[X, Y, Z]` in Metern, bei Paketen rechtshändig mit Z nach oben.
pub type Punkt = [f64; 3];
/// Drei Weltpunkte, RGB und lokale Objektnummer ab 1.
pub type Dreieck = ([Punkt; 3], Rgb, u32);
/// Endpunkte in Metern, RGB, Objektnummer und Breite in Bildpunkten vor Supersampling.
pub type Linie = ([Punkt; 2], Rgb, u32, f32);
/// Achse (X=0, Y=1, Z=2), Weltlage in Metern und Gegenseite. Bei false bleibt die kleinere, bei true die größere Seite einschließlich Ebene. None zeigt alles.
pub type Schnitt = Option<(usize, f64, bool)>;

#[derive(Clone, Debug)]
/// Punkt oder Anker für eine vom Host gezeichnete Beschriftung.
pub struct Marke {
    /// Anker in Weltkoordinaten.
    pub p: Punkt,
    /// Lokale Objektnummer ab 1.
    pub id: u32,
    /// Optionaler Zusatzvektor für den Host. Der Renderer verwendet nur den Anker.
    pub v: Option<Punkt>,
    /// RGB für einen geometrischen Punkt.
    pub farbe: Rgb,
    /// „·“ ist ein geometrischer Punkt. Andere Zeichen werden durch die App überlagert.
    pub symbol: &'static str,
}

/// Die Position im Vektor ist ein kurzlebiger Bildschlüssel. Die Gruppe z. B.
/// eine Bauteilkennung ermöglicht die gemeinsame Hervorhebung vieler Elemente.
pub trait Gruppe {
    /// Schlüssel für gemeinsame Hervorhebung und Transparenz.
    fn gruppe(&self) -> &str;
}
/// Zuordnung lokaler Objektnummern zu Gruppen im aktuellen Bildmodell.
pub trait Zuordnung {
    /// Zahl der Objekte. Nummer 0 bleibt frei für den Hintergrund.
    fn anzahl(&self) -> usize;
    /// Löst Nummern von 1 bis einschließlich Anzahl auf.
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
    /// Lokaler Ursprung in Weltmetern, üblicherweise die Mitte des Hüllquaders.
    pub mitte: Punkt,
    /// Achsenkonvention der ausgeliehenen Geometrie.
    pub herkunft: Herkunft,
    /// Positive Bezugsgröße in Metern, üblicherweise die Diagonale des Hüllquaders.
    pub mass: f64,
    /// Lokale Stützpunkte zum Einpassen, relativ zu `mitte`.
    pub rahmen: &'a [V],
    /// Dreiecke in Weltkoordinaten.
    pub flaechen: &'a [Dreieck],
    /// Strecken in Weltkoordinaten.
    pub linien: &'a [Linie],
    /// Punkte und Anker der Szene.
    pub marken: &'a [Marke],
    /// Für alle Geometriearten gemeinsame Objekttabelle.
    pub obj: &'a dyn Zuordnung,
    /// Wertefarben erhalten, auch wenn ein Objekt ausgewählt ist.
    pub fachfarben: bool,
    /// Wahr unterdrückt zusätzlich die Beleuchtung bei farbkodierten Messwerten.
    pub direktfarbe: bool,
}
impl Szene<'_> {
    /// Alle Eckpunkte, Linienenden und Anker mit Wiederholungen in Weltmetern.
    pub fn punkte(&self) -> impl Iterator<Item = Punkt> + '_ {
        self.flaechen
            .iter()
            .flat_map(|x| x.0)
            .chain(self.linien.iter().flat_map(|x| x.0))
            .chain(self.marken.iter().map(|m| m.p))
    }
}
/// Berechnet q − o in doppelter Genauigkeit und konvertiert erst die Differenz in lokale Meter.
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
/// Ab 12 000 Elementen ersetzen die Ecken belegter Hüllquader in einem 16³-Gitter die Einzelpunkte. Das Einpassen bleibt konservativ.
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
/// Mitte und Diagonale des achsenparallelen Hüllquaders in Metern, mindestens 0,5 m. Leer ergibt Ursprung und 10 m.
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
