//! Orthografischer CPU-Kern aus KIONOV.plan (e37726a, Plan-Rust/src/raum.rs).
//! SPDX-License-Identifier: AGPL-3.0-only
//! Anpassung für STRUCT: freie FEM-Dreiecke, Kennungspuffer, Tiefenlinien,
//! beliebige Neigung, Arbeitsflächen und Ursprung in doppelter Genauigkeit.
use crate::Punkt;
use egui::{pos2, ColorImage, Pos2};
use std::ops::{Add, Mul, Sub};
/// Rot, Grün und Blau als sRGB-Bytes ohne Alpha.
pub type Rgb = [u8; 3];
const DARK: Rgb = [46, 67, 82];
#[derive(Default, Clone, Copy)]
/// Lokaler Vektor in Metern oder projiziertes Tripel aus Raster-X, Raster-Y und Tiefe in Metern.
pub struct V(pub f32, pub f32, pub f32);
impl V {
    /// Euklidische Länge.
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    /// Dreht den XY-Anteil um +90° und setzt Z auf null.
    pub fn side(self) -> Self {
        Self(-self.1, self.0, 0.)
    }
    /// Ersetzt die dritte Komponente.
    pub fn z(self, h: f32) -> Self {
        Self(self.0, self.1, h)
    }

    /// Skalarprodukt.
    pub fn dot(self, b: Self) -> f32 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }
}
impl Add for V {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1, self.2 + b.2)
    }
}
impl Sub for V {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1, self.2 - b.2)
    }
}
impl Mul<f32> for V {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        Self(self.0 * k, self.1 * k, self.2 * k)
    }
}
/// Mischt die Farbbytes linear. Der Anteil von b wird auf 0 bis 1 begrenzt.
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t + 0.5) as u8)
}
/// Orthografische Basis und Abbildung lokaler Meter in den Renderpuffer.
pub struct Camera {
    /// Einheitsvektor nach Bildschirmrechts.
    pub right: V,
    /// Einheitsvektor nach Bildschirmunten.
    pub down: V,
    /// Einheitsvektor zum Auge, entgegengesetzt zur Blickrichtung.
    pub eye: V,
    /// Raster-X des Szenenursprungs in Pixeln.
    pub ox: f32,
    /// Raster-Y des Szenenursprungs in Pixeln.
    pub oy: f32,
    /// Abtastpunkte je Meter.
    pub scale: f32,
}
impl Camera {
    /// Passt lokale Punkte mit Winkeln in Radiant in w × h Pixel ein. Z zeigt nach oben.
    pub fn new(sc: &[V], yaw: f32, pitch: f32, w: usize, h: usize) -> Self {
        Self::quelle(sc, yaw, pitch, w, h, crate::Herkunft::ZOben)
    }
    /// In einer ausgeliehenen Szene lassen sich CAD-Koordinaten ohne
    /// Geometriekopie anzeigen. Die Reflexion liegt genau einmal in der
    /// Projektionsbasis, sodass auch Sehstrahl und Pick in die Quelle zeigen.
    pub fn quelle(
        sc: &[V],
        yaw: f32,
        pitch: f32,
        w: usize,
        h: usize,
        quelle: crate::Herkunft,
    ) -> Self {
        Self::aus_punkten(sc.iter().copied(), yaw, pitch, w, h, quelle)
    }
    /// Passt eine beliebige, bereits relativ zum lokalen Ursprung gerechnete
    /// Geometrie ein. Auch CAD-Modelle werden ohne zweiten Punktpuffer abgetastet.
    pub fn aus_punkten(
        punkte: impl IntoIterator<Item = V>,
        yaw: f32,
        pitch: f32,
        w: usize,
        h: usize,
        quelle: crate::Herkunft,
    ) -> Self {
        let (s, c) = yaw.sin_cos();
        let (up, flat) = pitch
            .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2)
            .sin_cos();
        let mut cam = Self {
            right: V(c, -s, 0.),
            // Die Ansicht nutzt ein rechtshändiges Z-oben-System. In XY zeigt +Y
            // nach oben, in XZ blickt man aus -Y auf den Träger.
            down: V(-s * up, -c * up, -flat),
            eye: V(-s * flat, -c * flat, up),
            ox: 0.,
            oy: 0.,
            scale: 1.,
        };
        if quelle == crate::Herkunft::PlanYAbwaerts {
            cam.right.1 = -cam.right.1;
            cam.down.1 = -cam.down.1;
            cam.eye.1 = -cam.eye.1;
        }
        let (mut l, mut r, mut t, mut b) = (
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
        );
        let mut include = |p: V| {
            let p = cam.project(p);
            l = l.min(p.0);
            r = r.max(p.0);
            t = t.min(p.1);
            b = b.max(p.1);
        };
        for p in punkte {
            include(p);
        }
        if !l.is_finite() {
            l = -5.;
            r = 5.;
            t = -3.;
            b = 3.;
        }
        cam.scale = (w as f32 / (r - l).max(0.001)).min(h as f32 / (b - t).max(0.001)) * 0.85;
        cam.ox = (w as f32 - cam.scale * (l + r)) * 0.5;
        cam.oy = (h as f32 - cam.scale * (t + b)) * 0.5;
        cam
    }
    /// Zoomt um die Bildmitte und addiert eine Verschiebung in Anteilen der Bildgröße.
    pub fn adjust(&mut self, w: usize, h: usize, zoom: f32, pan: [f32; 2]) {
        if zoom == 1. && pan == [0., 0.] {
            return;
        }
        let (w, h) = (w as f32, h as f32);
        self.ox = w * 0.5 + (self.ox - w * 0.5) * zoom + pan[0] * w;
        self.oy = h * 0.5 + (self.oy - h * 0.5) * zoom + pan[1] * h;
        self.scale *= zoom;
    }
    /// Projiziert lokale Meter auf X und Y in Rasterpixeln und vorzeichenbehaftete Tiefe in Metern.
    pub fn project(&self, p: V) -> V {
        V(
            self.ox + p.dot(self.right) * self.scale,
            self.oy + p.dot(self.down) * self.scale,
            p.dot(self.eye),
        )
    }
}
/// Halboffene Pixelintervalle. Auch die Schattenkarte verwendet diese
/// Abtastung, sodass aneinanderliegende Flächen keine Lücken haben.
pub fn spans(q: [V; 4], w: usize, h: usize, mut emit: impl FnMut(usize, usize, usize)) {
    let y0 = q.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
    let y1 = q.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
    for y in ((y0 - 0.5).ceil() as usize)..((y1 - 0.5).ceil() as usize).min(h) {
        let v = y as f32 + 0.5;
        let (mut l, mut r) = (f32::INFINITY, f32::NEG_INFINITY);
        for k in 0..4 {
            let a = q[k];
            let b = q[(k + 1) % 4];
            if (a.1 > v) != (b.1 > v) {
                let x = a.0 + (b.0 - a.0) * (v - a.1) / (b.1 - a.1);
                l = l.min(x);
                r = r.max(x);
            }
        }
        let a = (l - 0.5).ceil() as usize;
        let b = ((r - 0.5).ceil() as usize).min(w);
        if a < b {
            emit(y, a, b);
        }
    }
}
/// CPU-Raster mit einem Eintrag pro Abtastpunkt. Die Pufferlängen müssen beim manuellen Bearbeiten erhalten bleiben.
pub struct Canvas {
    /// Lokale Objektnummern oder leer, wenn der Host selbst auswählt.
    pub owner: Vec<u32>,
    /// Mischt Farbe ohne Änderung von Tiefe und Objektnummer.
    pub referenz: bool,
    /// Breite des Renderpuffers inklusive Supersampling.
    pub w: usize,
    /// Höhe des Renderpuffers inklusive Supersampling.
    pub h: usize,
    /// Proben pro Achse und Ausgabepixel, 1 oder 2.
    pub ss: usize,
    /// Abtastpunkte je Meter.
    pub scale: f32,
    /// RGB in Zeilenfolge ab links oben.
    pub color: Vec<Rgb>,
    /// Größere Tiefe liegt näher am Auge. Anfangswert −∞.
    pub depth: Vec<f32>,
    /// Quantisierte Normalen zur Kantenerkennung, 0 für Hintergrund.
    pub normal: Vec<u8>,
}

