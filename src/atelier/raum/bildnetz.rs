//! Z-Puffer in der Originalperspektive. Ein Dreieck hinter der Kamera wird
//! an der Nahgrenze abgeschnitten, verdeckte Kanten erscheinen nicht im Beleg.
use super::*;
use crate::atelier::kamerabild::{self, Bild, Linie, Projektion, Rahmen, Welt};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
struct Tiefe {
    w: usize,
    h: usize,
    sx: f64,
    sy: f64,
    pixel: Vec<(f64, usize)>,
}
const NAH: f64 = 1e-4;
fn zwischen(a: Welt, b: Welt, t: f64) -> Welt {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn clip(a: Welt, b: Welt) -> Welt {
    zwischen(a, b, (NAH - a[2]) / (b[2] - a[2]))
}
impl Tiefe {
    fn neu([breite, hoehe]: [usize; 2]) -> Self {
        let f = (1120. / breite.max(hoehe) as f64).min(1.);
        let w = (breite as f64 * f).ceil() as usize;
        let h = (hoehe as f64 * f).ceil() as usize;
        Self {
            w,
            h,
            sx: w as f64 / breite as f64,
            sy: h as f64 / hoehe as f64,
            pixel: vec![(0., NICHTS); w * h],
        }
    }
    fn fuellen(&mut self, szene: &Szene, p: &Projektion) {
        for t in &szene.dreiecke {
            let d = t.welt.map(|q| p.tiefenpunkt(q.map(f64::from)));
            if d.iter().all(|q| q[2] < NAH) {
                continue;
            }
            if d.iter().all(|q| q[2] >= NAH) {
                self.dreieck(d, t.id);
                continue;
            }
            let mut r = Vec::with_capacity(4);
            for i in 0..3 {
                let (a, b) = (d[i], d[(i + 1) % 3]);
                if a[2] >= NAH {
                    r.push(a);
                }
                if (a[2] >= NAH) != (b[2] >= NAH) {
                    r.push(clip(a, b));
                }
            }
            for i in 2..r.len() {
                self.dreieck([r[0], r[i - 1], r[i]], t.id);
            }
        }
    }
    fn raster(&self, [x, y, z]: Welt) -> Welt {
        [self.sx * x / z, self.sy * y / z, z.recip()]
    }
    fn dreieck(&mut self, d: [Welt; 3], id: usize) {
        let [[x, y, z], [b, c, t], [e, f, g]] = d.map(|q| self.raster(q));
        let links = x.min(b).min(e).floor().max(0.) as usize;
        let rechts = (x.max(b).max(e).ceil() as usize).min(self.w);
        let oben = y.min(c).min(f).floor().max(0.) as usize;
        let unten = (y.max(c).max(f).ceil() as usize).min(self.h);
        if rechts <= links || unten <= oben {
            return;
        }
        let (bx, by, cx, cy) = (b - x, c - y, e - x, f - y);
        let det = bx * cy - cx * by;
        if det.abs() < 1e-8 {
            return;
        }
        for j in oben..unten {
            for i in links..rechts {
                let (u, v) = (i as f64 + 0.5 - x, j as f64 + 0.5 - y);
                let a = (u * cy - v * cx) / det;
                let b = (v * bx - u * by) / det;
                if a.min(b) >= 0. && a + b <= 1.0000001 {
                    let inv = z + a * (t - z) + b * (g - z);
                    let pixel = &mut self.pixel[j * self.w + i];
                    if inv > pixel.0 {
                        *pixel = (inv, id)
                    }
                }
            }
        }
    }
    fn sichtbar(&self, [u, v, z]: Welt, r: &Rahmen) -> bool {
        if u < 0. || v < 0. || u >= self.w as f64 || v >= self.h as f64 || z <= 0. {
            return false;
        }
        let (d, id) = self.pixel[v as usize * self.w + u as usize];
        id == r.wand || r.loch.is_some_and(|j| id == OEFFNUNG + r.wand * 1024 + j) || d < z * 1.003
    }
    fn segment(&self, p: &Projektion, r: &Rahmen, i: usize, liste: &mut Vec<Linie>) -> f64 {
        let (mut a, mut b) = (
            p.tiefenpunkt(r.ecken[i]),
            p.tiefenpunkt(r.ecken[(i + 1) % 4]),
        );
        if a[2] < NAH && b[2] < NAH {
            return 0.;
        }
        if a[2] < NAH {
            a = clip(a, b)
        }
        if b[2] < NAH {
            b = clip(b, a)
        }
        let (a, b) = (self.raster(a), self.raster(b));
        let (mut lo, mut hi) = (0.0f64, 1.0f64);
        for (k, g) in [self.w as f64, self.h as f64].into_iter().enumerate() {
            let v = b[k] - a[k];
            if v.abs() < 1e-10 {
                if a[k] < 0. || a[k] >= g {
                    return 0.;
                }
            } else {
                let (x, y) = (-a[k] / v, (g - a[k]) / v);
                lo = lo.max(x.min(y));
                hi = hi.min(x.max(y));
            }
        }
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if (hi - lo) * len < 2. {
            return 0.;
        }
        let n = (((hi - lo) * len * 0.65).ceil() as usize).clamp(2, 1280);
        let bild = |t: f64| zwischen(a, b, t);
        let px = |t: f64| {
            let v = bild(t);
            [
                (v[0] * 10000. / self.w as f64).round().clamp(0., 10000.) as u16,
                (v[1] * 10000. / self.h as f64).round().clamp(0., 10000.) as u16,
            ]
        };
        let mut start = None;
        let mut anteil = 0.;
        for j in 0..=n {
            let t = lo + (hi - lo) * j as f64 / n as f64;
            if j < n
                && (p.ebene.is_some() || self.sichtbar(bild(t + (hi - lo) * 0.5 / n as f64), r))
            {
                if start.is_none() {
                    start = Some(t)
                }
            } else if let Some(s) = start.take() {
                anteil += t - s;
                if (t - s) * len >= 2. && liste.len() < 3900 {
                    let [x, y] = px(s);
                    let [u, v] = px(t);
                    liste.push(Linie(r.id.clone(), [x, y, u, v]));
                }
            }
        }
        anteil
    }
}

fn rahmen(b: &mut Bild, szene: &Szene, teile: &[Rahmen]) -> BTreeMap<String, [f64; 4]> {
    let mut result = BTreeMap::new();
    let Some(p) = &b.projektion else {
        return result;
    };
    let mut z = Tiefe::neu(b.pixel);
    if p.standort.is_some() {
        z.fuellen(szene, p);
    }
    let mut linien = Vec::new();
    for r in teile {
        if let Some(ort) = p.standort {
            if let Some(n) = r.aussen {
                let [x, y, _] = r.ecken[0];
                if (ort[0] - x) * n[0] + (ort[1] - y) * n[1] <= 0. {
                    continue;
                }
            }
        } else if r.ecken.iter().any(|q| p.bild(*q, b.pixel).is_none()) {
            continue;
        }
        let werte = std::array::from_fn(|i| z.segment(p, r, i, &mut linien));
        result.insert(r.id.clone(), werte);
    }
    b.linien = linien;
    result
}
/// Erkennt Verdeckungen auch durch den eigenen Balkon und modellierte Blenden.
/// Reine Fassadenbezüge bekommen keine räumliche Sichtbarkeitsbestätigung.
pub(crate) fn projizieren(
    m: &Modell,
    serie: &mut kamerabild::Serie,
    stop: &AtomicBool,
) -> Result<(), String> {
    let mut szene = Szene::kamera(0., 1., 0., 1.);
    szene.keller = true;
    szene.geometrie(m, &Blatt::default(), false, false, false);
    if szene.dreiecke.len() > 360000 {
        return Err("Modell für die Sichtkontrolle zu groß. Bauteilauswahl eingrenzen.".into());
    }
    let teile = kamerabild::rahmen(m);
    let mut sichtbar = BTreeMap::new();
    for b in &mut serie.bilder {
        if stop.load(Ordering::Relaxed) {
            return Err("Abgebrochen.".into());
        }
        sichtbar.insert(b.bild, rahmen(b, &szene, &teile));
    }
    serie.korrekturen.retain(|v|{
        let k=match v.kante.as_str(){"Brüstung"=>2,"Sturz"=>0,"Anfang"=>3,_=>1};
        if let Some(n)=v.bilder.iter().find(|&n|sichtbar.get(n).and_then(|b|b.get(&v.id)).is_none_or(|a|a[k]<0.55)){
            serie.offen.push(format!("{} · {} in Bild #{n} verdeckt oder angeschnitten. Eine freie Gegenansicht der ganzen Kante aufnehmen.",v.id,v.kante));false
        }else{true}
    });
    Ok(())
}
