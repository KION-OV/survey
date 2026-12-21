//! Aufrechte Modelle mit Z nach oben. Nur die Lage wird ausgeglichen.
//! Die Höhe kommt aus dem Kotenpaar, der Maßstab aus einer benannten Strecke.
use super::{Deserialize, Punkt, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Marke {
    pub kennung: String,
    pub beleg: String,
    pub links: [f64; 3],
    pub rechts: [f64; 3],
    pub kontrolle: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Messstrecke {
    pub von: String,
    pub bis: String,
    pub laenge_m: f64,
    pub beleg: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eingabe {
    pub geschosse: [String; 2],
    pub punkte: Vec<Marke>,
    pub hoehen: [f64; 2],
    pub hoehenbeleg: String,
    pub strecke: Option<Messstrecke>,
    pub grenze_m: f64,
    pub radius_m: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Einpassung {
    pub faktoren: [f64; 2],
    pub winkel: f64,
    pub versatz: [f64; 3],
    /// In Eingabereihenfolge, eingepasster rechter Punkt minus linker Punkt.
    pub rest: Vec<[f64; 3]>,
    pub rms_pass: f64,
    pub max_pass: f64,
    pub max_kontrolle: f64,
}

pub(super) fn belegt(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= 2048 && !text.chars().any(char::is_control)
}
fn norm(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
pub(crate) fn laenge([x, y, z]: [f64; 3]) -> f64 {
    x.hypot(y).hypot(z)
}
fn differenz(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] - b[i])
}

impl Einpassung {
    pub fn xy(&self, seite: usize, p: Punkt) -> Punkt {
        let [x, y] = p.map(|x| x * self.faktoren[seite]);
        if seite == 0 {
            return [x, y];
        }
        let (s, c) = self.winkel.sin_cos();
        [
            c * x - s * y + self.versatz[0],
            s * x + c * y + self.versatz[1],
        ]
    }

    pub fn eingehalten(&self, grenze: f64) -> bool {
        self.max_pass.max(self.max_kontrolle) <= grenze
    }
}

impl Eingabe {
    fn faktoren(&self, einheiten: [&str; 2]) -> Result<[f64; 2], String> {
        if einheiten.iter().any(|e| !matches!(*e, "m" | "relativ")) {
            return Err("Die Einheit des Aufmaßes fehlt.".into());
        }
        if einheiten == ["m", "m"] {
            if self.strecke.is_some() {
                return Err("Beide Aufmaße sind metrisch. Der Maßstab bleibt 1.".into());
            }
            return Ok([1.; 2]);
        }
        let s = self
            .strecke
            .as_ref()
            .ok_or("Für relative Koordinaten fehlt die gemessene Referenzstrecke.")?;
        if !belegt(&s.beleg)
            || !(0.0..=100_000.).contains(&s.laenge_m)
            || s.laenge_m <= 2. * self.grenze_m
        {
            return Err(
                "Eine belegte Messstrecke länger als die doppelte Prüfgrenze eintragen.".into(),
            );
        }
        let punkt = |id: &str| {
            self.punkte.iter()
            .find(|p| !p.kontrolle && norm(&p.kennung) == norm(id))
            .ok_or("Beide Enden der Messstrecke müssen benannte Passpunkte sein. Kontrollpunkte bleiben getrennt.")
        };
        let a = punkt(&s.von)?;
        let b = punkt(&s.bis)?;
        let mut f = [1.; 2];
        for (i, (x, y)) in [(a.links, b.links), (a.rechts, b.rechts)]
            .into_iter()
            .enumerate()
        {
            let d = laenge(differenz(x, y));
            if d <= 1e-8 {
                return Err("Die Messstrecke braucht zwei verschiedene Passpunkte.".into());
            }
            if einheiten[i] == "relativ" {
                f[i] = s.laenge_m / d;
                if !(1e-5..=1e4).contains(&f[i]) {
                    return Err("Maßstabsfaktor außerhalb des Modellbereichs. Einheiten der Referenzstrecke prüfen.".into());
                }
            } else if (d - s.laenge_m).abs() > self.grenze_m {
                return Err(format!(
                    "Die Messstrecke weicht im metrischen Modell um {:+.1} mm ab.",
                    (d - s.laenge_m) * 1000.
                ));
            }
        }
        Ok(f)
    }

    /// Für den Modellvergleich und die Einpassung in PLAN. Index 0 ist
    /// das Ziel links, Index 1 die Quelle rechts. Vor einer Übernahme alle
    /// Abweichungen mit `eingehalten(self.grenze_m)` bewerten.
    pub(crate) fn rechnen(&self, einheiten: [&str; 2]) -> Result<Einpassung, String> {
        if self.geschosse.iter().any(|s| !belegt(s)) {
            return Err("Beide Geschosse für den Vergleich auswählen.".into());
        }
        if !(0.02..=5.).contains(&self.radius_m)
            || !self.grenze_m.is_finite()
            || self.grenze_m <= 0.
            || self.grenze_m > self.radius_m
        {
            return Err("Eine positive Prüfgrenze und einen mindestens so großen Suchradius von 0,02 bis 5 m angeben.".into());
        }
        let gueltig = |x: &f64| x.is_finite() && x.abs() <= 100_000.;
        if !belegt(&self.hoehenbeleg) || !self.hoehen.iter().all(gueltig) {
            return Err("Beide Koten derselben Höhenmarke und deren Beleg angeben.".into());
        }
        let n = self.punkte.iter().filter(|p| !p.kontrolle).count();
        if self.punkte.len() > 128 || n < 3 || n == self.punkte.len() {
            return Err("Mindestens drei Passpunkte und einen eigenen Kontrollpunkt eingeben. Höchstens 128 Paare sind möglich.".into());
        }
        let mut namen = BTreeSet::new();
        for (i, p) in self.punkte.iter().enumerate() {
            if !belegt(&p.kennung)
                || !belegt(&p.beleg)
                || !namen.insert(norm(&p.kennung))
                || !p.links.iter().chain(&p.rechts).all(gueltig)
            {
                return Err(format!(
                    "Paar {} · Eindeutige Kennung, Beleg und alle sechs Koordinaten prüfen.",
                    i + 1
                ));
            }
            if p.kontrolle
                && (self
                    .punkte
                    .iter()
                    .any(|q| !q.kontrolle && norm(&q.beleg) == norm(&p.beleg))
                    || norm(&p.beleg) == norm(&self.hoehenbeleg)
                    || self
                        .strecke
                        .as_ref()
                        .is_some_and(|s| norm(&s.beleg) == norm(&p.beleg)))
            {
                return Err(format!("{} · Für die Kontrolle einen eigenen Nachweis außerhalb der Einpassung angeben.",p.kennung));
            }
        }
        let f = self.faktoren(einheiten)?;
        let n = n as f64;
        let mut mitte = [[0.; 2]; 2];
        for (i, p) in self.punkte.iter().enumerate() {
            for q in &self.punkte[..i] {
                if laenge(differenz(p.links, q.links)) * f[0] <= self.grenze_m
                    || laenge(differenz(p.rechts, q.rechts)) * f[1] <= self.grenze_m
                {
                    return Err(format!("{} und {} fallen auf mindestens einer Seite innerhalb der Prüfgrenze zusammen. Einen eigenen Punkt wählen.",p.kennung,q.kennung));
                }
            }
            if !p.kontrolle {
                for (k, v) in [p.links, p.rechts].into_iter().enumerate() {
                    mitte[k][0] += v[0] * f[k] / n;
                    mitte[k][1] += v[1] * f[k] / n;
                }
            }
        }

        // Kleinste Streuung quer zur Hauptachse und Orientierung des
        // Kreuzprodukts prüfen, bevor eine reine Drehung geschätzt wird.
        let mut streuung = [[0_f64; 3]; 2];
        let mut kreuz = [[0_f64; 2]; 2];
        for p in self.punkte.iter().filter(|p| !p.kontrolle) {
            let [l, r] = [0, 1].map(|k| {
                let v = [p.links, p.rechts][k];
                let [x, y] = [0, 1].map(|i| v[i] * f[k] - mitte[k][i]);
                streuung[k][0] += x * x;
                streuung[k][1] += y * y;
                streuung[k][2] += x * y;
                [x, y]
            });
            for i in 0..2 {
                for j in 0..2 {
                    kreuz[i][j] += r[i] * l[j];
                }
            }
        }
        for [xx, yy, xy] in streuung {
            let gross = 0.5 * (xx + yy + (xx - yy).hypot(2. * xy));
            if gross <= 1e-14
                || xx * yy - xy * xy <= gross * (n * self.grenze_m.powi(2)).max(gross * 1e-12)
            {
                return Err("Die Passpunkte liegen im Grundriss auf oder zu nahe an einer Geraden. Einen seitlich versetzten Punkt belegen.".into());
            }
        }
        let [[xx, xy], [yx, yy]] = kreuz;
        if xx * yy - xy * yx <= 0. {
            return Err("Gespiegelte oder widersprüchliche Zuordnung. Achsensinn und Punktreihenfolge prüfen.".into());
        }
        let winkel = (xy - yx).atan2(xx + yy);
        let (s, c) = winkel.sin_cos();
        let [[x, y], [u, v]] = mitte;
        let mut ergebnis = Einpassung {
            faktoren: f,
            winkel,
            versatz: [
                x - c * u + s * v,
                y - s * u - c * v,
                self.hoehen[0] * f[0] - self.hoehen[1] * f[1],
            ],
            rest: Vec::with_capacity(self.punkte.len()),
            rms_pass: 0.,
            max_pass: 0.,
            max_kontrolle: 0.,
        };
        for p in &self.punkte {
            let [x, y] = ergebnis.xy(1, [p.rechts[0], p.rechts[1]]);
            let d = differenz(
                [x, y, p.rechts[2] * f[1] + ergebnis.versatz[2]],
                p.links.map(|v| v * f[0]),
            );
            ergebnis.rest.push(d);
            let e = laenge(d);
            if p.kontrolle {
                ergebnis.max_kontrolle = ergebnis.max_kontrolle.max(e);
            } else {
                ergebnis.max_pass = ergebnis.max_pass.max(e);
                ergebnis.rms_pass += e * e;
            }
        }
        ergebnis.rms_pass = (ergebnis.rms_pass / n).sqrt();
        Ok(ergebnis)
    }
}
