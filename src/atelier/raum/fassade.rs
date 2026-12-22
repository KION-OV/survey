use super::super::{ausbau::Ort3, Dach, Seite, Wand};
use super::*;

pub(super) fn ton(s: &str, standard: [u8; 3]) -> Color32 {
    let [r, g, b] = rgb(s).unwrap_or(standard);
    Color32::from_rgb(r, g, b)
}
pub(crate) fn schnittstation(w: &Wand, a: Punkt, b: Punkt) -> Option<f64> {
    let dx = w.b[0] - w.a[0];
    let dy = w.b[1] - w.a[1];
    let u = b[0] - a[0];
    let v = b[1] - a[1];
    let det = dx * v - dy * u;
    if det.abs() < 1e-8 {
        return None;
    }
    let x = a[0] - w.a[0];
    let y = a[1] - w.a[1];
    let t = (x * v - y * u) / det;
    let s = (x * dy - y * dx) / det;
    if !(0.0..=1.).contains(&t) || !(0.0..=1.).contains(&s) {
        return None;
    }
    Some(t * w.laenge())
}
pub(crate) fn deckpunkt(mut p: V, seiten: &[(&Dach, Seite)], oben: f64) -> V {
    let xy = [p[0] as f64, p[1] as f64];
    for (d, s) in seiten {
        let inside = s
            .ring
            .iter()
            .zip(s.ring.iter().cycle().skip(1))
            .all(|(a, b)| (b[0] - a[0]) * (xy[1] - a[1]) - (b[1] - a[1]) * (xy[0] - a[0]) >= -1e-5);
        if inside {
            let z = s.hoehe(d, xy) - d.dicke.unwrap_or(0.) * 0.52;
            if (p[2] as f64 - oben).abs() < 0.0002 || p[2] as f64 > z {
                p[2] = z as f32;
            }
            break;
        }
    }
    p
}
fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V, k: f32) -> V {
    a.map(|x| x * k)
}
fn len(v: V) -> f32 {
    dot(v, v).sqrt()
}
fn einheit(v: V) -> V {
    mul(v, 1. / len(v).max(0.0000001))
}
fn ort(p: Ort3) -> V {
    p.map(|x| x as f32)
}
impl Szene {
    pub(super) fn kamera(sin: f32, cos: f32, e: f32, b: f32) -> Self {
        Self {
            linse: None,
            sonne: None,
            freistellen: false,
            umfeld: Default::default(),
            sin,
            cos,
            e,
            b,
            licht: [-0.44, 0.58, 0.685],
            dreiecke: Vec::new(),
            bauteilnamen: Vec::new(),
            gruppen: Vec::new(),
            messansicht: false,
            treppengruppen: Vec::new(),
            bounds: Rect::NOTHING,
            offen: 0,
            material: Material::Putz,
            ebene: None,
            gelände: Color32::from_rgb(233, 235, 232),
            roh: false,
            keller: false,
            ohne_wandannahmen: false,
            wandtiefen: Vec::new(),
        }
    }
    fn prism(&mut self, pts: [V; 8], c: Color32, id: usize) {
        for ix in [
            [0, 1, 5, 4],
            [1, 2, 6, 5],
            [2, 3, 7, 6],
            [3, 0, 4, 7],
            [4, 5, 6, 7],
            [3, 2, 1, 0],
        ] {
            self.quad(ix.map(|i| pts[i]), c, id);
        }
    }
    pub(super) fn stab(&mut self, a: V, b: V, w: f32, h: f32, c: Color32, id: usize, rund: bool) {
        if w < 1e-6 || h < 1e-6 {
            return;
        }
        let d = einheit(minus(b, a));
        if dot(d, d) < 0.99 {
            return;
        }
        let n = if d[2].abs() > 0.99999 {
            [1., 0., 0.]
        } else {
            einheit(kreuz([0., 0., 1.], d))
        };
        let u = mul(n, w * 0.5);
        let v = mul(kreuz(d, n), h * 0.5);
        if !rund {
            let mut pts = [[0.; 3]; 8];
            for (j, (x, y)) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                .into_iter()
                .enumerate()
            {
                let p = add(mul(u, x), mul(v, y));
                pts[j] = add(a, p);
                pts[4 + j] = add(b, p);
            }
            self.prism(pts, c, id);
        } else {
            for j in 0..10 {
                let rad = |i: usize| {
                    let (s, k) = (i as f32 * std::f32::consts::TAU / 10.).sin_cos();
                    add(mul(u, s), mul(v, k))
                };
                let r = rad(j);
                let q = rad(j + 1);
                self.quad([add(a, r), add(a, q), add(b, q), add(b, r)], c, id);
                self.tri([a, add(a, q), add(a, r)], c, id);
                self.tri([b, add(b, r), add(b, q)], c, id);
            }
        }
    }
    pub(super) fn detail(&mut self, d: &Detail, stil: &Ausbau, id: usize) {
        let holz = d.art == "Holzgeländer";
        self.material = match d.art.as_str() {
            "Holzgeländer" => Material::Holz,
            "Stab" | "Rohr" | "Handlauf" | "Geländer" | "Glasgeländer" => Material::Metall,
            "Platte" => Material::Stein,
            _ => Material::Putz,
        };
        let c = if !d.farbe.is_empty() {
            ton(&d.farbe, [197, 198, 181])
        } else {
            match self.material {
                Material::Holz => ton(&stil.holz, [130, 91, 66]),
                Material::Metall => ton(&stil.metall, [67, 73, 71]),
                _ => ton(&stil.putz, [224, 220, 207]),
            }
        };
        for delta in d.kopien() {
            if self.dreiecke.len() > 350000 {
                return;
            }
            let p: Vec<_> = d.punkte.iter().map(|p| add(ort(*p), ort(delta))).collect();
            let h = d.hoehe as f32;
            let w = d.breite as f32;
            let hoch = |p: V, dz: f32| add(p, [0., 0., dz]);
            match d.art.as_str() {
                "Quader" => {
                    let (a, b) = (p[0], p[1]);
                    self.prism(
                        std::array::from_fn(|i| {
                            [
                                if matches!(i, 1 | 2 | 5 | 6) {
                                    b[0]
                                } else {
                                    a[0]
                                },
                                if i & 2 != 0 { b[1] } else { a[1] },
                                if i > 3 { b[2] } else { a[2] },
                            ]
                        }),
                        c,
                        id,
                    );
                }
                "Fläche" => {
                    for j in 2..p.len() {
                        self.tri([p[0], p[j - 1], p[j]], c, id);
                    }
                }
                "Platte" => {
                    let start = self.dreiecke.len();
                    self.koerper(p, d.hoehe, c, c);
                    for obj in &mut self.dreiecke[start..] {
                        obj.id = id;
                    }
                }
                _ => {
                    for pair in p.windows(2) {
                        if self.dreiecke.len() > 350000 {
                            return;
                        }
                        let (a, b) = (pair[0], pair[1]);
                        let dist = len(minus(a, b));
                        if dist < 0.000001 {
                            continue;
                        }
                        match d.art.as_str() {
                            "Stab" | "Rohr" => self.stab(
                                a,
                                b,
                                w,
                                if h > 0. { h } else { w },
                                c,
                                id,
                                d.art == "Rohr",
                            ),
                            "Brüstung" => {
                                self.stab(hoch(a, h / 2.), hoch(b, h / 2.), w, h, c, id, false)
                            }
                            _ => {
                                let schritt = if d.abstand > 0. {
                                    d.abstand as f32
                                } else if holz {
                                    w * 1.35
                                } else {
                                    h * 0.125
                                };
                                let anzahl = (dist / schritt).ceil().clamp(1., 160.) as usize;
                                let pfosten = (dist / (1.32 * h)).ceil().clamp(1., 80.) as usize;
                                let position = |j, n| add(a, mul(minus(b, a), j as f32 / n as f32));
                                let g = if holz {
                                    w.min(h * 0.065)
                                } else {
                                    w.max(h * 0.031)
                                };
                                self.stab(hoch(a, h), hoch(b, h), g * 1.6, g, c, id, false);
                                for j in 0..=pfosten {
                                    let p = position(j, pfosten);
                                    self.stab(p, hoch(p, h), g * 1.18, g * 1.18, c, id, false);
                                }
                                if d.art == "Handlauf" {
                                    continue;
                                }
                                self.stab(
                                    hoch(a, h * 0.12),
                                    hoch(b, h * 0.12),
                                    g,
                                    g * 0.71,
                                    c,
                                    id,
                                    false,
                                );
                                if d.art == "Glasgeländer" {
                                    self.material = Material::Glas;
                                    self.quad(
                                        [
                                            hoch(a, h * 0.12),
                                            hoch(b, h * 0.12),
                                            hoch(b, h),
                                            hoch(a, h),
                                        ],
                                        ton(&stil.glas, [145, 170, 178]),
                                        id,
                                    );
                                    self.material = Material::Metall;
                                } else {
                                    for j in 1..anzahl {
                                        let p = position(j, anzahl);
                                        self.stab(
                                            hoch(p, h * 0.095),
                                            hoch(p, h * 0.98),
                                            if holz { w * 0.35 } else { w },
                                            w,
                                            c,
                                            id,
                                            false,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn oeffnung(
        &mut self,
        pt: &impl Fn(f64, f64, f64) -> V,
        x: f64,
        u: f64,
        s: f64,
        top: f64,
        t: f64,
        typ: &str,
        k: &Gruppe,
        stil: &Ausbau,
        id: usize,
        wahl: bool,
    ) {
        let art = if k.art.is_empty() {
            typ
        } else {
            k.art.as_str()
        };
        if art == "Öffnung" || art == "Offen" {
            return;
        }
        let glas = matches!(art, "Glas" | "Fenster");
        let tor = matches!(art, "Tor" | "Lamellen");
        let w = u - x;
        let h = top - s;
        let rand = (w.min(h) * 0.051).max(0.00001);
        let dicke = rand * 0.9;
        let rahmen = if wahl {
            TEAL
        } else {
            ton(
                if k.rahmen.is_empty() {
                    &stil.rahmen
                } else {
                    &k.rahmen
                },
                [94, 85, 76],
            )
        };
        let feld = if wahl {
            TEAL
        } else if !k.farbe.is_empty() {
            ton(&k.farbe, [208, 199, 181])
        } else if glas {
            ton(&stil.glas, [79, 114, 133])
        } else if tor {
            ton(&stil.metall, [147, 150, 147])
        } else {
            ton(&stil.holz, [152, 106, 76])
        };
        let block = |a: f64, b: f64, m: f64, n: f64, f: f64, g: f64| {
            [
                pt(a, m, f),
                pt(b, m, f),
                pt(b, n, f),
                pt(a, n, f),
                pt(a, m, g),
                pt(b, m, g),
                pt(b, n, g),
                pt(a, n, g),
            ]
        };
        self.material = if glas || tor {
            Material::Metall
        } else {
            Material::Holz
        };
        self.prism(block(x, x + rand, -dicke, dicke, s, top), rahmen, id);
        self.prism(block(u - rand, u, -dicke, dicke, s, top), rahmen, id);
        self.prism(
            block(x + rand, u - rand, -dicke, dicke, s, s + rand),
            rahmen,
            id,
        );
        self.prism(
            block(x + rand, u - rand, -dicke, dicke, top - rand, top),
            rahmen,
            id,
        );
        if glas {
            self.material = Material::Glas;
            self.quad(
                [
                    pt(x + rand, 0., s + rand),
                    pt(u - rand, 0., s + rand),
                    pt(u - rand, 0., top - rand),
                    pt(x + rand, 0., top - rand),
                ],
                feld,
                id,
            );
            self.material = Material::Metall;
            let n = k.felder.unwrap_or(if w > 0.85 * h { 2 } else { 1 });
            for i in 1..n {
                let a = x + w * i as f64 / n as f64;
                self.prism(
                    block(
                        a - rand * 0.37,
                        a + rand * 0.37,
                        -dicke,
                        dicke,
                        s + rand,
                        top - rand,
                    ),
                    rahmen,
                    id,
                );
            }
            if k.oberlicht == Some(true) {
                let z = top - h * 0.23;
                self.prism(
                    block(
                        x + rand,
                        u - rand,
                        -dicke,
                        dicke,
                        z - rand * 0.35,
                        z + rand * 0.35,
                    ),
                    rahmen,
                    id,
                );
            }
            if s > 0. && typ == "Fenster" {
                self.material = Material::Stein;
                self.prism(
                    block(
                        x - rand * 0.59,
                        u + rand * 0.59,
                        -t - rand * 1.23,
                        t + rand * 1.23,
                        s - rand * 0.73,
                        s + rand * 0.06,
                    ),
                    ton(&stil.decke, [218, 214, 199]),
                    id,
                );
            }
        } else {
            self.prism(
                block(
                    x + rand,
                    u - rand,
                    -dicke * 0.48,
                    dicke * 0.48,
                    s + rand,
                    top - rand,
                ),
                feld,
                id,
            );
            if tor {
                let n = if art == "Tor" { 9 } else { 16 };
                for i in 1..n {
                    let z = s + h * i as f64 / n as f64;
                    self.prism(
                        block(
                            x + rand,
                            u - rand,
                            -dicke * 0.6,
                            dicke * 0.6,
                            z,
                            z + rand * 0.11,
                        ),
                        farbe(feld, 0.72),
                        id,
                    );
                }
            } else {
                self.material = Material::Metall;
                let z = s + h * 0.47;
                self.prism(
                    block(
                        u - rand * 4.,
                        u - rand * 1.6,
                        -dicke * 1.7,
                        dicke * 1.7,
                        z,
                        z + rand * 0.45,
                    ),
                    Color32::from_rgb(72, 73, 68),
                    id,
                );
            }
        }
        for dir in [-1., 1.] {
            let depth = dir * (t + rand * 0.34);
            if k.band == Some(true) {
                self.material = Material::Stein;
                let r = rand * 1.75;
                let c = Color32::from_rgb(245, 238, 218);
                self.prism(block(x - r, u + r, dir * t, depth, top, top + r), c, id);
                for a in [x - r, u] {
                    self.prism(block(a, a + r, dir * t, depth, s, top), c, id);
                }
            }
            if !k.laeden.is_empty() {
                self.material = Material::Holz;
                let c = ton(&k.laeden, [72, 99, 81]);
                for a in [x - w * 0.52, u + w * 0.02] {
                    self.prism(
                        block(a, a + w * 0.5, depth, depth + dir * rand * 0.65, s, top),
                        c,
                        id,
                    );
                    for j in 1..12 {
                        let z = s + h * j as f64 / 12.;
                        self.prism(
                            block(
                                a + rand * 0.65,
                                a + w * 0.5 - rand * 0.65,
                                depth + dir * rand * 0.61,
                                depth + dir * rand * 0.74,
                                z,
                                z + rand * 0.28,
                            ),
                            farbe(c, 0.78),
                            id,
                        );
                    }
                }
            }
        }
    }
}