impl Canvas {
    /// Legt alle Puffer für w × h Abtastpunkte an. ss muss 1 oder 2 sein und beide Seiten teilen.
    pub fn new(w: usize, h: usize, ss: usize, cam: &Camera) -> Self {
        let mut raster = Self::mit_hintergrund(w, h, ss, cam, vec![[243, 247, 250]; w * h]);
        raster.owner = vec![0; w * h];
        raster
    }
    /// Für CAD mit eigenem räumlichen Trefferindex entfällt der zusätzliche
    /// Objektpuffer. Die Farben stammen etwa aus der Boden- und Schattenkarte.
    pub fn mit_hintergrund(w: usize, h: usize, ss: usize, cam: &Camera, color: Vec<Rgb>) -> Self {
        assert_eq!(color.len(), w * h);
        assert!(ss == 1 || ss == 2);
        Self {
            w,
            h,
            ss,
            scale: cam.scale,
            color,
            depth: vec![f32::NEG_INFINITY; w * h],
            normal: vec![0; w * h],
            owner: Vec::new(),
            referenz: false,
        }
    }
    /// Rastert ein konvexes planares Viereck. Bei Dreiecken die letzte Ecke wiederholen.
    pub fn face(&mut self, q: [V; 4], color: Rgb, normal: u8, owner: u32) {
        self.flaeche::<false>(q, color, normal, owner)
    }
    /// Transparente Scheiben werden am vorhandenen Tiefenpuffer geprüft. Sie
    /// übermalen weder die Tiefe noch die dahinter liegende Objektkennung.
    pub fn glas(&mut self, q: [V; 4], color: Rgb) {
        self.flaeche::<true>(q, color, 0, 0)
    }
    fn flaeche<const GLAS: bool>(&mut self, q: [V; 4], color: Rgb, normal: u8, owner: u32) {
        // Nach der Orthoprojektion ist die Tiefe einer Ebene affin in x und y.
        // Aus zwei projizierten Kanten ergeben sich die Tiefenschritte dx und dy.
        // Ist die Fläche fast nur als Kante sichtbar, wird die Determinante
        // sehr klein und die Division numerisch instabil.
        let a = q[0];
        let b = q[1] - a;
        let c = q[3] - a;
        let det = b.0 * c.1 - c.0 * b.1;
        if det.abs() < 0.00001 {
            return;
        }
        // Orthografische Projektion macht die Tiefe auf der Fläche affin.
        // Einmal die beiden Gradienten lösen, dann pro Pixel nur dx addieren.
        let dx = (b.2 * c.1 - c.2 * b.1) / det;
        let dy = (b.0 * c.2 - c.0 * b.2) / det;
        let w = self.w;
        spans(q, w, self.h, |y, x0, x1| {
            let sy = y as f32 + 0.5 - a.1;
            // Jede Zeile beginnt am Zentrum des ersten abgedeckten Pixels.
            // Die Tiefe wächst zur Kamera. Bei sichtbaren, deckenden Flächen
            // werden Tiefe, Farbe und Objektkennung für dieselbe Probe ersetzt.
            let mut z = a.2 + dy * sy + dx * (x0 as f32 + 0.5 - a.0);
            for x in x0..x1 {
                let i = y * w + x;
                if z >= self.depth[i] {
                    if GLAS {
                        let sx = x as f32 + 0.5 - a.0;
                        let u = (sx * c.1 - sy * c.0) / det;
                        let v = (b.0 * sy - b.1 * sx) / det;
                        let band = (u * 2.7 - v * 0.68).rem_euclid(1.);
                        let glint = if band < 0.145 || (0.18..0.205).contains(&band) {
                            0.36
                        } else {
                            0.
                        };
                        let c = mix(color, [232, 250, 255], v * 0.22 + glint);
                        self.color[i] = mix(self.color[i], c, 0.68);
                    } else if self.referenz {
                        self.color[i] = mix(self.color[i], mix(color, [10, 107, 138], 0.44), 0.29);
                    } else {
                        if !self.owner.is_empty() {
                            self.owner[i] = owner;
                        }
                        self.depth[i] = z;
                        self.color[i] = color;
                        self.normal[i] = normal;
                    }
                }
                z += dx;
            }
        })
    }
    /// Betont Tiefen- und Normalensprünge zwischen direkten Nachbarn.
    pub fn edges(&mut self) {
        if self.w < 3 || self.h < 3 {
            return;
        }
        let threshold = 3.7 / self.scale;
        for y in 1..self.h - 1 {
            for x in 1..self.w - 1 {
                let i = y * self.w + x;
                let n = self.normal[i];
                if n == 0 {
                    continue;
                }
                let mut ink = 0.0_f32;
                for j in [i - 1, i + 1, i - self.w, i + self.w] {
                    let step = self.depth[i] - self.depth[j];
                    if step > threshold {
                        // Eine durchgehende, fast parallel zum Blick laufende Fläche
                        // hat große Tiefenschritte ohne sichtbare Kante.
                        let gegen = i + i - j;
                        if n == self.normal[j]
                            && n == self.normal[gegen]
                            && (self.depth[gegen] - self.depth[i] - step).abs() < 0.05 * threshold
                            && (self.owner.is_empty()
                                || (self.owner[i] == self.owner[j]
                                    && self.owner[i] == self.owner[gegen]))
                        {
                            continue;
                        }
                        ink = ink.max(if self.normal[j] == 0 { 0.95 } else { 0.66 });
                    } else if n != self.normal[j] && step.abs() < threshold {
                        ink = ink.max(if n == 255 { 0.62 } else { 0.38 });
                    }
                }
                if ink > 0. {
                    self.color[i] = mix(self.color[i], DARK, ink * (self.ss as f32 * 0.48));
                }
            }
        }
    }
    /// Erzeugt das Ausgabebild und mittelt bei doppelter Abtastung vier RGB-Werte.
    pub fn image(&self) -> ColorImage {
        let w = self.w / self.ss;
        let h = self.h / self.ss;
        let mut rgb = Vec::with_capacity(w * h * 3);
        if self.ss == 2 {
            for y in 0..h {
                for x in 0..w {
                    let i = 2 * (y * self.w + x);
                    let a = self.color[i];
                    let b = self.color[i + 1];
                    let c = self.color[i + self.w];
                    let d = self.color[i + self.w + 1];
                    for j in 0..3 {
                        rgb.push(
                            ((a[j] as u16 + b[j] as u16 + c[j] as u16 + d[j] as u16 + 2) / 4) as u8,
                        );
                    }
                }
            }
        } else {
            for c in &self.color {
                rgb.extend(c);
            }
        }
        ColorImage::from_rgb([w, h], &rgb)
    }
}
impl Camera {
    /// Projiziert lokale Meter in Rasterpixel ohne Tiefenwert.
    pub fn screen(&self, p: V) -> Pos2 {
        let q = self.project(p);
        pos2(q.0, q.1)
    }
    /// Schneidet die Sehgerade mit einer Weltachsenebene in Metern. Fast parallele Geraden oder ungültige Ebenen ergeben None.
    pub fn schnitt(&self, p: Pos2, axis: usize, h: f64, origin: Punkt) -> Option<Punkt> {
        let d = self.right * ((p.x - self.ox) / self.scale)
            + self.down * ((p.y - self.oy) / self.scale);
        let eye = [self.eye.0, self.eye.1, self.eye.2];
        if axis >= 3 || !h.is_finite() || eye[axis].abs() < 0.015 {
            return None;
        }
        let t = ((h - origin[axis]) as f32 - [d.0, d.1, d.2][axis]) / eye[axis];
        let q = d + self.eye * t;
        Some(std::array::from_fn(|i| {
            origin[i] + [q.0, q.1, q.2][i] as f64
        }))
    }
}
impl Canvas {
    /// Zeichnet eine projizierte Strecke mit Breite in Ausgabepixeln und Tiefentoleranz von 1,6 Abtastschritten.
    pub fn linie(&mut self, a: V, b: V, c: Rgb, id: u32, width: f32) {
        let d = b - a;
        let n = d.0.abs().max(d.1.abs()).ceil().max(1.);
        let mut lo = 0.0_f32;
        let mut hi = 1.0_f32;
        for (p, u, max) in [(a.0, d.0, self.w as f32), (a.1, d.1, self.h as f32)] {
            if u.abs() < 1e-6 {
                if p < -4. || p > max + 4. {
                    return;
                }
            } else {
                let (x, y) = ((-4. - p) / u, (max + 4. - p) / u);
                lo = lo.max(x.min(y));
                hi = hi.min(x.max(y));
            }
        }
        if hi < lo {
            return;
        }
        let r = ((width * self.ss as f32 * 0.5).floor() as i32).min(5);
        for k in (lo * n) as usize..=(hi * n).ceil() as usize {
            let p = a + d * (k as f32 / n);
            for j in -r..=r {
                for i in -r..=r {
                    let x = p.0.floor() as i32 + i;
                    let y = p.1.floor() as i32 + j;
                    if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
                        continue;
                    }
                    let k = y as usize * self.w + x as usize;
                    if p.2 + 1.6 / self.scale >= self.depth[k] {
                        if self.referenz {
                            self.color[k] = mix(self.color[k], mix(c, [10, 107, 138], 0.44), 0.47);
                            continue;
                        }
                        self.color[k] = c;
                        self.depth[k] = p.2.max(self.depth[k]);
                        if id != 0 && !self.owner.is_empty() {
                            self.owner[k] = id;
                        }
                    }
                }
            }
        }
    }
}
impl Canvas {
    /// Löscht ausschließlich die Tiefe, etwa nach Hintergrundlinien mit ID 0.
    pub fn depth_reset(&mut self) {
        self.depth.fill(f32::NEG_INFINITY);
    }
}

impl Camera {
    /// Weltpunkt auf der lokalen Nullebene und Richtung zum Auge für einen Rasterpunkt. Beide Vorzeichen des Geradenparameters sind zulässig.
    pub fn strahl(&self, p: Pos2, o: Punkt) -> (Punkt, Punkt) {
        let d = self.right * ((p.x - self.ox) / self.scale)
            + self.down * ((p.y - self.oy) / self.scale);
        let v = |p: V| [p.0 as f64, p.1 as f64, p.2 as f64];
        (super::plus(o, v(d)), v(self.eye))
    }
}
