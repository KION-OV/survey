//! Kontrollen im Bildraum. Nur bereits angehängte und zugeordnete Bilder
//! dürfen hier verwendet werden. Keine Suche nach zusätzlichen Originalen.
mod laibungen;
use super::{dekodieren, Modell, Punkt};
use crate::atelier::bildbezug::{Bildbezug, Entzerrung};
use image::RgbImage;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) fn strich(bild: &mut RgbImage, a: Punkt, b: Punkt, farbe: [u8; 3], breite: f64) {
    let (w, h) = (bild.width() as f64, bild.height() as f64);
    let [x, y] = [a[0] * w, a[1] * h];
    let [dx, dy] = [(b[0] - a[0]) * w, (b[1] - a[1]) * h];
    let mut lo = 0.0f64;
    let mut hi = 1.0f64;
    for (p, d, max) in [(x, dx, w), (y, dy, h)] {
        if d.abs() < 1e-10 {
            if p < 0. || p >= max {
                return;
            }
        } else {
            let (u, v) = (-p / d, (max - p) / d);
            lo = lo.max(u.min(v));
            hi = hi.min(u.max(v));
        }
    }
    if lo > hi {
        return;
    }
    let n = ((hi - lo) * dx.abs().max(dy.abs())).ceil().max(1.) as usize;
    for k in 0..=n {
        let t = lo + (hi - lo) * k as f64 / n as f64;
        let (u, v) = (x + dx * t, y + dy * t);
        let r = breite.ceil() as i32;
        for j in -r..=r {
            for i in -r..=r {
                let (s, q) = (u.floor() as i32 + i, v.floor() as i32 + j);
                if s < 0 || q < 0 || s >= bild.width() as i32 || q >= bild.height() as i32 {
                    continue;
                }
                let d = (s as f64 + 0.5 - u).hypot(q as f64 + 0.5 - v);
                if d >= breite {
                    continue;
                }
                let a = if d < breite * 0.52 { 0.78 } else { 0.35 };
                let p = bild.get_pixel_mut(s as u32, q as u32);
                for (b, c) in p.0.iter_mut().zip(farbe) {
                    *b = (*b as f64 * (1. - a) + c as f64 * a).round() as u8;
                }
            }
        }
    }
}
fn zeichne(img: &mut RgbImage, m: &Modell, b: &Bildbezug, fit: &Entzerrung) -> bool {
    const WAND: [u8; 3] = [0, 166, 196];
    const OEFFNUNG: [u8; 3] = [234, 37, 106];
    const TREPPE: [u8; 3] = [146, 82, 238];
    let breite = (f64::from(img.width().max(img.height())) / 1100.).clamp(1.0, 2.4);
    let mut anzahl = 0;
    let mut linie = |a: Punkt, z: Punkt, f: [u8; 3]| {
        if let (Some(a), Some(z)) = (fit.bild(a), fit.bild(z)) {
            if anzahl >= 6000 {
                return;
            }
            strich(
                img,
                a,
                z,
                f,
                if f == OEFFNUNG { 1.7 * breite } else { breite },
            );
            anzahl += 1;
        }
    };
    for w in &m.waende {
        if let Some(f) = &b.fassade {
            let (Some(a), Some(u), Some(z), Some(h)) = (
                f.station(w.a),
                f.station(w.b),
                m.wandfuss(w).map(|h| h - m.dz(&f.staffel)),
                m.wandhoehe(w),
            ) else {
                continue;
            };
            let mut rahmen = |x: f64, y: f64, v: f64, t: f64, c| {
                let r = [[x, -y], [v, -y], [v, -t], [x, -t]];
                for j in 0..4 {
                    linie(r[j], r[(j + 1) % 4], c);
                }
            };
            rahmen(a, z, u, z + h, WAND);
            for o in &w.oeffnungen {
                let Some((br, h)) = o.bruestung.zip(o.hoehe) else {
                    continue;
                };
                let d = (u - a).signum();
                let start = a + o.ab * d;
                rahmen(start, z + br, start + o.breite * d, z + br + h, OEFFNUNG);
            }
        } else if w.ebene == b.ebene {
            linie(w.a, w.b, WAND);
            for o in &w.oeffnungen {
                linie(w.punkt(o.ab), w.punkt(o.ab + o.breite), OEFFNUNG);
            }
        }
    }
    if b.fassade.is_none() {
        for (ix, stellen) in m.fortsetzungen().unwrap_or_default() {
            let w = &m.waende[ix];
            if w.ebene != b.ebene {
                continue;
            }
            for f in stellen {
                linie(w.punkt(f.von), w.punkt(f.bis), OEFFNUNG)
            }
        }
        for t in m.treppen.iter().filter(|t| t.ebene == b.ebene) {
            for seg in t.linie.windows(2) {
                linie(seg[0], seg[1], TREPPE);
            }
        }
    }
    for p in &b.punkte {
        if !p.kontrolle {
            continue;
        }
        if let Some(q) = fit.bild(p.xy) {
            strich(img, p.uv, q, [255, 125, 0], breite);
            strich(img, p.uv, p.uv, [255, 125, 0], breite * 2.7);
        }
    }
    anzahl > 0
}

pub(super) fn vorbereiten(
    m: &Modell,
    dateien: &[PathBuf],
    nummern: &[usize],
    ziel: &Path,
    stop: &AtomicBool,
) -> Result<Vec<(PathBuf, String)>, String> {
    let mut result = Vec::new();
    let mut fenster = Vec::new();
    for b in &m.bildbezuege {
        if stop.load(Ordering::Relaxed) {
            return Err("Abgebrochen.".into());
        }
        if result.len() >= 6 {
            break;
        }
        let Some(k) = nummern.iter().position(|nr| *nr == b.bild) else {
            continue;
        };
        let Ok(fit) = b.berechnen() else { continue };
        let bild = dekodieren(&dateien[k])?;
        let mut img = if bild.width().max(bild.height()) > 1750 {
            bild.thumbnail(1750, 1750).into_rgb8()
        } else {
            bild.into_rgb8()
        };
        if fenster.len() < 4 && b.fassade.is_some() {
            if let Some((blatt, legende)) = laibungen::blatt(m, b, &fit, &img, stop) {
                let pfad = ziel.join(format!("fenster-{}.png", fenster.len() + 1));
                blatt.save(&pfad).map_err(|e| e.to_string())?;
                fenster.push((pfad, legende));
            }
        }
        if !zeichne(&mut img, m, b, &fit) {
            continue;
        }
        let pfad = ziel.join(format!("vergleich-{}.png", result.len() + 1));
        img.save(&pfad).map_err(|e| e.to_string())?;
        let typ = if b.fassade.is_some() {
            "Fassade"
        } else {
            "Grundriss"
        };
        result.push((
            pfad,
            format!("#{} · {} · {}", b.bild, typ, m.ebenen[b.ebene].name),
        ));
    }
    result.extend(fenster);
    Ok(result)
}
