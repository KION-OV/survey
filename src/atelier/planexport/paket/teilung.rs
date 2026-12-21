//! PLAN verknüpft einen Profilkörper mit höchstens einem Schnittwerkzeug.
//! Bei mehreren echten Durchgängen die Wand- oder Deckenfelder an einer
//! freien Linie trennen. Jede Teilfläche bleibt separat editierbar.
use super::*;

struct Schnitt {
    id: String,
    ring: [Punkt; 4],
}
struct Feld {
    ring: Vec<Punkt>,
    loecher: Vec<Vec<Punkt>>,
}
fn richtung(a: Punkt, b: Punkt) -> Punkt {
    let l = dist(a, b);
    [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
}
fn normal([x, y]: Punkt) -> Punkt {
    [-y, x]
}
fn wert(a: Punkt, n: Punkt) -> f64 {
    a[0] * n[0] + a[1] * n[1]
}
fn rand(r: &[Punkt]) -> impl Iterator<Item = (Punkt, Punkt)> + '_ {
    r.iter().copied().zip(r.iter().copied().cycle().skip(1))
}

/// Nur ein positiver Flächeninhalt zählt. Bei konkaven Umrissen heben
/// sich gegenläufige Verbindungsstrecken in der Flächensumme auf.
fn innerhalb(r: &[Punkt], rechteck: &[Punkt; 4]) -> f64 {
    let mut teil = r.to_vec();
    for (a, b) in rand(rechteck) {
        let n = normal(richtung(a, b));
        let z = wert(a, n);
        let mut neu = vec![];
        for (u, v) in rand(&teil) {
            let x = wert(u, n) - z;
            let y = wert(v, n) - z;
            if x >= 0. {
                neu.push(u)
            }
            if x * y < 0. {
                neu.push(mix(u, v, x / (x - y)))
            }
        }
        teil = neu;
    }
    flaeche(&teil).abs()
}
impl Feld {
    fn groesse(&self) -> f64 {
        flaeche(&self.ring).abs() - self.loecher.iter().map(|a| flaeche(a).abs()).sum::<f64>()
    }
    fn trifft(&self, s: &Schnitt) -> bool {
        innerhalb(&self.ring, &s.ring)
            - self
                .loecher
                .iter()
                .map(|a| innerhalb(a, &s.ring))
                .sum::<f64>()
            > 1e-8
    }
    fn konturen(&self) -> impl Iterator<Item = &[Punkt]> {
        std::iter::once(self.ring.as_slice()).chain(self.loecher.iter().map(Vec::as_slice))
    }

