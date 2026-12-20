//! Schnitte, Platten, Räume und geneigte Dächer. Maße ohne Vorgabe bleiben leer.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Aufbau {
    pub roh: f64,
    pub aufbau: f64,
    pub belag: f64,
    pub estrich: f64,
    pub quelle: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Raum {
    pub name: String,
    /// Manche Aufdrucke benennen Außenzonen und Treppen. Sie dürfen die
    /// Zuordnung eines geschlossenen Raums im Raumbuch nicht verdrängen.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub art: String,
    pub ebene: usize,
    pub mitte: Punkt,
    pub flaeche: Option<f64>,
    pub quelle: String,
}
impl Raum {
    pub fn raumtext(&self) -> bool {
        matches!(self.art.as_str(), "" | "Raum")
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Flaeche {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub staffel: String,
    pub name: String,
    pub ebene: usize,
    pub kontur: Vec<Punkt>,
    pub z: f64,
    pub dicke: Option<f64>,
    pub quelle: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Dach {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub staffel: String,
    /// Winkel des gesamten Rechtecks um die erste Ecke, im Uhrzeigersinn.
    /// Die zweite Ecke gibt die ungedrehte Ausdehnung an.
    #[serde(default, skip_serializing_if = "nullwinkel")]
    pub drehung: f64,
    #[serde(default)]
    pub oeffnungen: Vec<Dachfenster>,
    pub art: String,
    pub a: Punkt,
    pub b: Punkt,
    pub traufe: f64,
    pub prozent: f64,
    pub dicke: Option<f64>,
    pub quelle: String,
}
fn nullwinkel(w: &f64) -> bool {
    *w == 0.
}
pub struct Seite {
    pub ring: Vec<Punkt>,
    pub winkel: f64,
    pub first: f64,
    pub hoch: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Dachfenster {
    pub a: Punkt,
    pub b: Punkt,
    pub quelle: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub art: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Teilgeschoss {
    pub ebene: usize,
    pub z: f64,
    pub kontur: Vec<Punkt>,
    pub name: String,
    pub quelle: String,
}
impl Seite {
    /// PLAN misst die Firstlage entlang der Normalen (-sin α, cos α).
    /// Bei einer Drehung um 90° läuft diese von rechts nach links.
    pub fn hoehe(&self, dach: &Dach, p: Punkt) -> f64 {
        let p = dach.drehe(p, -dach.drehung);
        let traufe = if self.winkel == 90. {
            if self.first == 0. {
                p[0] - dach.a[0]
            } else {
                dach.b[0] - p[0]
            }
        } else if self.first == 1. {
            p[1] - dach.a[1]
        } else {
            dach.b[1] - p[1]
        };
        dach.traufe + (traufe.max(0.) * dach.prozent * 0.01).min(self.hoch)
    }

    pub fn enthaelt(&self, o: &Dachfenster) -> bool {
        let s = flaeche(&self.ring).signum();
        rechteck(o.a, o.b).into_iter().all(|p| {
            self.ring
                .iter()
                .zip(self.ring.iter().cycle().skip(1))
                .all(|(a, b)| {
                    s * ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) > 1e-7
                })
        })
    }
}
impl Dach {
    pub fn drehe(&self, p: Punkt, winkel: f64) -> Punkt {
        if winkel == 0. {
            return p;
        }
        let (sin, cos) = winkel.to_radians().sin_cos();
        let (x, y) = (p[0] - self.a[0], p[1] - self.a[1]);
        [self.a[0] + x * cos - y * sin, self.a[1] + x * sin + y * cos]
    }
    /// First entlang X. A,B bezeichnen die beiden diagonalen Traufpunkte inklusive Überstand.
    pub fn seiten(&self) -> Vec<Seite> {
        let [x, y] = self.a;
        let [u, v] = self.b;
        let w = (u - x) * 0.5;
        let h = (v - y) * 0.5;
        let p = [x, y];
        let q = [u, y];
        let r = [u, v];
        let s = [x, v];
        let k = if self.art == "Walm" {
            w.min(h)
        } else if self.art == "Sattel Y" {
            w
        } else {
            h
        };
        if self.art == "Flach" {
            return vec![Seite {
                ring: [p, q, r, s].map(|p| self.drehe(p, self.drehung)).to_vec(),
                winkel: 0.,
                first: 0.,
                hoch: 0.,
            }];
        }
        let mut faces = Vec::new();
        let mut push = |mut ring: Vec<Punkt>, winkel, first| {
            ring.dedup();
            for p in &mut ring {
                *p = self.drehe(*p, self.drehung);
            }
            faces.push(Seite {
                ring,
                winkel,
                first,
                hoch: k * self.prozent / 100.,
            });
        };
        let d = if self.art == "Walm" { k } else { 0. };
        if self.art == "Sattel Y" || self.art == "Walm" && w < h {
            let a = [x + w, y + d];
            let b = [x + w, v - d];
            push(vec![p, a, b, s], 90., 0.);
            push(vec![q, r, b, a], 90., 1.);
            if d > 0. {
                push(vec![p, q, a], 0., 1.);
                push(vec![s, b, r], 0., 0.);
            }
        } else {
            let a = [x + d, y + h];
            let b = [u - d, y + h];
            push(vec![p, q, b, a], 0., 1.);
            push(vec![s, a, b, r], 0., 0.);
            if d > 0. {
                push(vec![p, a, s], 90., 0.);
                push(vec![q, r, b], 90., 1.);
            }
        }
        faces
    }
}
pub fn flaeche(pts: &[Punkt]) -> f64 {
    if pts.len() < 3 {
        return 0.;
    }
    pts.iter()
        .zip(pts.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f64>()
        * 0.5
}
pub fn ring_ok(pts: &[Punkt]) -> bool {
    if !(3..=1024).contains(&pts.len())
        || pts
            .iter()
            .flatten()
            .any(|q| !q.is_finite() || q.abs() > 100000.)
        || flaeche(pts).abs() < 0.00001
    {
        return false;
    }
    let kreuz = |a: Punkt, b: Punkt, p: Punkt| {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    let n = pts.len();
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        if dist(a, b) < 0.0001 {
            return false;
        }
        let c = pts[(i + 2) % n];
        if kreuz(a, b, c).abs() < 1e-10
            && (b[0] - a[0]) * (c[0] - b[0]) + (b[1] - a[1]) * (c[1] - b[1]) < 0.
        {
            return false;
        }
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (c, d) = (pts[j], pts[(j + 1) % n]);
            if (0..2).any(|k| {
                a[k].min(b[k]) > c[k].max(d[k]) + 1e-9 || a[k].max(b[k]) < c[k].min(d[k]) - 1e-9
            }) {
                continue;
            }
            if kreuz(a, b, c) * kreuz(a, b, d) <= 1e-12 && kreuz(c, d, a) * kreuz(c, d, b) <= 1e-12
            {
                return false;
            }
        }
    }
    true
}
/// Eine doppelt gefahrene, kollineare Teilkante hat keine Fläche. Nur
/// solche Nullschleifen aus einem Vorschlag auflösen. Weder biegen noch
/// rasten, wenn ein Punkt neben der Kante liegt. Wandachsen bleiben unberührt.
pub fn bereinige_ring(pts: &mut Vec<Punkt>) -> usize {
    if !(4..=1024).contains(&pts.len()) || ring_ok(pts) {
        return 0;
    }
    let mut neu = pts.clone();
    while neu.len() > 3 {
        let n = neu.len();
        let spitze = (0..n).find(|i| {
            let (a, b, c) = (neu[(i + n - 1) % n], neu[*i], neu[(i + 1) % n]);
            let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
            a == b
                || b == c
                || ((u[0] * v[1] - u[1] * v[0]).abs() <= 1e-13 && u[0] * v[0] + u[1] * v[1] < 0.)
        });
        if let Some(ix) = spitze {
            neu.remove(ix);
        } else {
            break;
        }
    }
    if (flaeche(pts) - flaeche(&neu)).abs() > 1e-10 || !ring_ok(&neu) {
        return 0;
    }
    let entfernt = pts.len() - neu.len();
    *pts = neu;
    entfernt
}
impl Modell {
    pub fn vorschlagskonturen(&mut self) {
        for (name, kontur) in self
            .ebenen
            .iter_mut()
            .map(|e| (&e.name, &mut e.kontur))
            .chain(self.flaechen.iter_mut().map(|e| (&e.name, &mut e.kontur)))
            .chain(
                self.teilgeschosse
                    .iter_mut()
                    .map(|e| (&e.name, &mut e.kontur)),
            )
        {
            let n = bereinige_ring(kontur);
            if n > 0 {
                self.hinweise.push(format!("{name} · SURVEY hat im Umriss {n} doppelt durchlaufene Eckpunkte entfernt. Fläche und Wandachsen bleiben gleich."));
            }
        }
    }
    pub(super) fn koerper_pruefen(&self) -> Result<(), String> {
        let valid = |p: Punkt| p.iter().all(|v| v.is_finite() && v.abs() <= 100000.);
        let ok = |n: f64| n > 0. && n < 100000.;
        if self.daecher.len() > 96
            || self.raeume.len() > 8192
            || self.flaechen.len() > 1024
            || !self.decke.is_none_or(ok)
        {
            return Err("Anzahl der Körper oder Stärke der Abschlussplatte prüfen.".into());
        }
        for e in &self.ebenen {
            if !e.kontur.is_empty() && !ring_ok(&e.kontur) {
                return Err(format!("{} · Umriss schließt nicht eindeutig.", e.name));
            }
            if let Some(a) = &e.aufbau {
                if !ok(a.roh)
                    || !ok(a.aufbau)
                    || a.estrich < 0.
                    || a.belag < 0.
                    || a.belag + a.estrich > a.aufbau + 1e-7
                    || a.quelle.trim().is_empty()
                {
                    return Err(format!("{} · Plattenaufbau oder Beleg prüfen.", e.name));
                }
            }
        }
        for r in &self.raeume {
            if !valid(r.mitte)
                || !matches!(
                    r.art.as_str(),
                    "" | "Raum" | "Außenfläche" | "Treppe" | "Zone" | "Hinweis"
                )
                || r.ebene >= self.ebenen.len()
                || r.name.trim().is_empty()
                || !r.flaeche.is_none_or(ok)
            {
                return Err("Raumname, Fläche, Label und Geschoss prüfen.".into());
            }
        }
        for f in &self.flaechen {
            if !ring_ok(&f.kontur)
                || f.name.trim().is_empty()
                || f.ebene >= self.ebenen.len()
                || !f.dicke.is_none_or(ok)
                || f.z.abs() > 100000.
            {
                return Err(format!(
                    "{} · Flächenumriss, Geschoss oder Höhe prüfen.",
                    f.name
                ));
            }
        }
        if self.treppen.len() > 512 {
            return Err("Zu viele Treppen.".into());
        }
        for t in &self.treppen {
            if t.ebene >= self.ebenen.len() - 1
                || t.linie.iter().any(|p| !valid(*p))
                || t.quelle.trim().is_empty()
            {
                return Err("Treppenbezug, An- und Austrittsgeschoss prüfen.".into());
            }
            t.pruefen()?;
        }
        if self.teilgeschosse.len() > 256 {
            return Err("Bis zu 256 Teilgeschosse möglich.".into());
        }
        for t in &self.teilgeschosse {
            if t.ebene >= self.ebenen.len()
                || t.name.trim().is_empty()
                || t.z.abs() > 100000.
                || !ring_ok(&t.kontur)
                || t.quelle.trim().is_empty()
            {
                return Err("Kontur, Höhe und Beleg des Teilgeschosses prüfen.".into());
            }
        }
        for d in &self.daecher {
            if !d.drehung.is_finite() || d.drehung.abs() > 360. {
                return Err("Dach · Winkel zwischen −360 und 360 Grad angeben.".into());
            }
            if d.oeffnungen.len() > 16 {
                return Err("Höchstens 16 Aussparungen pro Dach.".into());
            }
            for (j, o) in d.oeffnungen.iter().enumerate() {
                if !valid(o.a)
                    || !matches!(o.art.as_str(), "" | "Dachfenster" | "Gaube" | "Aussparung")
                    || !valid(o.b)
                    || o.a[0] >= o.b[0]
                    || o.a[1] >= o.b[1]
                    || d.seiten().iter().filter(|s| s.enthaelt(o)).count() != 1
                    || d.oeffnungen[..j].iter().any(|a| {
                        a.a[0] <= o.b[0] && o.a[0] <= a.b[0] && a.a[1] <= o.b[1] && o.a[1] <= a.b[1]
                    })
                {
                    return Err("Dachaussparung innerhalb genau einer Dachfläche ohne Überschneidung anordnen.".into());
                }
            }
            if !matches!(d.art.as_str(), "Flach" | "Walm" | "Sattel X" | "Sattel Y")
                || !valid(d.a)
                || !valid(d.b)
                || d.b[0] <= d.a[0]
                || d.b[1] <= d.a[1]
                || d.traufe.abs() > 100000.
                || !d.dicke.is_none_or(ok)
                || if d.art == "Flach" {
                    d.prozent != 0.
                } else {
                    !ok(d.prozent) || d.prozent > 567.
                }
            {
                return Err(
                    "Dach · Form, ansteigende Eckkoordinaten, Traufhöhe, Neigung und Dicke prüfen."
                        .into(),
                );
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Treppe {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub staffel: String,
    pub ebene: usize,
    pub linie: Vec<Punkt>,
    pub breite: f64,
    pub steigungen: usize,
    pub rand: f64,
    pub ueberdeckt: usize,
    pub quelle: String,
}
pub fn rechteck([x, y]: Punkt, [u, v]: Punkt) -> Vec<Punkt> {
    vec![[x, y], [u, y], [u, v], [x, v]]
}
pub fn rahmen<'a>(reihe: impl Iterator<Item = &'a Punkt>) -> (Punkt, Punkt) {
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for p in reihe {
        for k in 0..2 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    (min, max)
}
impl Treppe {
    pub fn pruefen(&self) -> Result<(), String> {
        let l = &self.linie;
        if !(2..=4).contains(&l.len())
            || !(3..=48).contains(&self.steigungen)
            || self.ueberdeckt > self.steigungen - 2
            || self.rand < 0.
            || self.breite <= 0.
            || self.breite > 100.
            || self.rand > 10.
            || l.len() > 2 && self.steigungen < 4
        {
            return Err(
                "Lauflinie mit 2 bis 4 Punkten, Breite, Deckenausschnitt und Steigungen prüfen."
                    .into(),
            );
        }
        let mut last = None;
        for v in l.windows(2) {
            let dx = (v[0][0] - v[1][0]).abs();
            let dy = (v[0][1] - v[1][1]).abs();
            let axis = usize::from(dx < dy);
            if dx.min(dy) > 1e-8 || last == Some(axis) || dx.max(dy) <= 1e-5 {
                return Err(
                    "Treppenläufe achsparallel und Wendungen rechtwinklig eingeben.".into(),
                );
            }
            last = Some(axis);
        }
        let n = l.len();
        if n > 2 && dist(l[0], l[1]).min(dist(l[n - 2], l[n - 1])) <= self.breite * 0.5 {
            return Err("Zu wenig Platz für das Podest.".into());
        }
        if n == 4 {
            let k = last.unwrap();
            if (l[1][k] - l[0][k]) * (l[3][k] - l[2][k]) >= 0.
                || dist(l[1], l[2]) < self.breite - 1e-7
            {
                return Err(
                    "U-Treppe benötigt gegenläufige Läufe mit mindestens einer Breite Abstand."
                        .into(),
                );
            }
        }
        Ok(())
    }
    pub fn stufen(&self) -> Vec<Vec<Punkt>> {
        let l = &self.linie;
        if self.pruefen().is_err() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let r = self.breite / 2.;
        let mut lauf = |a: Punkt, b: Punkt, n: usize| {
            let achse = usize::from((b[0] - a[0]).abs() > (b[1] - a[1]).abs());
            for i in 0..n {
                let mut p = mix(a, b, i as f64 / n as f64);
                let mut q = mix(a, b, (i + 1) as f64 / n as f64);
                p[achse] -= r;
                q[achse] += r;
                out.push(rechteck(p, q));
            }
        };
        if l.len() == 2 {
            lauf(l[0], l[1], self.steigungen - 1);
            return out;
        }
        let [a, b, c, d] = [l[0], l[1], l[l.len() - 2], l[l.len() - 1]];
        let x = dist(a, b) - r;
        let y = dist(c, d) - r;
        let n = self.steigungen - 2;
        let unten = ((n as f64 * x / (x + y)).round() as usize).clamp(1, n - 1);
        lauf(a, mix(a, b, x / (x + r)), unten);
        lauf(mix(d, c, y / (y + r)), d, n - unten);
        let (p, q) = rahmen([&b, &c].into_iter());
        out.insert(unten, rechteck(p.map(|v| v - r), q.map(|v| v + r)));
        out
    }
    pub fn loch(&self) -> (Punkt, Punkt) {
        let s = self.stufen();
        let (mut a, mut b) = rahmen(s.iter().skip(self.ueberdeckt).flatten());
        let l = &self.linie;
        let p = l[l.len() - 2];
        let q = l[l.len() - 1];
        for i in 0..2 {
            if q[i] >= p[i] && (l.len() > 2 || p[i] == q[i]) {
                a[i] -= self.rand;
            }
            if q[i] <= p[i] && (l.len() > 2 || p[i] == q[i]) {
                b[i] += self.rand;
            }
        }
        (a, b)
    }
}
