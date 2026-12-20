//! In der Ansicht darf der automatisch gezeichnete Plattenrand nicht
//! mitten durch eine Tür im Zwischenpodest laufen. Ausgeblendet wird nur
//! das Volumen in der Laibung. Der tatsächliche Deckenausschnitt bleibt
//! fachlich offen und wird nicht in eine PLAN-Platte eingetragen.
use super::{Szene, V};
use crate::atelier::Wand;

fn halbieren(p: &[V], f: &impl Fn(V) -> f64) -> (Vec<V>, Vec<V>) {
    let mut innen = vec![];
    let mut aussen = vec![];
    for (&a, &b) in p.iter().zip(p.iter().cycle().skip(1)) {
        let (x, y) = (f(a), f(b));
        if x >= 0. {
            innen.push(a);
        }
        if x <= 0. {
            aussen.push(a);
        }
        if x * y < 0. {
            let u = x / (x - y);
            let q: V =
                std::array::from_fn(|k| (a[k] as f64 + (b[k] as f64 - a[k] as f64) * u) as f32);
            innen.push(q);
            aussen.push(q);
        }
    }
    (innen, aussen)
}

impl Szene {
    pub(super) fn laibung_freistellen(
        &mut self,
        ab: usize,
        w: &Wand,
        von: f64,
        bis: f64,
        tiefe: f64,
    ) {
        let l = w.laenge();
        let dx = (w.b[0] - w.a[0]) / l;
        let dy = (w.b[1] - w.a[1]) / l;
        let ort = |p: V| {
            let x = p[0] as f64 - w.a[0];
            let y = p[1] as f64 - w.a[1];
            [dx * x + dy * y, dx * y - dy * x]
        };
        let test = |i: usize, p: V| {
            let [x, y] = ort(p);
            [x - von, bis - x, y + tiefe, tiefe - y][i]
        };
        for t in self.dreiecke.split_off(ab) {
            if (0..4).any(|i| t.welt.iter().all(|&p| test(i, p) <= 0.)) {
                self.dreiecke.push(t);
                continue;
            }
            // Die Außenanteile jedes Halbraums sind disjunkt. Nur der
            // Rest im Inneren aller vier Halbräume wird verworfen.
            let mut rest = t.welt.to_vec();
            for i in 0..4 {
                let (innen, weg) = halbieren(&rest, &|p| test(i, p));
                for j in 2..weg.len() {
                    self.tri([weg[0], weg[j - 1], weg[j]], t.roh, t.id);
                }
                if innen.len() < 3 {
                    break;
                }
                rest = innen;
            }
        }
    }
}
