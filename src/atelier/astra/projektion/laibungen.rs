//! Ausschnitte aus dem registrierten Original. Die Abbildung wird für jede
//! Öffnung in Richtung der Wandachse berechnet, auch bei gewendeten Wänden.
use super::*;
const K: u32 = 320;
const BREITE: u32 = 2 * K + 12;
const HOEHE: u32 = K + 12;

fn pixel(bild: &RgbImage, [u, v]: Punkt) -> Option<image::Rgb<u8>> {
    if !(0. ..=1.).contains(&u) || !(0. ..=1.).contains(&v) {
        return None;
    }
    let x = (u * f64::from(bild.width()) - 0.5).clamp(0., f64::from(bild.width() - 1));
    let y = (v * f64::from(bild.height()) - 0.5).clamp(0., f64::from(bild.height() - 1));
    let (a, b) = (x as u32, y as u32);
    let p = (a + 1).min(bild.width() - 1);
    let q = (b + 1).min(bild.height() - 1);
    let (t, s) = (x.fract(), y.fract());
    Some(image::Rgb(std::array::from_fn(|i| {
        let zeile = |j| {
            f64::from(bild.get_pixel(a, j)[i]) * (1. - t) + f64::from(bild.get_pixel(p, j)[i]) * t
        };
        (zeile(b) * (1. - s) + zeile(q) * s).round() as u8
    })))
}

/// Die Doppelansicht trennt Rohbild und Kontur. Ein digital vergrößerter
/// Ausschnitt liefert keine zusätzlichen Messpunkte oder neuen Originale.
pub(super) fn blatt(
    m: &Modell,
    b: &Bildbezug,
    fit: &Entzerrung,
    original: &RgbImage,
    stop: &AtomicBool,
) -> Option<(RgbImage, String)> {
    let f = b.fassade.as_ref()?;
    let mut felder = vec![];
    for w in &m.waende {
        let (Some(a), Some(u), Some(z)) = (f.station(w.a), f.station(w.b), m.wandfuss(w)) else {
            continue;
        };
        let richtung = (u - a).signum();
        for o in &w.oeffnungen {
            let Some((br, h)) = o.bruestung.zip(o.hoehe) else {
                continue;
            };
            let x = a + (o.ab + o.breite * 0.5) * richtung;
            let mitte = z - m.dz(&f.staffel) + br + h * 0.5;
            let Some([l, r]) = fit.bild([x, -mitte]) else {
                continue;
            };
            if !(0. ..=1.).contains(&l) || !(0. ..=1.).contains(&r) {
                continue;
            }
            let ecken = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]
                .map(|[a, b]| fit.bild([x + a * o.breite * 0.5, -mitte + b * h * 0.5]));
            let [Some(a), Some(d), Some(e), Some(g)] = ecken else {
                continue;
            };
            if [a, d, e, g]
                .iter()
                .flatten()
                .any(|q| !(-0.02..=1.02).contains(q))
            {
                continue;
            }
            let pixelabstand = |a: Punkt, z: Punkt| {
                ((a[0] - z[0]) * f64::from(original.width()))
                    .hypot((a[1] - z[1]) * f64::from(original.height()))
            };
            let eng = pixelabstand(a, d)
                .min(pixelabstand(d, e))
                .min(pixelabstand(e, g))
                .min(pixelabstand(g, a));
            if eng < 9. {
                continue;
            }
            felder.push((eng, x, mitte, richtung, o, h));
        }
    }
    felder.sort_by(|a, b| b.0.total_cmp(&a.0));
    felder.truncate(12);
    if felder.is_empty() {
        return None;
    }
    let spalten = (felder.len() as u32).min(2);
    let zeilen = (felder.len() as u32).div_ceil(spalten);
    let mut bild = RgbImage::from_pixel(spalten * BREITE, zeilen * HOEHE, image::Rgb([39, 53, 64]));
    let mut namen = Vec::new();
    for (i, (eng, x, mitte, richtung, o, h)) in felder.into_iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let links = i as u32 % spalten * BREITE + 4;
        let oben = i as u32 / spalten * HOEHE + 6;
        let seite = o.breite.max(h) * 1.62;
        let faktor = seite / f64::from(K);
        for j in 0..K {
            let y = (f64::from(j) + 0.5 - f64::from(K) / 2.) * faktor;
            for k in 0..K {
                let dx = (f64::from(k) + 0.5 - f64::from(K) / 2.) * faktor;
                let Some(farbe) = fit
                    .bild([x + dx * richtung, -mitte + y])
                    .and_then(|p| pixel(original, p))
                else {
                    continue;
                };
                bild.put_pixel(links + k, oben + j, farbe);
                let d = dx.abs() - o.breite * 0.5;
                let e = y.abs() - h * 0.5;
                let rand = d.max(e).abs() <= faktor;
                bild.put_pixel(
                    links + k + K + 4,
                    oben + j,
                    if rand {
                        image::Rgb([245, 35, 102])
                    } else {
                        farbe
                    },
                );
            }
        }
        namen.push(format!(
            "{} (Seite {seite:.3} {}, kürzeste Originalkante ca. {eng:.0} px)",
            o.id, m.einheit
        ));
    }
    Some((bild,format!("#{} · Entzerrte Laibungen · {spalten} Doppelbilder je Zeile, zeilenweise ab oben links. Jeweils links ohne Markierung, rechts bisherige Öffnung in Magenta. Beide ab Wandanfang A links, B rechts, Öffnungsmitte im Zentrum. Kontrollabweichung des Bildbezugs im Prüfbericht beachten. {}",b.bild,namen.join(", "))))
}
