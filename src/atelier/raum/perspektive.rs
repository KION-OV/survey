//! Zentrale Projektion des Zeichnungsmodells. Die Bildtiefe ist linear in
//! 1/Abstand. Dieselbe Rückprojektion beleuchtet das Bild und den Schattenwurf.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Perspektive {
    pub mitte: V,
    pub abstand: f32,
}
impl Perspektive {
    fn bild(&self, q: V) -> V {
        let d = minus(q, self.mitte);
        let f = self.abstand / (self.abstand - d[2]);
        d.map(|x| x * f)
    }
    pub(super) fn raum(&self, p: V) -> V {
        let f = self.abstand / (self.abstand + p[2]);
        std::array::from_fn(|i| self.mitte[i] + p[i] * f)
    }
    pub(super) fn boden(&self, y: f32, z: f32, e: f32, b: f32) -> Option<f32> {
        let h = z - (self.mitte[2] * e - self.mitte[1] * b);
        let nenner = e - h / self.abstand;
        if nenner <= 1e-8 {
            return None;
        }
        let d = (h + b * y) / nenner;
        (d > -self.abstand * 0.997).then_some(d)
    }
}

impl Szene {
    pub(super) fn perspektive(&mut self, winkel: f32) {
        if !(15.0..=72.0).contains(&winkel) || self.dreiecke.is_empty() {
            return;
        }
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for t in &self.dreiecke {
            for p in t.welt {
                for i in 0..3 {
                    min[i] = min[i].min(p[i]);
                    max[i] = max[i].max(p[i]);
                }
            }
        }
        let d = minus(max, min);
        // Die Kamera bleibt außerhalb der Hüllkugel, auch beim Drehen
        // und im Nahbereich. Zoomen ändert nur den Bildausschnitt.
        let kamera = Perspektive {
            mitte: self.proj(std::array::from_fn(|i| (min[i] + max[i]) * 0.5)),
            abstand: 0.5 * dot(d, d).sqrt().max(0.001) / (0.5 * winkel.to_radians()).tan(),
        };
        self.bounds = Rect::NOTHING;
        for t in &mut self.dreiecke {
            for p in &mut t.p {
                *p = kamera.bild(*p);
                self.bounds.extend_with(pos2(p[0], p[1]));
            }
        }
        self.linse = Some(kamera);
    }
}
#[test]
fn blickstrahl_und_boden_sind_deckungsgleich() {
    let linse = Perspektive {
        mitte: [3.5, -2., 7.],
        abstand: 18.,
    };
    let (e, b) = (0.6f32, 0.8f32);
    let z = -0.7;
    let q = [2., 4., (z + 4. * b) / e];
    let u = linse.bild(q);
    let t = linse.boden(u[1], z, e, b).unwrap();
    let v = linse.raum([u[0], u[1], t]);
    for i in 0..3 {
        assert!((v[i] - q[i]).abs() < 2e-5);
    }
    assert!(linse.boden(-20., z, e, b).is_none());
    assert!(linse.bild([4.5, -2., 9.])[0] > linse.bild([4.5, -2., 4.])[0]);
}
