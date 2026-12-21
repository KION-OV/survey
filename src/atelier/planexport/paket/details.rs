use super::*;
use crate::atelier::ausbau::Detail;
type V = [f64; 3];

fn xy(p: V) -> Punkt {
    [p[0], p[1]]
}
/// Die freie Dachplatte von PLAN verwendet eine Firstlage entlang (-sin a, cos a).
/// Überbestimmte Ecken prüfen. Eine verwundene Fläche bleibt als solche offen.
fn dach(q: &[V]) -> R<(f64, [f64; 3])> {
    let [x, y, z] = q[0];
    let mut beste = 0.;
    let mut grad = None;
    for (p, r) in q[1..].windows(2).map(|p| (p[0], p[1])) {
        let det = (p[0] - x) * (r[1] - y) - (p[1] - y) * (r[0] - x);
        if det.abs() > beste {
            beste = det.abs();
            grad = Some([
                ((p[2] - z) * (r[1] - y) - (r[2] - z) * (p[1] - y)) / det,
                ((p[0] - x) * (r[2] - z) - (r[0] - x) * (p[2] - z)) / det,
            ]);
        }
    }
    let [dx, dy] = grad.ok_or("Keine eindeutige Dachneigung.")?;
    if q.iter()
        .any(|p| (p[2] - z - (p[0] - x) * dx - (p[1] - y) * dy).abs() > 1e-5)
    {
        return Err("Die Platte ist verwunden.".into());
    }
    let traufe = q.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    Ok((
        traufe,
        [
            dx.hypot(dy).atan().to_degrees(),
            (-dx).atan2(dy).to_degrees(),
            1.,
        ],
    ))
}

