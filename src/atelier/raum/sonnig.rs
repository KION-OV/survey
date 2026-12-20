//! Tageslicht im Modellfenster, in Astras Kontrollbildern und beim Bildexport.
//! Getrennte Tiefenpuffer für Kamera und Sonne. Alles bleibt auch ohne GPU bedienbar.
use super::*;

struct Kamera {
    x: V,
    y: V,
    z: V,
    skala: f32,
    mitte: V,
}
impl Kamera {
    fn neu(sin: f32, cos: f32, e: f32, b: f32) -> Self {
        Self {
            x: [cos, -sin, 0.],
            y: [e * sin, e * cos, -b],
            z: [b * sin, b * cos, e],
            skala: 1.,
            mitte: [0.; 3],
        }
    }
    fn proj(&self, v: V) -> V {
        [
            dot(self.x, v) * self.skala + self.mitte[0],
            dot(self.y, v) * self.skala + self.mitte[1],
            dot(self.z, v) * self.skala,
        ]
    }
    fn welt(&self, i: f32, j: f32, t: f32, linse: Option<perspektive::Perspektive>) -> V {
        let x = i + 0.5 - self.mitte[0];
        let y = j + 0.5 - self.mitte[1];
        let p = [x / self.skala, y / self.skala, t / self.skala];
        let [a, b, c] = linse.map_or(p, |l| l.raum(p));
        std::array::from_fn(|k| self.x[k] * a + self.y[k] * b + self.z[k] * c)
    }
}
fn füllen(mut male: impl FnMut(usize, f32), [a, b, c]: [V; 3], w: usize, h: usize) {
    let d = minus(b, a);
    let e = minus(c, a);
    let det = d[0] * e[1] - e[0] * d[1];
    if det.abs() < 1e-7 {
        return;
    }
    let links = a[0].min(b[0]).min(c[0]).floor().max(0.) as usize;
    let rechts = (a[0].max(b[0]).max(c[0]).ceil().max(0.) as usize).min(w);
    let unten = a[1].min(b[1]).min(c[1]).floor().max(0.) as usize;
    let oben = (a[1].max(b[1]).max(c[1]).ceil().max(0.) as usize).min(h);
    if links >= rechts {
        return;
    }
    let du = e[1] / det;
    let dv = -d[1] / det;
    let dx = links as f32 + 0.5 - a[0];
    for y in unten..oben {
        let dy = y as f32 + 0.5 - a[1];
        let u0 = (dx * e[1] - dy * e[0]) / det;
        let v0 = (dy * d[0] - dx * d[1]) / det;
        for i in links..rechts {
            let x = (i - links) as f32;
            let u = u0 + x * du;
            let v = v0 + x * dv;
            if u >= -0.00001 && v >= -0.00001 && u + v <= 1.00001 {
                male(y * w + i, a[2] + d[2] * u + e[2] * v);
            }
        }
    }
}
struct Sonnenkarte {
    kamera: Kamera,
    n: usize,
    d: Vec<f32>,
    direkt: bool,
}
impl Sonnenkarte {
    fn neu(s: &Szene, n: usize) -> Self {
        let direkt = s.sonne.as_ref().is_none_or(|v| v.direkt());
        let (az, hoehe) = s
            .sonne
            .as_ref()
            .map_or((s.sin.atan2(s.cos) - 0.925, 0.847f32), |v| {
                let [x, y, _] = v.strahl;
                (x.atan2(y) as f32, v.hoehe_grad.to_radians() as f32)
            });
        let (sin, cos) = az.sin_cos();
        let (e, b) = hoehe.sin_cos();
        let mut kamera = Kamera::neu(sin, cos, e, b);
        if !direkt {
            return Self {
                kamera,
                n,
                d: vec![],
                direkt,
            };
        }
        let mut r = Rect::NOTHING;
        for t in &s.dreiecke {
            if s.freistellen
                && (relief::umgebung::BODEN..relief::umgebung::BODEN + 1024).contains(&t.id)
            {
                continue;
            }
            for p in t.welt {
                let [x, y, _] = kamera.proj(p);
                r.extend_with(pos2(x, y));
            }
        }
        if s.freistellen && r.is_positive() {
            r = r.expand(r.width().max(r.height()) * 0.4);
        }
        let skala = (n as f32 - 36.) / r.width().max(r.height()).max(0.001);
        kamera.skala = skala;
        kamera.mitte = [
            n as f32 * 0.5 - r.center().x * skala,
            n as f32 * 0.5 - r.center().y * skala,
            0.,
        ];
        let mut d = vec![f32::NEG_INFINITY; n * n];
        for t in &s.dreiecke {
            if s.sonne.is_some()
                && (DETAIL..relief::umgebung::BODEN).contains(&t.id)
                && matches!(t.material, Material::Glas)
            {
                continue;
            }
            füllen(
                |i, z| d[i] = d[i].max(z),
                t.welt.map(|p| kamera.proj(p)),
                n,
                n,
            );
        }
        Self {
            kamera,
            n,
            d,
            direkt,
        }
    }
    fn schatten(&self, p: V, empfaenger: V, raster: bool) -> f32 {
        if !self.direkt || empfaenger[2] < 0.001 {
            return 0.;
        }
        let [x, y, z] = self.kamera.proj(p);
        if x < 4. || y < 4. || x > self.n as f32 - 5. || y > self.n as f32 - 5. {
            return 1.;
        }
        // Tiefe auf der tatsächlichen Ebene des Empfängers am jeweiligen
        // Texelzentrum. Auch flache Dächer verschatten sich so nicht selbst.
        let dz_u = -empfaenger[0] / empfaenger[2];
        let dz_v = -empfaenger[1] / empfaenger[2];
        // An der Grenze zweier geneigter Rasterzellen wird die Tangentialebene
        // unzuverlässig. Kleine Differenzen im Filterkern nur bei der
        // Darstellung des DGM/DOM abfedern. Die Strahlprüfung bleibt exakt.
        let toleranz = if raster {
            0.18 + (0.055 * self.kamera.skala).min(1.0)
        } else {
            0.18
        };
        let mut frei = 0.;
        let mut sum = 0.;
        let radius = if self.d[y as usize * self.n + x as usize] - z > 18. {
            2.35
        } else {
            1.46
        };
        let off = radius as i32 + 1;
        for j in -off..=off {
            for i in -off..=off {
                let u = x as i32 + i;
                let v = y as i32 + j;
                let dx = u as f32 + 0.5 - x;
                let dy = v as f32 + 0.5 - y;
                let f = (radius * radius + 0.25 - dx * dx - dy * dy).max(0.);
                if f == 0. {
                    continue;
                }
                let h = self.d[v as usize * self.n + u as usize];
                sum += f;
                if h <= z + dz_u * dx + dz_v * dy + toleranz {
                    frei += f;
                }
            }
        }
        if sum <= 0. {
            1.
        } else {
            frei / sum
        }
    }
}
struct Licht {
    normal: V,
    sonne: V,
    oben: f32,
    seite: f32,
    richtung: V,
    first: V,
}
fn einheit(v: V) -> V {
    let l = dot(v, v).sqrt().max(1e-9);
    v.map(|d| d / l)
}
fn abschattung(
    tiefe: &[f32],
    w: usize,
    i: usize,
    p: V,
    z: f32,
    striche: &[(isize, isize, f32)],
) -> f32 {
    let mut wert = 0.;
    let x = (i % w) as isize;
    for &(dx, dy, gewicht) in striche {
        let ix = dx + x;
        let k = i as isize + dy * w as isize + dx;
        if ix < 0 || ix >= w as isize || k < 0 || k as usize >= tiefe.len() {
            continue;
        }
        let dz = tiefe[k as usize] - z;
        if !(-90.0..=90.0).contains(&dz) {
            continue;
        }
        let v = [dx as f32, dy as f32, dz];
        let l2 = dot(v, v);
        let cos = (dot(p, v) - 0.33) / l2.sqrt().max(0.01);
        if cos > 0.04 {
            wert += gewicht * cos / (1. + l2 * 0.0008);
        }
    }
    (1. - wert * 0.083).max(0.56)
}
fn kanal(x: f32) -> u8 {
    (x + 0.5).clamp(0., 255.) as u8
}
fn farbton(c: Color32, f: f32, d: f32, schatten: f32) -> Color32 {
    Color32::from_rgb(
        kanal(c.r() as f32 * (f - 0.042 * schatten) + d),
        kanal(c.g() as f32 * f + d),
        kanal(c.b() as f32 * (f + 0.065 * schatten) + d),
    )
}
pub(super) fn zeichnen(
    [w, h]: [usize; 2],
    s: &Szene,
    zoom: f32,
    pan: Vec2,
    px: f32,
) -> (ColorImage, Vec<usize>) {
    let mut cam = Kamera::neu(s.sin, s.cos, s.e, s.b);
    let full = vec2(w as f32, h as f32);
    let span = s.bounds.size().max(vec2(0.001, 0.001));
    let sc =
        ((full.x - 76. * px).max(10.) / span.x).min((full.y - 108. * px).max(10.) / span.y) * zoom;
    let offset = full * 0.5 + pan * px - s.bounds.center().to_vec2() * sc;
    cam.skala = sc;
    cam.mitte = [offset.x, offset.y - 6. * px, 0.];
    let sonne = Sonnenkarte::neu(s, (w.max(h) * 3 / 2).clamp(900, 2800));
    let mut licht = Vec::with_capacity(s.dreiecke.len());
    let mut tiefe = vec![f32::NEG_INFINITY; w * h];
    let mut index = vec![NICHTS; w * h];
    let mut bild = ColorImage::new([w, h], PAPER);
    let mut min_z = f32::INFINITY;
    let auge = s.linse.map(|l| {
        let [a, b, c] = l.mitte;
        std::array::from_fn(|k| cam.x[k] * a + cam.y[k] * b + cam.z[k] * (c + l.abstand))
    });
    for (j, t) in s.dreiecke.iter().enumerate() {
        let [a, b, c] = t.welt;
        let mut n = einheit(kreuz(minus(b, a), minus(c, a)));
        if dot(n, auge.map_or(cam.z, |v| minus(v, a))) < 0. {
            n = n.map(|x| -x);
        }
        let normal = [dot(n, cam.x), dot(n, cam.y), dot(n, cam.z)];
        let k = einheit(kreuz([0., 0., 1.], n));
        licht.push(Licht {
            normal,
            sonne: [
                dot(n, sonne.kamera.x),
                dot(n, sonne.kamera.y),
                dot(n, sonne.kamera.z),
            ],
            oben: n[2],
            seite: normal[0],
            richtung: kreuz(k, n),
            first: k,
        });
        if s.freistellen && (relief::umgebung::REST..relief::umgebung::REST + 1024).contains(&t.id)
        {
            continue;
        }
        min_z = min_z.min(a[2]).min(b[2]).min(c[2]);
        füllen(
            |i, d| {
                if d > tiefe[i] {
                    tiefe[i] = d;
                    index[i] = j;
                }
            },
            t.p.map(|p| {
                [
                    p[0] * sc + cam.mitte[0],
                    p[1] * sc + cam.mitte[1],
                    p[2] * sc,
                ]
            }),
            w,
            h,
        );
    }
    let boden = s.ebene.unwrap_or(min_z);
    let mut striche = Vec::new();
    for (i, (r, g)) in [(2.4, 1.), (6.7, 1.), (15., 0.88), (31., 0.68)]
        .into_iter()
        .enumerate()
    {
        for n in 0..6 {
            let (sin, cos) = (std::f32::consts::TAU * n as f32 / 6. + i as f32 * 0.437).sin_cos();
            striche.push(((r * cos).round() as isize, (r * sin).round() as isize, g));
        }
    }
    let richtung = [0., -s.b, s.e];
    let bodenlicht = [sonne.kamera.x[2], sonne.kamera.y[2], sonne.kamera.z[2]];
    let einheit = span.x.max(span.y).max(0.1);
    let mut seed = 0x1432dde1_u32;
    for (i, c) in bild.pixels.iter_mut().enumerate() {
        let x = (i % w) as f32;
        let y = (i / w) as f32;
        let j = index[i];
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = (seed >> 16) as f32 / 65536. - 0.5;
        if j == NICHTS {
            if s.e == 0. && s.linse.is_none() {
                *c = Color32::from_rgb(247, 249, 250);
                continue;
            }
            let dy = y + 0.5 - cam.mitte[1];
            let z = if let Some(linse) = s.linse {
                if let Some(t) = linse.boden(dy / sc, boden, s.e, s.b) {
                    t * sc
                } else {
                    let u = (-(dy / sc / linse.abstand * s.b + s.e) * 2.).clamp(0., 1.);
                    *c = Color32::from_rgb(
                        kanal(221. - 37. * u + noise),
                        kanal(230. - 17. * u + noise),
                        kanal(238. - 7. * u + noise),
                    );
                    continue;
                }
            } else {
                (boden * sc + s.b * dy) / s.e.max(0.03)
            };
            let world = cam.welt(x, y, z, s.linse);
            let direct = sonne.schatten(world, bodenlicht, false);
            let ao = abschattung(&tiefe, w, i, richtung, z, &striche);
            let v = 1. - y / h as f32;
            let haze = (v.powi(3) * 0.46).max(
                s.linse
                    .map_or(0., |l| (-z / (sc * l.abstand)).clamp(0., 1.).powi(3)),
            );
            let f = (0.82 + 0.18 * direct + v * 0.029) * ao;
            let c0 = s.gelände;
            let canal =
                |val: u8, t: f32| kanal((val as f32 * (1. - haze) + t * haze) * f + noise * 1.6);
            *c = Color32::from_rgb(
                canal(c0.r(), 221.),
                canal(c0.g(), 230.),
                canal(c0.b(), 238.),
            );
            continue;
        }
        let t = &s.dreiecke[j];
        let l = &licht[j];
        index[i] = t.id;
        let z = tiefe[i];
        let pos = cam.welt(x, y, z, s.linse);
        let umfeld = (relief::umgebung::BODEN..relief::umgebung::BODEN + 1024).contains(&t.id);
        let gelaende = t.id == relief::umgebung::BODEN;
        let sh = sonne.schatten(
            pos,
            l.sonne,
            gelaende || (umfeld && t.material == Material::Dach),
        );
        let ao = abschattung(&tiefe, w, i, l.normal, z, &striche);
        let u = l.oben;
        let direct = l.sonne[2].max(0.) * sh;
        let ambient = 0.768 + 0.104 * u - 0.052 * l.seite;
        let mut f = (ambient + 0.321 * direct.sqrt()) * ao;
        let mut d = noise * 2.7;
        let q = t.roh;
        match t.material {
            Material::Glas => {
                let sky =
                    (0.5 + 0.5 * ((pos[2] - boden) / einheit * 28. + l.seite * 0.8).sin()).powi(2);
                f = (0.73 + 0.17 * u + 0.1 * direct + 0.24 * sky + 0.19 * l.seite.abs()) * ao;
                d += 8. + 11. * sky;
            }
            Material::Holz => {
                d += ((pos[0] + pos[1]) * 1600. / einheit).sin() * 2.2;
            }
            Material::Dach if !umfeld && l.oben > 0.2 && l.oben < 0.999 => {
                let k = (dot(pos, l.richtung) / einheit * 58.).rem_euclid(1.);
                let u = dot(pos, l.first) / einheit * 86.;
                f *= 0.996 + 0.032 * (u * std::f32::consts::TAU).cos()
                    - 0.088 * (1. - k * 5.).max(0.);
            }
            Material::Metall => {
                d += direct * 4.;
            }
            _ => {}
        }
        if s.sonne.is_some() {
            // Mehr Kontrast für den Verlauf der Schattengrenze.
            if gelaende {
                // Den Charakter eines Geländemodells beibehalten, ohne dass
                // jede kleine Neigungsänderung die Silhouette unterbricht.
                let flach = (u.clamp(0., 1.) * 2. - 1.).max(0.);
                f = (0.855 + 0.044 * u + 0.090 * direct.sqrt()) * (ao + (1. - ao) * 0.45 * flach);
            }
            f *= if !sonne.direkt {
                0.79
            } else {
                0.83 + 0.24 * sh
            };
        }
        *c = farbton(q, f, d, 0.60 - direct);
    }
    (bild, index)
}
