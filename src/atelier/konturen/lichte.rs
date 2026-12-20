//! Zweiter, vom PLAN-Raumschlüssel getrennter Flächenwert für Achskonturen.
//! Die Wandstreifen bleiben auch im Türbereich durchgehend. Keine Normfläche.
//! Alle Schnittpunkte begrenzen Streifen mit linear veränderlicher freier Breite.
use super::{cross, dot, normal, pairs, unit, Item, Pt};
fn streifen(w: &Item, alle: &[Item]) -> Vec<Pt> {
    let d = unit(w.b - w.a);
    let n = normal(d);
    let t = w.thick * 0.5;
    let ecke = |p: Pt| {
        alle.iter()
            .filter(|v| v.id != w.id)
            .filter(|v| v.a.dist(p) < 1e-4 || v.b.dist(p) < 1e-4)
            .filter(|v| dot(v.b - v.a, n).abs() > v.b.dist(v.a) * 0.95)
            .map(|v| v.thick * 0.5)
            .fold(0., f64::max)
    };
    let (a, b) = (w.a - d * ecke(w.a), w.b + d * ecke(w.b));
    vec![a + n * t, b + n * t, b - n * t, a - n * t]
}
fn schnitt(a: Pt, b: Pt, c: Pt, d: Pt) -> Option<f64> {
    let (u, v) = (b - a, d - c);
    let det = cross(u, v);
    if det.abs() <= 1e-12 {
        return None;
    }
    let q = cross(c - a, v) / det;
    let r = cross(c - a, u) / det;
    (q > 0. && q < 1. && r > 0. && r < 1.).then_some(a.x + q * u.x)
}
fn innenlaenge(ringe: &[Vec<Pt>], x: f64) -> Option<f64> {
    let mut ereignisse = Vec::new();
    for (i, p) in ringe.iter().enumerate() {
        let mut y = pairs(p)
            .filter(|(a, b)| (a.x > x) != (b.x > x))
            .map(|(a, b)| a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x)))
            .collect::<Vec<_>>();
        if y.len() % 2 == 1 {
            return None;
        }
        y.sort_unstable_by(f64::total_cmp);
        for band in y.chunks_exact(2) {
            ereignisse.push((band[0], i == 0, 1i32));
            ereignisse.push((band[1], i == 0, -1i32));
        }
    }
    ereignisse.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let (mut h, mut unten, mut raum, mut wand) = (0., 0., 0, 0);
    for (y, r, d) in ereignisse {
        if raum > 0 && wand == 0 {
            h += y - unten;
        }
        if r {
            raum += d;
        } else {
            wand += d;
        }
        unten = y;
    }
    Some(h)
}
pub(super) fn frei(r: &[Pt], waende: &[Item]) -> Option<f64> {
    if r.len() < 3 || r.len() > 500 || waende.len() > 2000 {
        return None;
    }
    let mut x = r.iter().map(|p| p.x).collect::<Vec<_>>();
    let links = x.iter().copied().fold(f64::INFINITY, f64::min);
    let rechts = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let oben = r.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let unten = r.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    let mut ringe = vec![r.to_vec()];
    let max_t = waende.iter().map(|w| w.thick).fold(0., f64::max);
    for w in waende {
        if w.a.x.min(w.b.x) > rechts + max_t
            || w.a.x.max(w.b.x) < links - max_t
            || w.a.y.min(w.b.y) > unten + max_t
            || w.a.y.max(w.b.y) < oben - max_t
        {
            continue;
        }
        let p = streifen(w, waende);
        x.extend(p.iter().map(|q| q.x).filter(|v| *v > links && *v < rechts));
        ringe.push(p);
        if ringe.len() > 128 {
            return None;
        }
    }
    let kanten = ringe.iter().flat_map(|p| pairs(p)).collect::<Vec<_>>();
    for (j, &(a, b)) in kanten.iter().enumerate() {
        for &(c, d) in &kanten[j + 1..] {
            if let Some(q) = schnitt(a, b, c, d).filter(|v| *v > links && *v < rechts) {
                x.push(q);
            }
        }
        if x.len() > 4000 {
            return None;
        }
    }
    x.sort_unstable_by(f64::total_cmp);
    x.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
    let mut area = 0.;
    for g in x.windows(2) {
        area += (g[1] - g[0]) * innenlaenge(&ringe, (g[1] + g[0]) * 0.5)?;
    }
    (area.is_finite() && area > 1e-6 && area <= super::area(r).abs() + 1e-6).then_some(area)
}

#[test]
fn freie_flaeche_zieht_wandstummel_nur_einmal_ab() {
    let ring = [
        Pt::new(0., 0.),
        Pt::new(8., 0.),
        Pt::new(8., 5.),
        Pt::new(0., 5.),
    ];
    let mut w = pairs(&ring)
        .enumerate()
        .map(|(i, (a, b))| Item {
            id: i as u32,
            a,
            b,
            thick: 0.25,
        })
        .collect::<Vec<_>>();
    w.push(Item {
        id: 4,
        a: Pt::new(4., 0.),
        b: Pt::new(4., 2.),
        thick: 0.2,
    });
    let soll = (8. - 0.25) * (5. - 0.25) - 0.2 * (2. - 0.125);
    assert!((frei(&ring, &w).unwrap() - soll).abs() < 1e-8);
    let mut gedreht = ring;
    gedreht.reverse();
    assert!((frei(&gedreht, &w).unwrap() - soll).abs() < 1e-8);
}
