//! Ein Sehstrahl statt eines Rücklesens des gesamten Tiefenbilds.
//! Der Baum enthält Indizes auf die unveränderten Dreiecke und Linien der Ansicht.
//! Treffer werden an derselben Schnittebene wie im Shader verworfen.
use super::{
    bild::{abstand, Bild},
    Szene, *,
};
use egui::{vec2, Vec2};
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Form {
    Dreieck(usize),
    Linie(usize),
    Knoten(usize),
}
impl Form {
    fn punkte<'a>(self, z: &'a Szene<'_>) -> &'a [Punkt] {
        match self {
            Self::Dreieck(i) => &z.flaechen[i].0,
            Self::Linie(i) => &z.linien[i].0,
            Self::Knoten(i) => std::slice::from_ref(&z.marken[i].p),
        }
    }
}
struct Block {
    mitte: V,
    halb: V,
    teile: std::ops::Range<usize>,
    kinder: Option<[usize; 2]>,
}
#[derive(Default)]
/// Räumliche Hierarchie über eine bestimmte Geometrie und deren Reihenfolge. Nach Modellwechsel neu aufbauen.
pub struct Index {
    formen: Vec<Form>,
    bloecke: Vec<Block>,
}
impl Index {
    /// Teilt entlang der längsten Achse am Median der Elementmittelpunkte bis höchstens 18 Formen je Blatt bleiben.
    pub fn neu(z: &Szene) -> Self {
        let formen = (0..z.flaechen.len())
            .map(Form::Dreieck)
            .chain((0..z.linien.len()).map(Form::Linie))
            .chain(
                z.marken
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| m.symbol == "·")
                    .map(|(i, _)| Form::Knoten(i)),
            )
            .collect::<Vec<_>>();
        let mut t = Self {
            formen,
            bloecke: Vec::new(),
        };
        if !t.formen.is_empty() {
            t.split(z, 0, t.formen.len());
        }
        t
    }
    fn split(&mut self, z: &Szene, l: usize, r: usize) -> usize {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for v in &self.formen[l..r] {
            for q in v.punkte(z) {
                for j in 0..3 {
                    min[j] = min[j].min(q[j]);
                    max[j] = max[j].max(q[j]);
                }
            }
        }
        let m = mitte(min, max);
        let i = self.bloecke.len();
        self.bloecke.push(Block {
            mitte: welt(m, z.mitte),
            halb: welt(max, m),
            teile: l..r,
            kinder: None,
        });
        // Auf der längsten Achse des umschließenden Quaders am Median der
        // Formmittelpunkte teilen. Auch bei vielen deckungsgleichen Teilen
        // schrumpfen so beide Bereiche. Im Blatt bleiben höchstens 18 Formen.
        if r - l > 18 {
            let j = (0..3)
                .max_by(|&a, &b| (max[a] - min[a]).total_cmp(&(max[b] - min[b])))
                .unwrap();
            let pos = (l + r) / 2;
            let mitte = |f: Form| {
                let v = f.punkte(z);
                v.iter().map(|p| p[j]).sum::<f64>() / v.len() as f64
            };
            self.formen[l..r]
                .select_nth_unstable_by(pos - l, |&a, &b| mitte(a).total_cmp(&mitte(b)));
            let a = self.split(z, l, pos);
            let b = self.split(z, pos, r);
            self.bloecke[i].kinder = Some([a, b]);
        }
        i
    }
    /// Wie [`Self::punkt`] mit Fangradius, nur die lokale Objektnummer. 0 bedeutet kein Treffer.
    pub fn hit(&self, z: &Szene, b: &Bild, p: Vec2, clip: Option<(usize, f64, bool)>) -> u32 {
        self.treffer(z, b, p, clip, true).0
    }
    /// Gibt Nummer und Vergleichstiefe zurück. Linien und Punkte erhalten einen kleinen Tiefenvorsprung. Bei false entfällt der breite Fangradius.
    pub fn treffer(
        &self,
        z: &Szene,
        b: &Bild,
        p: Vec2,
        clip: Schnitt,
        auswahl: bool,
    ) -> (u32, f32) {
        let t = self.punkt(z, b, p, clip, auswahl);
        (t.0, t.1)
    }
    /// Bildpunkt in Pixeln des tatsächlichen Renderpuffers. Am Treffer wird
    /// die Weltposition aus f32-Gewichten und f64-Weltpunkten interpoliert.
    /// Bei egui zuerst den Ursprung des Bildrechtecks abziehen und mit
    /// `b.ss` multiplizieren. Ohne Treffer ergibt sich (0, −∞, None).
    /// Dieselbe Szene wie beim Indexaufbau verwenden. Geänderte Feldlängen
    /// können beim Indizieren zum Abbruch führen.
    pub fn punkt(
        &self,
        z: &Szene,
        b: &Bild,
        p: Vec2,
        clip: Option<(usize, f64, bool)>,
        auswahl: bool,
    ) -> (u32, f32, Option<Punkt>) {
        if self.bloecke.is_empty() {
            return (0, f32::NEG_INFINITY, None);
        }
        let mut stack = vec![0];
        let mut best = f32::NEG_INFINITY;
        let mut tie = None;
        let mut id = 0;
        let mut ort = None;
        let c = &b.cam;
        let ss = b.ss as f32;
        let abs = |v: V| V(v.0.abs(), v.1.abs(), v.2.abs());
        let project = |q| {
            let v = c.project(welt(q, z.mitte));
            (vec2(v.0, v.1), v.2)
        };
        while let Some(i) = stack.pop() {
            let block = &self.bloecke[i];
            // Das Skalarprodukt aus Halbachsen und Beträgen der Basis
            // gibt die projizierte halbe Boxbreite ohne acht Eckprojektionen.
            // Der Rand deckt auch den Fangradius breiter Linien ab.
            let ctr = c.project(block.mitte);
            let h = block.halb;
            if (ctr.0 - p.x).abs() > h.dot(abs(c.right)) * c.scale + 16. * ss
                || (ctr.1 - p.y).abs() > h.dot(abs(c.down)) * c.scale + 16. * ss
                || ctr.2 + h.dot(abs(c.eye)) + (z.mass as f32 * 0.000025) < best
            {
                continue;
            }
            if let Some(children) = block.kinder {
                stack.extend(children);
                continue;
            }
            for &f in &self.formen[block.teile.clone()] {
                let (d, q, j) = match f {
                    Form::Dreieck(i) => {
                        let ([a, b, c], _, id) = z.flaechen[i];
                        let (x, dx) = project(a);
                        let (y, dy) = project(b);
                        let (v, dv) = project(c);
                        let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
                        let det = cross(y - x, v - x);
                        if det.abs() < 1e-8 {
                            continue;
                        }
                        let u = cross(p - x, v - x) / det;
                        let w = cross(y - x, p - x) / det;
                        if u < -1e-6 || w < -1e-6 || u + w > 1.000001 {
                            continue;
                        }
                        (
                            dx + (dy - dx) * u + (dv - dx) * w,
                            plus(
                                a,
                                plus(mal(minus(b, a), u as f64), mal(minus(c, a), w as f64)),
                            ),
                            id,
                        )
                    }
                    Form::Linie(_) | Form::Knoten(_) => {
                        let ([a, b], _, id, width) = match f {
                            Form::Linie(i) => z.linien[i],
                            Form::Knoten(i) => {
                                let m = &z.marken[i];
                                ([m.p, m.p], m.farbe, m.id, 3.3)
                            }
                            _ => unreachable!(),
                        };
                        let (x, dx) = project(a);
                        let (y, dy) = project(b);
                        let t = ((p - x).dot(y - x) / (y - x).length_sq().max(1e-10)).clamp(0., 1.);
                        // Fangradius nur für den Zeiger. Für ein Schild den Strahl
                        // durch die tatsächliche Station prüfen. Nahe Stützstellen
                        // derselben Biegelinie würden sich sonst verdecken.
                        let radius = if auswahl {
                            (width * 0.5 + 2.25) * ss
                        } else {
                            0.025
                        };
                        if (x + (y - x) * t - p).length() > radius {
                            continue;
                        }
                        (
                            dx + (dy - dx) * t + z.mass.max(1.) as f32 * 0.0000167,
                            plus(a, mal(minus(b, a), t as f64)),
                            id,
                        )
                    }
                };
                if b.glas
                    .as_ref()
                    .is_some_and(|id| z.obj.gruppe_fuer(j) == Some(id.as_str()))
                {
                    continue;
                }
                if (d > best || d == best && Some(f) > tie) && abstand(q, clip) >= 0. {
                    best = d;
                    tie = Some(f);
                    id = j;
                    ort = Some(q);
                }
            }
        }
        (id, best, ort)
    }
}
