//! Platten, Dächer und Wandköpfe nach PLAN, baukoerper/geometrie.rs.
use super::*;
#[derive(Deserialize)]
pub(super) struct Koerper {
    id: String,
    label: String,
    kind: String,
    level: Option<String>,
    z: f64,
    depth: f64,
    ring: Vec<P>,
    #[serde(default)]
    cuts: Vec<Loch>,
    pitch: f64,
    angle: f64,
    ridge: f64,
    clear: f64,
    wall: f64,
}
#[derive(Deserialize)]
struct Loch {
    lo: P,
    hi: P,
}
#[derive(Clone, Copy)]
struct First {
    n: XY,
    linie: f64,
    anstieg: f64,
    hoch: f64,
}
fn dot(a: XY, b: XY) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
impl First {
    fn neu(v: &Koerper) -> R<Self> {
        if v.ring.len() < 3
            || !(0. ..=1.).contains(&v.ridge)
            || v.pitch.abs() >= 90.
            || v.depth <= 0.
        {
            return Err("Dachbezug oder Neigung ungültig.".into());
        }
        let (s, c) = v.angle.to_radians().sin_cos();
        let n = [-s, c];
        let (mut unten, mut oben) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in &v.ring {
            let a = dot(p.xy(), n);
            unten = unten.min(a);
            oben = oben.max(a)
        }
        let linie = unten + (oben - unten) * v.ridge;
        let anstieg = v.pitch.to_radians().tan();
        Ok(Self {
            n,
            linie,
            anstieg,
            hoch: anstieg * (linie - unten).max(oben - linie),
        })
    }
    fn quer(self, p: XY) -> f64 {
        dot(p, self.n) - self.linie
    }
    fn hoehe(self, p: XY) -> f64 {
        self.hoch - self.anstieg * self.quer(p).abs()
    }
    // Durch den First laufende Dreiecke beidseitig zerschneiden. Eine
    // Interpolation nur an den drei alten Eckpunkten würde den First abflachen.
    fn knicken(self, o: &mut Objekt) {
        for (tri, farbe) in std::mem::take(&mut o.dreiecke) {
            let h = tri.map(|[x, y, _]| self.quer([x, y]));
            let heben = |[x, y, z]: Punkt| [x, y, z + self.hoehe([x, y])];
            if !h.iter().any(|d| *d < 0.) || !h.iter().any(|d| *d > 0.) {
                dreieck(o, tri.map(heben), farbe);
                continue;
            }
            for seite in [-1., 1.] {
                let mut v = Vec::with_capacity(4);
                for i in 0..3 {
                    let j = (i + 1) % 3;
                    if h[i] * seite >= 0. {
                        v.push(heben(tri[i]))
                    }
                    if h[i] * h[j] < 0. {
                        let t = h[i] / (h[i] - h[j]);
                        v.push(heben(std::array::from_fn(|k| {
                            tri[i][k] + t * (tri[j][k] - tri[i][k])
                        })))
                    }
                }
                for i in 2..v.len() {
                    dreieck(o, [v[0], v[i - 1], v[i]], farbe)
                }
            }
        }
    }
}
impl Koerper {
    fn lage(&self, slots: &BTreeMap<String, String>, z: &[f64]) -> R<(usize, f64)> {
        match &self.level {
            Some(key) => {
                let i = (0..z.len())
                    .find(|i| slots.get(&format!("storey/{i}")) == Some(key))
                    .ok_or("Das Bezugsgeschoss fehlt.")?;
                Ok((i, z[i] + self.z))
            }
            None => Ok((0, self.z)),
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct EbeneOben {
    first: First,
    seite: f64,
    z: f64,
}
impl EbeneOben {
    pub(super) fn hoehe(self, p: XY, v: XY, neigung: f64) -> f64 {
        let d = -self.seite * self.first.anstieg;
        (self.z + self.first.hoch + d * self.first.quer(p))
            / (1. - neigung * d * dot(self.first.n, v))
    }
}
pub(super) fn wandkopf(
    k: &Kopf,
    koerper: &[Koerper],
    slots: &BTreeMap<String, String>,
    z: &[f64],
    w: &Wand,
) -> R<EbeneOben> {
    let d = koerper
        .iter()
        .find(|r| r.kind == "roof" && r.id == k.roof)
        .ok_or("Die gebundene Dachfläche fehlt.")?;
    let first = First::neu(d)?;
    if !d.cuts.is_empty()
        || !(0. ..=2.).contains(&k.gap)
        || (first.anstieg * w.neigung).abs() >= 0.95
    {
        return Err("Der Wandkopf ist nicht eindeutig.".into());
    }
    let dx = w.b[0] - w.a[0];
    let dy = w.b[1] - w.a[1];
    let b = w.bogen / dx.hypot(dy);
    let mitte = [w.a[0] + dx / 2. - b * dy, w.a[1] + dy / 2. + b * dx];
    let seite = first.quer(mitte).signum();
    let hoehe = d.lage(slots, z)?.1 - w.z - d.depth / d.pitch.to_radians().cos() - k.gap;
    Ok(EbeneOben {
        first,
        seite,
        z: hoehe,
    })
}
fn keller(o: &mut Objekt, v: &Koerper, ring: &[XY], z: f64) -> R<()> {
    if v.wall <= 0. || v.clear <= 0. {
        return Err("Die Kellerwandmaße fehlen.".into());
    }
    let len = ring.len();
    let a = (0..len)
        .map(|i| {
            let [x, y] = ring[i];
            let [u, w] = ring[(i + 1) % len];
            x * w - u * y
        })
        .sum::<f64>();
    let norm = |i: usize| {
        let [x, y] = ring[i];
        let [u, w] = ring[(i + 1) % len];
        let f = a.signum() / (x - u).hypot(y - w);
        [(y - w) * f, (u - x) * f]
    };
    let mut innen = vec![];
    for (i, p) in ring.iter().enumerate() {
        let n = norm((i + len - 1) % len);
        let m = norm(i);
        let k = v.wall / (1. + dot(n, m));
        if !k.is_finite() || k > v.wall * 1000. {
            return Err("Ungültige Ecke der Kellerwand.".into());
        }
        innen.push([p[0] + k * (n[0] + m[0]), p[1] + k * (n[1] + m[1])])
    }
    for i in 0..len {
        let j = (i + 1) % len;
        let seitlich = |[x, y]: XY, [u, w]: XY| {
            [
                [x, y, z],
                [u, w, z],
                [u, w, z + v.clear],
                [x, y, z + v.clear],
            ]
        };
        let a = seitlich(ring[i], ring[j]);
        let b = seitlich(innen[i], innen[j]);
        flaeche(o, a, [128, 150, 159]);
        flaeche(o, [b[1], b[0], b[3], b[2]], [185, 194, 191]);
        flaeche(o, [a[3], a[2], b[2], b[3]], [215, 219, 210]);
    }
    Ok(())
}
pub(super) fn einsetzen(
    g: &mut Gebaeude,
    koerper: &[Koerper],
    slots: &BTreeMap<String, String>,
    z: &[f64],
) -> R<()> {
    for v in koerper {
        let id = format!("volumes/{}", v.id);
        let mut o = Objekt::neu(Kennung {
            layer: if v.kind == "roof" {
                "Dach"
            } else {
                "Baukörper"
            }
            .into(),
            id: id.clone(),
            gruppe: id,
            titel: v.label.clone(),
            bezuege: vec![Bezug {
                stand: PLAN.into(),
                quelle: Quelle::Fach {
                    modul: "KIONOV.plan".into(),
                    objekt: v.id.clone(),
                },
            }],
        });
        let Ok((i, h)) = v.lage(slots, z) else {
            g.hinweise
                .push(format!("{} · Das Bezugsgeschoss ist unklar.", v.label));
            continue;
        };
        let ring = v.ring.iter().map(|p| p.xy()).collect::<Vec<_>>();
        let loecher = v
            .cuts
            .iter()
            .map(|c| vec![c.lo.xy(), [c.hi.x, c.lo.y], c.hi.xy(), [c.lo.x, c.hi.y]])
            .collect::<Vec<_>>();
        let dach = v.kind == "roof";
        let d = if dach {
            v.depth / v.pitch.to_radians().cos()
        } else {
            v.depth
        };
        let r = platte(
            &mut o,
            &ring,
            &loecher,
            h - d,
            h,
            if dach {
                [113, 150, 166]
            } else {
                [223, 221, 207]
            },
        )
        .and_then(|_| match v.kind.as_str() {
            "roof" => First::neu(v).map(|f| f.knicken(&mut o)),
            "basement" => keller(&mut o, v, &ring, h),
            "slab" => Ok(()),
            _ => Err("Unbekannte Baukörperart.".to_owned()),
        });
        if let Err(e) = r {
            g.hinweise.push(format!("{} · {e}", v.label));
            continue;
        }
        g.cad(o, i)?;
    }
    Ok(())
}