    fn trennlinie(&self, werkzeuge: &[&Schnitt]) -> R<(Punkt, f64)> {
        // Neben den Weltachsen auch beide Richtungen jedes Werkzeugs
        // verwenden. Damit bleiben schräg liegende Fassaden teilbar.
        let mut richtungen = vec![[1., 0.], [0., 1.]];
        for s in werkzeuge {
            let d = richtung(s.ring[0], s.ring[1]);
            for n in [d, normal(d)] {
                if !richtungen.iter().any(|a| wert(*a, n).abs() > 1. - 1e-12) {
                    richtungen.push(n)
                }
            }
        }
        let mut best = None;
        for n in richtungen {
            let mut bereiche = werkzeuge
                .iter()
                .map(|s| {
                    let z = s.ring.map(|p| wert(p, n));
                    (
                        z.into_iter().fold(f64::INFINITY, f64::min),
                        z.into_iter().fold(f64::NEG_INFINITY, f64::max),
                    )
                })
                .collect::<Vec<_>>();
            bereiche.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut ende = bereiche[0].1;
            for k in 1..bereiche.len() {
                let (start, z) = bereiche[k];
                if start - ende > EPS * 16. {
                    // Nicht durch den Eckpunkt einer Kontur schneiden.
                    let mut werte = vec![ende, start];
                    werte.extend(
                        self.konturen()
                            .flatten()
                            .map(|&q| wert(q, n))
                            .filter(|&x| x > ende && x < start),
                    );
                    werte.sort_by(f64::total_cmp);
                    let paar = werte
                        .windows(2)
                        .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))
                        .unwrap();
                    let platz = paar[1] - paar[0];
                    let guete = k.min(bereiche.len() - k) as f64 + platz / (1. + platz);
                    if platz > EPS * 12. && best.is_none_or(|(g, _, _)| guete > g) {
                        best = Some((guete, n, (paar[0] + paar[1]) * 0.5));
                    }
                }
                ende = ende.max(z);
            }
        }
        best.map(|(_,n,c)|(n,c)).ok_or_else(||"Keine freie Teilung zwischen den Schnittwerkzeugen. Überlappungen und Plattenfelder prüfen.".into())
    }

    fn teilen(&self, n: Punkt, c: f64) -> R<Vec<Feld>> {
        // Alle Teilkanten behalten ihre Orientierung. An der Schnittlinie
        // verbindet die Gerade-Ungerade-Regel auch Innenhöfe und Treppenlöcher.
        let quer = normal(n);
        let mut p: Vec<Punkt> = vec![];
        let mut kanten = [BTreeMap::new(), BTreeMap::new()];
        let mut schnitt = vec![];
        for (i, r) in self.konturen().enumerate() {
            let beginn = p.len();
            p.extend_from_slice(r);
            let richtung = (flaeche(r) > 0.) == (i == 0);
            for j in 0..r.len() {
                let (mut a, mut b) = (beginn + j, beginn + (j + 1) % r.len());
                if !richtung {
                    std::mem::swap(&mut a, &mut b);
                }
                let x = wert(p[a], n) - c;
                let y = wert(p[b], n) - c;
                let seite = usize::from(x > 0.);
                if x * y < 0. {
                    let u = p.len();
                    p.push(mix(p[a], p[b], x / (x - y)));
                    schnitt.push(u);
                    kanten[seite].insert(a, u);
                    kanten[1 - seite].insert(u, b);
                } else {
                    kanten[seite].insert(a, b);
                }
            }
        }
        if schnitt.len() % 2 != 0 || schnitt.is_empty() {
            return Err("Teilung der Plattenkontur nicht eindeutig.".into());
        }
        schnitt.sort_by(|&a, &b| wert(p[a], quer).total_cmp(&wert(p[b], quer)));
        for q in schnitt.chunks_exact(2) {
            if kanten[0].insert(q[0], q[1]).is_some() || kanten[1].insert(q[1], q[0]).is_some() {
                return Err("Ungültige Kantenfolge an einer Profilteilung.".into());
            }
        }
        let mut felder = vec![];
        let mut innen = vec![];
        for mut folge in kanten {
            while let Some(&start) = folge.keys().next() {
                let mut ring = vec![];
                let mut q = start;
                loop {
                    ring.push(p[q]);
                    q = folge.remove(&q).ok_or("Unterbrochener Teilungsrand.")?;
                    if q == start {
                        break;
                    }
                }
                if !ring_ok(&ring) {
                    return Err("Unbrauchbarer Rand nach der Profilteilung.".into());
                }
                if flaeche(&ring) > 0. {
                    felder.push(Feld {
                        ring,
                        loecher: vec![],
                    });
                } else {
                    innen.push(ring);
                }
            }
        }
        for r in innen {
            let feld = felder
                .iter_mut()
                .find(|f| staffel::enthaelt(&f.ring, r[0]))
                .ok_or("Innenring nach Teilung nicht zugeordnet.")?;
            feld.loecher.push(r);
        }
        let summe = felder.iter().map(Feld::groesse).sum::<f64>();
        if (summe - self.groesse()).abs() > 1e-7 * summe.abs().max(1.) {
            return Err("Flächenkontrolle nach der Teilung fehlgeschlagen.".into());
        }
        Ok(felder)
    }
}
impl Zeichnung {
    /// Entweder ein einziger Körper oder eine flächentreue Partition
    /// zwischen disjunkten Durchgängen. Gilt auch für umgedrehte Wandachsen.
    pub(super) fn geschnitten(
        &mut self,
        m: &Modell,
        name: &str,
        ring: &[Punkt],
        innen: &[Vec<Punkt>],
        basis: f64,
        h: f64,
        ids: &[String],
    ) -> R<Vec<String>> {
        let mut schnitte = vec![];
        for id in ids {
            let p = &self.durchgaenge[id];
            if basis + h <= p.von + EPS || basis >= p.bis - EPS {
                continue;
            }
            let w = &m.waende[p.wand];
            let o = &w.oeffnungen[p.loch];
            schnitte.push(Schnitt {
                id: id.clone(),
                ring: wand::streifen(w.punkt(o.ab), w.punkt(o.ab + o.breite), p.tiefe + 0.002),
            });
        }
        let mut ausgabe = vec![];
        let feld = Feld {
            ring: ring.to_owned(),
            loecher: innen.to_owned(),
        };
        let mut rest = vec![(feld, schnitte.iter().collect::<Vec<_>>())];
        while let Some((teil, mut aktiv)) = rest.pop() {
            aktiv.retain(|s| teil.trifft(s));
            if aktiv.len() > 1 {
                let (n, c) = teil
                    .trennlinie(&aktiv)
                    .map_err(|e| format!("{name} · {e}"))?;
                for f in teil.teilen(n, c)? {
                    let naechste = aktiv
                        .iter()
                        .copied()
                        .filter(|s| f.trifft(s))
                        .collect::<Vec<_>>();
                    if naechste.len() >= aktiv.len() {
                        return Err(format!("{name} · Mehrdeutige Schnittziele."));
                    }
                    rest.push((f, naechste));
                }
                continue;
            }
            let id = self.prisma(name, &teil.ring, &teil.loecher, basis, h, [0.; 2])?;
            if let Some(werkzeug) = aktiv.first() {
                self.durchgaenge
                    .get_mut(&werkzeug.id)
                    .ok_or("Durchgang fehlt.")?
                    .ziel
                    .push(id.clone());
            }
            ausgabe.push(id);
        }
        Ok(ausgabe)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn teilung_durch_treppenloch_und_ruecksprung() {
        let feld = Feld {
            ring: vec![
                [0., 0.],
                [8., 0.],
                [8., 2.],
                [3., 2.],
                [3., 4.],
                [8., 4.],
                [8., 9.],
                [0., 9.],
            ],
            loecher: vec![vec![[2., 5.], [6., 5.], [6., 7.], [2., 7.]]],
        };
        let teile = feld.teilen([1., 0.], 4.).unwrap();
        assert_eq!(teile.len(), 3);
        assert_eq!(teile.iter().map(Feld::groesse).sum::<f64>(), 54.);
        let oeffnung = |x| Schnitt {
            id: "test".into(),
            ring: wand::streifen([x, 0.], [x + 1., 0.], 0.2),
        };
        let links = oeffnung(0.5);
        let rechts = oeffnung(6.5);
        let (n, c) = feld.trennlinie(&[&links, &rechts]).unwrap();
        let teile = feld.teilen(n, c).unwrap();
        for s in [&links, &rechts] {
            assert_eq!(teile.iter().filter(|f| f.trifft(s)).count(), 1);
        }
        assert!(teile
            .iter()
            .all(|f| !f.trifft(&links) || !f.trifft(&rechts)));
    }
}