impl Zeichnung {
    fn blech(&mut self, name: &str, q: &[V], h: f64) -> R<Vec<String>> {
        let r = q.iter().copied().map(xy).collect::<Vec<_>>();
        let z = q[0][2];
        if q.iter().all(|p| (p[2] - z).abs() < EPS) {
            return Ok(vec![self.prisma(name, &r, &[], z - h, h, [0.; 2])?]);
        }
        if let Ok((traufe, form)) = dach(q) {
            return Ok(vec![self.flaeche(name, &r, traufe, h, Some(form), &[])?]);
        }
        // Gleiche triangulierte Oberseite wie die Darstellung. Keine Mittelhöhe.
        if q.len() == 4 && ring_ok(&r) {
            let xyz = [[q[0], q[1], q[2]], [q[0], q[2], q[3]]];
            let teile = xyz.map(|v| v.map(xy));
            if (teile.iter().map(|r| flaeche(r).abs()).sum::<f64>() - flaeche(&r).abs()).abs() > EPS
            {
                return Err("Der Diagonalschnitt führt aus der Platte.".into());
            }
            let mut ids = Vec::new();
            for (p, r) in xyz.iter().zip(teile) {
                let (z, f) = dach(p)?;
                ids.push(self.flaeche(name, &r, z, h, Some(f), &[])?);
            }
            return Ok(ids);
        }
        Err("Die Platte hat keinen eindeutigen ebenen Verlauf.".into())
    }
    fn stab(&mut self, name: &str, a: V, b: V, d: f64, h: f64, rund: bool) -> R<String> {
        let l = dist(xy(a), xy(b));
        let g = h.max(EPS) * 0.5;
        let r = d * 0.5;
        let ring = |center: Punkt| -> Vec<Punkt> {
            (0..12)
                .map(|i| {
                    let (s, c) = (std::f64::consts::TAU * i as f64 / 12.).sin_cos();
                    [center[0] + c * r, center[1] + s * r]
                })
                .collect()
        };
        if l < EPS {
            let v = if rund {
                ring(xy(a))
            } else {
                rechteck([a[0] - r, a[1] - g], [a[0] + r, a[1] + g]).to_vec()
            };
            return self.prisma(name, &v, &[], a[2].min(b[2]), (a[2] - b[2]).abs(), [0.; 2]);
        }
        if (b[2] - a[2]).abs() < EPS && rund {
            let c = mix(xy(a), xy(b), 0.5);
            return self.koerper(
                name,
                &ring(c),
                &[],
                a[2] - r,
                json!({"operation":"sweep","offset":0.}),
                Some([xy(a), xy(b)]),
            );
        }
        let dz = b[2] - a[2];
        let h = g * (l.hypot(dz) / l);
        // Bei fast senkrechten Streben ist die horizontale Schnittfläche stabiler.
        if dz.abs() > 2. * l {
            let (a, b) = if dz > 0. { (a, b) } else { (b, a) };
            let v = if rund {
                ring(xy(a))
            } else {
                rechteck([a[0] - r, a[1] - g], [a[0] + r, a[1] + g]).to_vec()
            };
            return self.prisma(name, &v, &[], a[2], b[2] - a[2], [b[0] - a[0], b[1] - a[1]]);
        }
        self.vertikal(
            name,
            xy(a),
            xy(b),
            d,
            a[2],
            &[[0., -h], [l, dz - h], [l, dz + h], [0., h]],
            &[],
        )
    }
    fn gelaender(&mut self, name: &str, a: V, b: V, d: &Detail) -> R<String> {
        let h = d.hoehe;
        let w = d.breite;
        let l = dist(xy(a), xy(b));
        let dz = b[2] - a[2];
        if l < EPS {
            return Err("Geländer läuft senkrecht.".into());
        }
        let mut loecher = Vec::new();
        if !matches!(d.art.as_str(), "Glasgeländer" | "Brüstung") {
            let raster = if d.abstand > 0. {
                d.abstand
            } else if d.art == "Holzgeländer" {
                w * 1.35
            } else {
                h * 0.125
            };
            let n = (l.hypot(dz) / raster).ceil().clamp(1., 160.) as usize;
            for k in 0..n {
                let x = l * k as f64 / n as f64 + w * 0.5;
                let y = l * (k + 1) as f64 / n as f64 - w * 0.5;
                if y - x < EPS || 2. * w > h - EPS {
                    continue;
                }
                let u = dz * x / l;
                let v = dz * y / l;
                loecher.push(vec![[x, u + w], [y, v + w], [y, v + h - w], [x, u + h - w]]);
            }
        }
        self.vertikal(
            name,
            xy(a),
            xy(b),
            w,
            a[2],
            &[[0., 0.], [l, dz], [l, dz + h], [0., h]],
            &loecher,
        )
    }
    fn detail(&mut self, name: &str, d: &Detail, q: &[V]) -> R<Vec<String>> {
        if q.len() < 2 {
            return Err("Detail ohne ausreichende Stützpunkte.".into());
        }
        let (a, b) = (q[0], q[1]);
        let mut ids = Vec::new();
        match d.art.as_str() {
            "Platte" => return self.blech(name, q, d.hoehe),
            "Quader" => {
                ids.push(self.prisma(
                    name,
                    &rechteck(xy(a), xy(b)),
                    &[],
                    a[2].min(b[2]),
                    (a[2] - b[2]).abs(),
                    [0.; 2],
                )?);
            }
            "Fläche" => {
                // Offene Bekleidung ohne nachgewiesene Dicke. In PLAN als unabhängige
                // Kontur in der Ebene oder als Referenzfläche im räumlichen Netz.
                let r = q.iter().copied().map(xy).collect::<Vec<_>>();
                let id = format!("survey-offen-{}", self.profile.len() + 1);
                if ring_ok(&r) && q.iter().all(|p| (p[2] - a[2]).abs() < EPS) {
                    self.profil(&id, name, &r, &[], true, a[2])?;
                    ids.push(id);
                }
                for j in 2..q.len() {
                    self.offene_flaechen.push([q[0], q[j - 1], q[j]]);
                }
            }
            _ => {
                for paar in q.windows(2) {
                    let (a, b) = (paar[0], paar[1]);
                    if dist(xy(a), xy(b)) < EPS && (a[2] - b[2]).abs() < EPS {
                        continue;
                    }
                    ids.push(match d.art.as_str() {
                        "Rohr" | "Stab" => self.stab(
                            name,
                            a,
                            b,
                            d.breite,
                            if d.hoehe > 0. { d.hoehe } else { d.breite },
                            d.art == "Rohr",
                        )?,
                        "Handlauf" => self.stab(
                            name,
                            [a[0], a[1], a[2] + d.hoehe],
                            [b[0], b[1], b[2] + d.hoehe],
                            d.breite,
                            d.breite,
                            false,
                        )?,
                        _ => self.gelaender(name, a, b, d)?,
                    });
                }
            }
        }
        Ok(ids)
    }
    pub(super) fn details(&mut self, m: &Modell) -> R<()> {
        for (i, t) in m.treppen.iter().enumerate() {
            let z = m.ebenen[t.ebene].z.ok_or("Fußpunkt der Treppe fehlt.")? + m.dz(&t.staffel);
            let f = m.ebenen[t.ebene + 1]
                .z
                .ok_or("Austritt der Treppe fehlt.")?
                + m.dz(&t.staffel);
            let st = (f - z) / t.steigungen as f64;
            let ids = t
                .stufen()
                .into_iter()
                .enumerate()
                .map(|(k, r)| {
                    self.prisma(
                        &format!("Treppe {} · Stufe {}", i + 1, k + 1),
                        &r,
                        &[],
                        z + st * k as f64,
                        st,
                        [0.; 2],
                    )
                })
                .collect::<R<Vec<_>>>()?;
            self.zuordnung
                .push(json!({"art":"Treppe","nr":i,"plan":ids,"quelle":t}));
        }
        for (i, d) in m.ausbau.iter().flat_map(|v| &v.details).enumerate() {
            if d.verdeckt {
                continue;
            }
            let lage = m.detail_lage(d);
            for (j, delta) in lage.kopien().enumerate() {
                let p = lage
                    .punkte
                    .iter()
                    .map(|q| std::array::from_fn(|i| q[i] + delta[i]))
                    .collect::<Vec<_>>();
                let name = format!("{}.{} · {} · {}", i + 1, j + 1, d.art, d.name);
                let ids = self
                    .detail(&name, d, &p)
                    .map_err(|e| format!("{name} · {e}"))?;
                self.details.push(
                    json!({"index":i,"kopie":j,"name":d.name,"art":d.art,"dach":d.dach,"punkte":p,
                    "plan":ids,"quelle":d.quelle,"zustand":d.sonnenschutz}),
                );
            }
        }
        Ok(())
    }
}
