use super::*;
type Zelle = (usize, usize);
type Ausschnitt = [f64; 4];

pub(super) fn streifen(a: Punkt, b: Punkt, d: f64) -> [Punkt; 4] {
    let l = dist(a, b);
    let dx = (a[1] - b[1]) * d / (2. * l);
    let dy = (b[0] - a[0]) * d / (2. * l);
    [
        [a[0] - dx, a[1] - dy],
        [b[0] - dx, b[1] - dy],
        [b[0] + dx, b[1] + dy],
        [a[0] + dx, a[1] + dy],
    ]
}
fn sort(v: &mut Vec<f64>) {
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < EPS);
}
fn glaetten(r: &mut Vec<Punkt>) {
    let mut i = 0;
    while i < r.len() && r.len() > 3 {
        let (a, b, c) = (r[(i + r.len() - 1) % r.len()], r[i], r[(i + 1) % r.len()]);
        if ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() < 1e-10 {
            r.remove(i);
        } else {
            i += 1;
        }
    }
}
/// Exakte Vereinigung der Öffnungsränder am Stationsraster. Gemeinsame
/// Laibungen bleiben zusammenhängend, bei Schwelle null entsteht eine Kerbe.
pub(super) fn umrisse(
    l: f64,
    h: f64,
    felder: &[Ausschnitt],
    kopf: &[(f64, f64)],
) -> R<Vec<(Vec<Punkt>, Vec<Vec<Punkt>>)>> {
    let mut x = vec![0., l];
    let mut y = vec![0., h];
    x.extend(kopf.iter().map(|(s, _)| *s));
    for &[a, b, u, v] in felder {
        x.extend([a, b]);
        y.extend([u, v]);
    }
    sort(&mut x);
    sort(&mut y);
    let (nx, ny) = (x.len() - 1, y.len() - 1);
    if nx * ny > 300000 {
        return Err("Zu viele verschiedene Kanten im einzelnen Wandprofil.".into());
    }
    let mut rand = BTreeSet::<(Zelle, Zelle)>::new();
    let mut edge = |a: Zelle, b: Zelle| {
        if !rand.remove(&(b, a)) {
            rand.insert((a, b));
        }
    };
    for i in 0..nx {
        let s = 0.5 * (x[i] + x[i + 1]);
        let aktiv: Vec<_> = felder.iter().filter(|v| s > v[0] && s < v[1]).collect();
        for j in 0..ny {
            let z = 0.5 * (y[j] + y[j + 1]);
            if aktiv.iter().any(|f| z > f[2] && z < f[3]) {
                continue;
            }
            edge((i, j), (i + 1, j));
            edge((i + 1, j), (i + 1, j + 1));
            edge((i + 1, j + 1), (i, j + 1));
            edge((i, j + 1), (i, j));
        }
    }
    let mut weiter = BTreeMap::new();
    for (a, b) in rand {
        if weiter.insert(a, b).is_some() {
            return Err(
                "Zwei Laibungen berühren sich nur in einem Punkt. Anschluss prüfen.".into(),
            );
        }
    }
    let mut aussen = Vec::new();
    let mut innen = Vec::new();
    while let Some(&start) = weiter.keys().next() {
        let mut r = vec![];
        let mut q = start;
        loop {
            let (i, j) = q;
            let z = if j == ny {
                kopf.iter()
                    .find(|(s, _)| (*s - x[i]).abs() < EPS)
                    .map_or(h, |(_, v)| *v)
            } else {
                y[j]
            };
            r.push([x[i], z]);
            q = weiter.remove(&q).ok_or("Unterbrochener Wandrand.")?;
            if q == start {
                break;
            }
        }
        glaetten(&mut r);
        if flaeche(&r) > 0. {
            aussen.push((r, vec![]))
        } else {
            innen.push(r)
        }
    }
    for loch in innen {
        let (_, loecher) = aussen
            .iter_mut()
            .find(|(r, _)| staffel::enthaelt(r, loch[0]))
            .ok_or("Öffnung außerhalb des Wandkopfs.")?;
        loecher.push(loch);
    }
    if aussen.is_empty() {
        return Err("Öffnungen belegen die ganze Wand.".into());
    }
    Ok(aussen)
}
pub(super) fn kopf(m: &Modell, w: &Wand, z: f64, h: f64, felder: &[Ausschnitt]) -> Vec<(f64, f64)> {
    if m.wandfuge(w).is_some()
        || !m.ausbau.as_ref().is_some_and(|s| {
            s.ans_dach
                .iter()
                .any(|k| *k == w.id || k == "*" && w.ebene + 1 == m.ebenen.len())
        })
    {
        return vec![];
    }
    let daecher = m.dachlagen();
    let seiten: Vec<_> = daecher
        .iter()
        .filter(|d| d.traufe > z && d.staffel == w.staffel)
        .flat_map(|d| d.seiten().into_iter().map(move |s| (d, s)))
        .collect();
    let mut xs = vec![0., w.laenge()];
    for (_, s) in &seiten {
        xs.extend(
            s.ring
                .iter()
                .zip(s.ring.iter().cycle().skip(1))
                .filter_map(|(&a, &b)| raum::fassade::schnittstation(w, a, b)),
        );
    }
    for f in felder {
        xs.extend([f[0], f[1]]);
    }
    sort(&mut xs);
    xs.into_iter()
        .map(|s| {
            let [x, y] = w.punkt(s);
            let q = raum::fassade::deckpunkt([x as f32, y as f32, (z + h) as f32], &seiten, z + h);
            let v = q[2] as f64 - z;
            (s, if (v - h).abs() < 1e-5 { h } else { v })
        })
        .collect()
}
impl Zeichnung {
    pub(super) fn waende(&mut self, m: &Modell) -> R<()> {
        for (oben, stellen) in m.fortsetzungen()? {
            for f in stellen {
                let w = &m.waende[f.wand];
                let o = &w.oeffnungen[f.loch];
                let von = m.wandfuss(w).ok_or("Wandfuß offen.")?
                    + o.bruestung.ok_or("Schwelle offen.")?;
                let bis = von + o.hoehe.ok_or("Sturz offen.")?;
                self.durchgaenge.insert(
                    o.id.clone(),
                    Portal {
                        wand: f.wand,
                        oben,
                        loch: f.loch,
                        tiefe: self.tiefe(m, w)?.max(self.tiefe(m, &m.waende[oben])?),
                        von,
                        bis,
                        ziel: vec![],
                    },
                );
            }
        }
        for (i, w) in m.waende.iter().enumerate() {
            let dicke = self.tiefe(m, w)?;
            if w.dicke.is_none() {
                self.tiefe_offen += 1;
            }
            let z = m
                .wandfuss(w)
                .ok_or_else(|| format!("{} · Wandfuß fehlt.", w.id))?;
            let h = m
                .wandhoehe(w)
                .ok_or_else(|| format!("{} · Wandhöhe fehlt.", w.id))?;
            let l = w.laenge();
            let felder =
                w.oeffnungen
                    .iter()
                    .filter(|o| o.weiter_in.is_empty())
                    .map(|o| {
                        let (s, g) = o.bruestung.zip(o.hoehe).ok_or_else(|| {
                            format!("{} · Brüstung oder Öffnungshöhe fehlt.", o.id)
                        })?;
                        if s + g > h + EPS {
                            return Err(format!("{} reicht über die Wand hinaus.", o.id));
                        }
                        Ok([o.ab, (o.ab + o.breite).min(l), s, (s + g).min(h)])
                    })
                    .collect::<R<Vec<_>>>()?;
            let ids = w
                .oeffnungen
                .iter()
                .map(|o| o.id.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let name = format!(
                "{} · {} · Z {z:+.3} · {ids}",
                w.id,
                if w.dicke.is_some() {
                    "Wand"
                } else {
                    "Dicke offen"
                }
            );
            let kopf = kopf(m, w, z, h, &felder);
            let portale = self
                .durchgaenge
                .iter()
                .filter(|(_, p)| p.wand == i || p.oben == i)
                .map(|(id, _)| id.clone())
                .collect::<Vec<_>>();
            let mut geometrie = Vec::new();
            if !portale.is_empty() {
                let mut bis_kopf = h;
                if kopf.iter().any(|(_, v)| (*v - h).abs() > EPS) {
                    // PLAN verschneidet lotrechte Prismen. Einen schrägen
                    // Wandabschluss oberhalb aller Öffnungen separat führen.
                    bis_kopf = kopf.iter().map(|&(_, v)| v).fold(h, f64::min);
                    if bis_kopf <= EPS
                        || felder.iter().any(|f| f[3] > bis_kopf + EPS)
                        || portale
                            .iter()
                            .any(|id| self.durchgaenge[id].bis > z + bis_kopf + EPS)
                    {
                        return Err(format!("{} · Öffnung und geneigter Wandkopf überlagern sich. Den Wandabschluss an der Öffnung abgleichen.",w.id));
                    }
                    for paar in kopf.windows(2) {
                        let [(u, hu), (v, hv)] = [paar[0], paar[1]];
                        if hu.max(hv) <= bis_kopf + EPS {
                            continue;
                        }
                        let mut r = vec![[u, bis_kopf], [v, bis_kopf]];
                        if hv > bis_kopf + EPS {
                            r.push([v, hv]);
                        }
                        if hu > bis_kopf + EPS {
                            r.push([u, hu]);
                        }
                        geometrie.push(self.vertikal(
                            &format!("{} · Wandkopf", w.id),
                            w.a,
                            w.b,
                            dicke,
                            z,
                            &r,
                            &[],
                        )?);
                    }
                }
                let mut ys = vec![0., bis_kopf];
                for f in &felder {
                    ys.extend([f[2], f[3]]);
                }
                sort(&mut ys);
                // Die unabhängigen anderen Öffnungen bilden die Grenzen der
                // horizontalen Streifen. Nur der Durchgang bleibt ein Werkzeug.
                for r in ys.windows(2) {
                    let (u, v) = (r[0], r[1]);
                    let mut frei = felder
                        .iter()
                        .filter(|f| f[2] < v - EPS && f[3] > u + EPS)
                        .map(|f| [f[0], f[1]])
                        .collect::<Vec<_>>();
                    frei.sort_by(|a, b| a[0].total_cmp(&b[0]));
                    let mut ab = 0.;
                    for [bis, danach] in frei.into_iter().chain([[l, l]]) {
                        if bis - ab > EPS {
                            geometrie.extend(self.geschnitten(
                                m,
                                &name,
                                &streifen(w.punkt(ab), w.punkt(bis), dicke),
                                &[],
                                z + u,
                                v - u,
                                &portale,
                            )?);
                        }
                        ab = danach;
                    }
                }
            } else if felder.is_empty() && kopf.iter().all(|(_, v)| (*v - h).abs() < EPS) {
                geometrie.push(self.prisma(
                    &name,
                    &streifen(w.a, w.b, dicke),
                    &[],
                    z,
                    h,
                    [0.; 2],
                )?);
            } else {
                let form = umrisse(l, h, &felder, &kopf).map_err(|e| format!("{} · {e}", w.id))?;
                for (a, innen) in form {
                    geometrie.push(self.vertikal(&name, w.a, w.b, dicke, z, &a, &innen)?);
                }
            }
            self.zuordnung.push(json!({"art":"Wand","id":w.id,"ebene":w.ebene,"teil":w.staffel,"achse":[w.a,w.b],"fuss":z,"hoehe":h,"kopf":kopf,
                "dicke":w.dicke,"optischeTiefe":if w.dicke.is_none(){Some(dicke)}else{None},"oeffnungen":w.oeffnungen,"plan":geometrie,"quelle":w.quelle}));
        }
        Ok(())
    }
    pub(super) fn portale(&mut self, m: &Modell) -> R<()> {
        let mut verbunden = BTreeSet::new();
        for (id, p) in std::mem::take(&mut self.durchgaenge) {
            if !(2..=16).contains(&p.ziel.len())
                || p.ziel.iter().any(|v| !verbunden.insert(v.clone()))
                || self.schnitte.len() >= 128
            {
                return Err(format!(
                    "{id} · Gemeinsame Öffnung außerhalb der PLAN-Grenzen für verknüpfte Körper."
                ));
            }
            let w = &m.waende[p.wand];
            let o = &w.oeffnungen[p.loch];
            // Nur das Rechenwerkzeug überragt die Wand beidseitig um einen
            // Millimeter, damit keine koplanare Kante im Ausschnitt verbleibt.
            let r = streifen(w.punkt(o.ab), w.punkt(o.ab + o.breite), p.tiefe + 0.002);
            let name = format!("{} · {} · {} bis {}", id, o.art, w.id, o.weiter_in);
            let tool = self.prisma(&name, &r, &[], p.von, p.bis - p.von, [0.; 2])?;
            let key = format!("survey-schnitt-{}", self.schnitte.len() + 1);
            self.schnitte.insert(key.clone(),json!({"name":kurz(&name,80),"tool":tool,"targets":p.ziel,"operation":"difference","offset":[0.,0.,0.]}));
            self.zuordnung.push(json!({"art":"Durchgang","id":id,"kontur":r,"unten":p.von,"oben":p.bis,"werkzeug":tool,
                "ziele":p.ziel,"plan":key,"ueberstandJeSeiteM":0.001,"anschluss":"Plattenrand und Wandaufbau örtlich prüfen."}));
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bruestung_und_tuerfluegel_haben_eine_gemeinsame_kontur() {
        let v = umrisse(
            7.,
            3.,
            &[[1., 2., 0., 2.2], [2., 4., 0.85, 2.2], [5., 6., 0.9, 2.]],
            &[],
        )
        .unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].1.len(), 1);
        assert!(
            (flaeche(&v[0].0) + flaeche(&v[0].1[0]) - (21. - 2.2 - 2. * 1.35 - 1.1)).abs() < 1e-8
        );
    }
}
