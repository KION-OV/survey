//! Geometrische Bausteine für die Ansicht. Eingaben in Metern, Z nach oben.
//! Die Flächen dienen nur der Darstellung. Mengen und Nachweise bleiben im Fachmodell.
//! SPDX-License-Identifier: AGPL-3.0-only
use crate::{Objekt, Punkt, Rgb};
type R<T> = Result<T, String>;
/// Punkt oder Maßpaar in der horizontalen Ebene in Metern.
pub type XY = [f64; 2];
fn plus(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] + b[i])
}
fn minus(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mal(a: Punkt, k: f64) -> Punkt {
    a.map(|v| v * k)
}
fn kreuz([x, y, z]: Punkt, [i, j, k]: Punkt) -> Punkt {
    [y * k - z * j, z * i - x * k, x * j - y * i]
}
fn laenge(a: Punkt) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
pub(crate) fn dreieck(o: &mut Objekt, p: [Punkt; 3], farbe: Rgb) {
    if laenge(kreuz(minus(p[1], p[0]), minus(p[2], p[0]))) >= 1e-14 {
        o.dreiecke.push((p, farbe))
    }
}
/// Teilt ein umlaufend geordnetes Viereck entlang der Diagonale von a nach c. Entartete Teildreiecke entfallen.
pub fn flaeche(o: &mut Objekt, [a, b, c, d]: [Punkt; 4], farbe: Rgb) {
    dreieck(o, [a, b, c], farbe);
    dreieck(o, [a, c, d], farbe);
}
/// Seiten und Stirnflächen zwischen den zwei Querschnitten eines Körpers.
pub fn koerper(o: &mut Objekt, a: [Punkt; 4], b: [Punkt; 4], farbe: Rgb) {
    flaeche(o, [a[3], a[2], a[1], a[0]], farbe);
    flaeche(o, b, farbe);
    for i in 0..4 {
        let j = (i + 1) % 4;
        flaeche(o, [a[i], a[j], b[j], b[i]], farbe)
    }
}
/// Räumlicher Stab mit rechteckigem Querschnitt. Breite und Höhe liegen
/// senkrecht zur Achse. Bei einer lotrechten Stütze liegt die Breite entlang X.
pub fn stab(o: &mut Objekt, a: Punkt, b: Punkt, breite: f64, hoehe: f64, farbe: Rgb) -> R<()> {
    let d = minus(b, a);
    let len = laenge(d);
    if ![len, breite, hoehe]
        .iter()
        .all(|v| v.is_finite() && *v > 1e-7)
    {
        return Err("Ungültige Stabachse oder Querschnittsmaße.".into());
    }
    let t = mal(d, 1. / len);
    let l = t[0].hypot(t[1]);
    let u = if l < 1e-10 {
        [1., 0., 0.]
    } else {
        [-t[1] / l, t[0] / l, 0.]
    };
    let v = mal(kreuz(t, u), hoehe / 2.);
    let u = mal(u, breite / 2.);
    let q = |x: Punkt| {
        [
            minus(minus(x, u), v),
            minus(plus(x, u), v),
            plus(plus(x, u), v),
            plus(minus(x, u), v),
        ]
    };
    koerper(o, q(a), q(b), farbe);
    Ok(())
}
/// Schließt konkave Platten mit Ausschnitten. Die oberen und unteren Dreiecke
/// erhalten entgegengesetzten Drehsinn. Außenrand und Lochränder sind getrennt.
#[cfg(feature = "plan")]
pub fn platte(
    o: &mut Objekt,
    ring: &[XY],
    loecher: &[Vec<XY>],
    unten: f64,
    oben: f64,
    farbe: Rgb,
) -> R<()> {
    polygon(o, ring, loecher, Some(unten), oben, farbe)
}
/// Einseitige horizontale Grenzfläche ohne erfundene Bauteildicke, z. B.
/// für das Zonenmodell der thermischen Berechnung.
#[cfg(feature = "plan")]
pub fn horizontal(o: &mut Objekt, ring: &[XY], loecher: &[Vec<XY>], z: f64, farbe: Rgb) -> R<()> {
    polygon(o, ring, loecher, None, z, farbe)
}
#[cfg(feature = "plan")]
fn polygon(
    o: &mut Objekt,
    ring: &[XY],
    loecher: &[Vec<XY>],
    unten: Option<f64>,
    oben: f64,
    farbe: Rgb,
) -> R<()> {
    let fehler = "Umriss, Ausschnitt oder Höhe der Platte ist ungültig.";
    if !oben.is_finite() || unten.is_some_and(|u| !u.is_finite() || oben <= u) {
        return Err(fehler.into());
    }
    let mut xy = Vec::new();
    let mut anfang = Vec::new();
    let mut rand = Vec::new();
    let mut soll = 0.;
    let mut orig = [0., 0.];
    for (nr, v) in std::iter::once(ring)
        .chain(loecher.iter().map(Vec::as_slice))
        .enumerate()
    {
        let mut v = v.to_vec();
        if v.len() > 1 && v.first() == v.last() {
            v.pop();
        }
        if !(3..=65536).contains(&v.len())
            || v.iter().flatten().any(|a| !a.is_finite())
            || xy.len() / 2 + v.len() > 131072
        {
            return Err(fehler.into());
        }
        if nr == 0 {
            orig = v[0]
        } else {
            anfang.push(xy.len() / 2)
        }
        let kreis = |a: XY, b: XY| {
            (a[0] - orig[0]) * (b[1] - orig[1]) - (a[1] - orig[1]) * (b[0] - orig[0])
        };
        let a = (0..v.len())
            .map(|i| kreis(v[i], v[(i + 1) % v.len()]))
            .sum::<f64>()
            * 0.5;
        if a.abs() < 1e-10 {
            return Err(fehler.into());
        }
        if (a > 0.) != (nr == 0) {
            v.reverse()
        }
        soll += if nr == 0 { a.abs() } else { -a.abs() };
        for &p in &v {
            xy.extend_from_slice(&[p[0] - orig[0], p[1] - orig[1]])
        }
        rand.push(v);
    }
    let indices = earcutr::earcut(&xy, &anfang, 2).map_err(|_| fehler)?;
    let punkt = |i: usize, z: f64| [xy[i * 2] + orig[0], xy[i * 2 + 1] + orig[1], z];
    let mut summe = 0.;
    let mut oben_dreiecke = Vec::new();
    for t in indices.chunks_exact(3) {
        let mut ps = [punkt(t[0], oben), punkt(t[1], oben), punkt(t[2], oben)];
        let f = kreuz(minus(ps[1], ps[0]), minus(ps[2], ps[0]))[2];
        if f < 0. {
            ps.swap(0, 1)
        }
        summe += f.abs() / 2.;
        oben_dreiecke.push(ps);
    }
    if soll < 1e-10 || (soll - summe).abs() > 1e-7 * soll.max(1.) {
        return Err(fehler.into());
    }
    for [a, b, c] in oben_dreiecke {
        dreieck(o, [a, b, c], farbe);
        if let Some(unten) = unten {
            dreieck(o, [c, b, a].map(|[x, y, _]| [x, y, unten]), farbe);
        }
    }
    let Some(unten) = unten else {
        return Ok(());
    };
    for v in rand {
        for i in 0..v.len() {
            let [x, y] = v[i];
            let [u, w] = v[(i + 1) % v.len()];
            flaeche(
                o,
                [[x, y, unten], [u, w, unten], [u, w, oben], [x, y, oben]],
                farbe,
            )
        }
    }
    Ok(())
}
/// Öffnung entlang der Wandachse. Der Mittelpunkt ist als Sehnenanteil
/// angegeben. Die beiden Laibungsmaße verbreitern die Außenseite.
#[derive(Clone, Copy, Debug)]
pub struct Ausschnitt {
    /// Anteil zwischen Anfang und Ende, auf die Bogenlänge übertragen.
    pub mitte: f64,
    /// Öffnungsbreite in Metern entlang der Achse.
    pub breite: f64,
    /// Höhe der Unterkante über dem Wandfuß in Metern.
    pub bruestung: f64,
    /// Lichte Höhe in Metern.
    pub hoehe: f64,
    /// Erweiterung links und rechts in Metern.
    pub laibung: XY,
}
#[derive(Clone, Copy, Debug)]
/// Gerade oder kreisbogenförmige Wand mit linear veränderlichem Querschnitt.
pub struct Wand {
    /// Achsenanfang in Metern.
    pub a: XY,
    /// Achsenende in Metern.
    pub b: XY,
    /// Weltlage des Wandfußes in Metern.
    pub z: f64,
    /// Dicken am Anfang und Ende in Metern.
    pub dicke: XY,
    /// Höhen über dem Wandfuß an Anfang und Ende in Metern.
    pub hoehe: XY,
    /// Vorzeichenbehaftete Pfeilhöhe in Metern, maximal 49 % der Sehnenlänge.
    pub bogen: f64,
    /// Seitlicher Versatz in Normalenrichtung je Höhenmeter.
    pub neigung: f64,
}
impl Wand {
    /// Projektion auf die Sehne. Die Bogenlänge wird erst beim Aufbau
    /// eingesetzt, wie bei der Formwand in PLAN.
    pub fn anteil(&self, p: XY) -> f64 {
        let d = [self.b[0] - self.a[0], self.b[1] - self.a[1]];
        ((p[0] - self.a[0]) * d[0] + (p[1] - self.a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1])
    }
    /// Erzeugt Wand und Öffnungen separat. Die Paneele erscheinen in derselben
    /// Reihenfolge wie die Eingabe, auch bei umgekehrter Wandrichtung.
    pub fn zeichnen(
        &self,
        o: &mut Objekt,
        farbe: Rgb,
        oeffnungen: &mut [(Ausschnitt, Objekt, Rgb)],
    ) -> R<()> {
        let mut weiter = |_: XY, _: XY, _: f64| None;
        self.mit_wandkopf(o, farbe, oeffnungen, &mut weiter)
    }
    /// Wie [`Self::zeichnen`]. Der Rückruf erhält Ort, Normale und Neigung und liefert die lokale Höhe in Metern oder None für das lineare Profil.
    pub fn mit_wandkopf(
        &self,
        o: &mut Objekt,
        farbe: Rgb,
        oeffnungen: &mut [(Ausschnitt, Objekt, Rgb)],
        kopf: &mut impl FnMut(XY, XY, f64) -> Option<f64>,
    ) -> R<()> {
        let fehler = "Wandachse, Profil oder Öffnungen sind widersprüchlich.";
        let dx = self.b[0] - self.a[0];
        let dy = self.b[1] - self.a[1];
        let c = dx.hypot(dy);
        let b = if self.bogen.abs() < 1e-8 {
            0.
        } else {
            self.bogen
        };
        if !c.is_finite()
            || c < 1e-6
            || !b.is_finite()
            || b.abs() > 0.49 * c
            || !self.z.is_finite()
            || !self.neigung.is_finite()
            || self
                .dicke
                .iter()
                .chain(&self.hoehe)
                .any(|x| !x.is_finite() || *x <= 0.)
            || oeffnungen.len() > 512
        {
            return Err(fehler.into());
        }
        let k = 8. * b / (c * c + 4. * b * b);
        let len = if k == 0. {
            c
        } else {
            4. * (2. * b / c).atan() / k
        };
        let [tx, ty] = [dx / c, dy / c];
        let linear = |[a, b]: XY, t: f64| a + (b - a) * t;
        let station = |s: f64, q: f64| {
            let alpha = k * (s - len / 2.);
            let (sin, cos) = alpha.sin_cos();
            let (x, y) = if k == 0. {
                (s, 0.)
            } else {
                (c / 2. + sin / k, b - 2. * (alpha / 2.).sin().powi(2) / k)
            };
            let n = [tx * sin - ty * cos, ty * sin + tx * cos];
            let ds = (q - 0.5) * linear(self.dicke, s / len);
            let p = [
                self.a[0] + tx * x - ty * y + n[0] * ds,
                self.a[1] + ty * x + tx * y + n[1] * ds,
            ];
            (p, n)
        };
        let mut segmente = Vec::new();
        for (i, (a, _, _)) in oeffnungen.iter().enumerate() {
            let s = a.mitte * len;
            let l = s - a.breite / 2.;
            let r = s + a.breite / 2.;
            let links = [l - a.laibung[0], l];
            let rechts = [r + a.laibung[1], r];
            let ob = a.bruestung + a.hoehe;
            if ![
                a.mitte,
                a.breite,
                a.bruestung,
                a.hoehe,
                ob,
                a.laibung[0],
                a.laibung[1],
            ]
            .iter()
            .all(|v| v.is_finite())
                || a.hoehe <= 0.
                || a.bruestung < 0.
                || (0..2).any(|j| {
                    links[j] < -1e-6 || rechts[j] > len + 1e-6 || rechts[j] - links[j] < 1e-6
                })
            {
                return Err(fehler.into());
            }
            segmente.push((links.map(|v| v.max(0.)), rechts.map(|v| v.min(len)), i))
        }
        segmente.sort_by(|a, b| a.0[1].total_cmp(&b.0[1]));
        let mut anfang = [0., 0.];
        // Die äußere Seite und die innere Seite können bei schrägen Laibungen
        // verschiedene Stationen haben. Deshalb wird je Seite interpoliert.
        let mut feld = |l: XY,
                        r: XY,
                        unten: f64,
                        oben: Option<f64>,
                        o: &mut Objekt,
                        farbe: Rgb,
                        scheibe: bool|
         -> R<()> {
            if (0..2).any(|j| l[j] > r[j] + 1e-6) {
                return Err(fehler.into());
            }
            let laenge = (r[0] - l[0]).max(r[1] - l[1]);
            if laenge < 1e-8 || oben == Some(unten) {
                return Ok(());
            }
            let n = if k == 0. {
                1
            } else {
                ((laenge * k.abs() / (2. * (1. - 0.001 * k.abs()).clamp(-1., 1.).acos()).max(0.003))
                    .ceil() as usize)
                    .clamp(1, 256)
            };
            let mut querschnitt = |t: f64| -> R<[Punkt; 4]> {
                let punkt = |seite: usize, h: f64| {
                    let q = if scheibe { 0.5 } else { seite as f64 };
                    let s = linear([linear([l[0], r[0]], t), linear([l[1], r[1]], t)], q);
                    let (p, v) = station(s, q);
                    [
                        p[0] + h * self.neigung * v[0],
                        p[1] + h * self.neigung * v[1],
                        self.z + h,
                    ]
                };
                let mut hoehe = [0.; 2];
                for (j, h) in hoehe.iter_mut().enumerate() {
                    let s = linear([l[j], r[j]], t);
                    let (p, v) = station(s, j as f64);
                    let max =
                        kopf(p, v, self.neigung).unwrap_or_else(|| linear(self.hoehe, s / len));
                    *h = oben.unwrap_or(max);
                    if !max.is_finite() || !h.is_finite() || *h < unten - 1e-6 || *h > max + 1e-6 {
                        return Err(fehler.into());
                    }
                }
                Ok([
                    punkt(0, unten),
                    punkt(1, unten),
                    punkt(1, hoehe[1]),
                    punkt(0, hoehe[0]),
                ])
            };
            let mut a = querschnitt(0.)?;
            for j in 1..=n {
                let b = querschnitt(j as f64 / n as f64)?;
                if scheibe {
                    flaeche(o, [a[0], b[0], b[3], a[3]], farbe);
                } else {
                    koerper(o, a, b, farbe)
                }
                a = b;
            }
            Ok(())
        };
        for (l, r, i) in segmente {
            let (a, ref mut paneel, akzent) = oeffnungen[i];
            let ob = a.bruestung + a.hoehe;
            feld(anfang, l, 0., None, o, farbe, false)?;
            feld(l, r, 0., Some(a.bruestung), o, farbe, false)?;
            feld(l, r, ob, None, o, farbe, false)?;
            feld(l, r, a.bruestung, Some(ob), paneel, akzent, true)?;
            anfang = r;
        }
        feld(anfang, [len, len], 0., None, o, farbe, false)
    }
}
