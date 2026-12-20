//! Ein benannter Gebäudeteil lässt sich mit sichtbaren Korrespondenzen
//! zur Karte ausrichten. Keine Skalierung, keine Änderung der Höhen.
//! Die Ebene mit den Kontrollpunkten geht nicht in die Ausgleichung ein.
use super::{ausbau::Detail, lage::umriss, *};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Paar {
    pub modell: Punkt,
    pub karte: Punkt,
    #[serde(default)]
    pub kontrolle: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Einpassung {
    pub bereich: Vec<Punkt>,
    pub paare: Vec<Paar>,
    pub begruendung: String,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Nachweis {
    pub gebaeude: String,
    pub eingabe: Einpassung,
    pub drehung: f64,
    pub verschiebung: Punkt,
    pub vorher: Vec<f64>,
    pub nachher: Vec<f64>,
    pub waende: Vec<String>,
    pub anschluesse: Vec<String>,
}
impl Nachweis {
    pub fn werte(&self) -> (f64, f64, Option<f64>) {
        let rms = |daten: &[f64]| {
            let mut n = 0;
            let mut s = 0.;
            for (_, d) in self
                .eingabe
                .paare
                .iter()
                .zip(daten)
                .filter(|(p, _)| !p.kontrolle)
            {
                n += 1;
                s += d * d;
            }
            (s / n.max(1) as f64).sqrt()
        };
        (
            rms(&self.vorher),
            rms(&self.nachher),
            self.eingabe
                .paare
                .iter()
                .zip(&self.nachher)
                .filter(|(p, _)| p.kontrolle)
                .map(|(_, x)| *x)
                .reduce(f64::max),
        )
    }
    fn transform(&self, p: Punkt) -> Punkt {
        let (s, c) = self.drehung.to_radians().sin_cos();
        [
            c * p[0] - s * p[1] + self.verschiebung[0],
            s * p[0] + c * p[1] + self.verschiebung[1],
        ]
    }
    fn punkt(&self, p: Punkt) -> Punkt {
        if self.eingabe.innen(p) {
            self.transform(p)
        } else {
            p
        }
    }
    fn ring(&self, p: &mut [Punkt]) {
        for q in p {
            *q = self.punkt(*q);
        }
    }
    fn details(&self, a: &mut ausbau::Ausbau) -> Result<(), String> {
        for d in &mut a.details {
            if d.punkte.is_empty() {
                return Err("Leeres Detail.".into());
            }
            let mitte =
                [0, 1].map(|k| d.punkte.iter().map(|p| p[k]).sum::<f64>() / d.punkte.len() as f64);
            let innen = self.eingabe.innen(mitte);
            if d.versatz
                .iter()
                .any(|v| self.eingabe.innen([mitte[0] + v[0], mitte[1] + v[1]]) != innen)
            {
                return Err(format!("{} · Wiederholungen liegen beidseits der Grenze. Gruppe vor der Einpassung aufteilen.",d.name));
            }
            if !innen {
                continue;
            }
            if d.art == "Quader" {
                gedrehter_quader(d)?;
            }
            for p in &mut d.punkte {
                let [x, y] = self.transform([p[0], p[1]]);
                p[0] = x;
                p[1] = y;
            }
            let (s, c) = self.drehung.to_radians().sin_cos();
            for v in &mut d.versatz {
                *v = [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]];
            }
        }
        Ok(())
    }
}
/// Eine gedrehte Box bleibt ein Prisma und kann nicht mehr mit zwei
/// achsparallelen Ecken beschrieben werden.
fn gedrehter_quader(d: &mut Detail) -> Result<(), String> {
    let [a, b] = d.punkte.as_slice() else {
        return Err("Quader braucht zwei Ecken.".into());
    };
    let oben = a[2].max(b[2]);
    d.art = "Platte".into();
    d.hoehe = (b[2] - a[2]).abs();
    d.punkte = vec![
        [a[0], a[1], oben],
        [b[0], a[1], oben],
        [b[0], b[1], oben],
        [a[0], b[1], oben],
    ];
    Ok(())
}
impl Einpassung {
    fn innen(&self, p: Punkt) -> bool {
        self.bereich
            .iter()
            .zip(self.bereich.iter().cycle().skip(1))
            .filter(|(a, b)| {
                (a[1] > p[1]) != (b[1] > p[1])
                    && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
            })
            .count()
            % 2
            == 1
    }
    fn rechnen(&self, m: &Modell) -> Result<Nachweis, String> {
        let l = m
            .lage
            .as_ref()
            .ok_or("Bitte den Kartenbezug zuerst bestätigen.")?;
        l.pruefen(m)?;
        if m.einheit != "m"
            || self.begruendung.trim().is_empty()
            || self.begruendung.len() > 3000
            || self.bereich.len() > 256
            || !ring_ok(&self.bereich)
            || self.paare.len() > 128
        {
            return Err("Für die Einpassung sind ein metrischer Entwurf, ein geschlossener Bereich und eine Begründung erforderlich.".into());
        }
        let karte = umriss(
            m.gebaeude()
                .iter()
                .find(|g| g["id"] == l.id)
                .ok_or("Gebäudezuordnung fehlt.")?,
        );
        let punkte = m
            .ebenen
            .iter()
            .flat_map(|e| e.kontur.iter().copied())
            .chain(m.waende.iter().flat_map(|w| [w.a, w.b]))
            .collect::<Vec<_>>();
        let mut a = [0., 0.];
        let mut b = [0., 0.];
        let mut n = 0;
        let ort = |p| l.lokal(p);
        for (i, p) in self.paare.iter().enumerate() {
            if !self.innen(p.modell)
                || !punkte.iter().any(|q| dist(p.modell, *q) < 1e-4)
                || !karte.iter().any(|q| dist(p.karte, *q) < 1e-4)
                || self.paare[..i]
                    .iter()
                    .any(|q| dist(p.modell, q.modell) < 1e-4 || dist(p.karte, q.karte) < 1e-4)
            {
                return Err(format!("Punktpaar {} · Verschiedene vorhandene Eckpunkte im markierten Modellbereich und im amtlichen Umriss wählen.",i+1));
            }
            if p.kontrolle {
                continue;
            }
            let q = ort(p.karte);
            for k in 0..2 {
                a[k] += p.modell[k];
                b[k] += q[k];
            }
            n += 1;
        }
        if n < 2 {
            return Err(
                "Mindestens zwei Passpunktpaare wählen. Kontrollpaare zählen separat.".into(),
            );
        }
        for k in 0..2 {
            a[k] /= n as f64;
            b[k] /= n as f64;
        }
        let (mut skalar, mut kreuz) = (0., 0.);
        for p in self.paare.iter().filter(|p| !p.kontrolle) {
            let t = ort(p.karte);
            let x = p.modell[0] - a[0];
            let y = p.modell[1] - a[1];
            skalar += x * (t[0] - b[0]) + y * (t[1] - b[1]);
            kreuz += x * (t[1] - b[1]) - y * (t[0] - b[0]);
        }
        if skalar.hypot(kreuz) < 1e-5 {
            return Err("Die Passpunkte liefern keine eindeutige Richtung.".into());
        }
        let alpha = kreuz.atan2(skalar);
        let (s, c) = alpha.sin_cos();
        let mut ergebnis = Nachweis {
            gebaeude: l.id.clone(),
            eingabe: self.clone(),
            drehung: alpha.to_degrees(),
            verschiebung: [b[0] - c * a[0] + s * a[1], b[1] - s * a[0] - c * a[1]],
            vorher: vec![],
            nachher: vec![],
            waende: vec![],
            anschluesse: vec![],
        };
        for p in &self.paare {
            ergebnis.vorher.push(dist(l.punkt(p.modell), p.karte));
            ergebnis
                .nachher
                .push(dist(l.punkt(ergebnis.transform(p.modell)), p.karte));
        }
        Ok(ergebnis)
    }

    pub fn vorschau(&self, m: &Modell) -> Result<Modell, String> {
        let mut neu = m.clone();
        self.anwenden(&mut neu)?;
        neu.pruefen()?;
        Ok(neu)
    }
    pub(super) fn anwenden(&self, m: &mut Modell) -> Result<(), String> {
        let mut fit = self.rechnen(m)?;
        if m.treppen
            .iter()
            .flat_map(|t| &t.linie)
            .any(|p| self.innen(*p))
        {
            return Err(
                "Treppe im markierten Bereich. Die achsparallele Treppe separat prüfen.".into(),
            );
        }
        for w in &mut m.waende {
            let (a, b) = (self.innen(w.a), self.innen(w.b));
            if !a && !b {
                continue;
            }
            if w.fixiert {
                return Err(format!("{} ist fixiert.", w.id));
            }
            let laenge = w.laenge();
            w.a = fit.punkt(w.a);
            w.b = fit.punkt(w.b);
            if a != b {
                fit.anschluesse.push(w.id.clone());
                w.offen
                    .push("Wandanschluss an die Kartenkorrektur kontrollieren.".into());
                // Abstand von der ruhenden Seite erhalten.
                if a {
                    let delta = w.laenge() - laenge;
                    for o in &mut w.oeffnungen {
                        o.ab += delta;
                    }
                }
            } else {
                fit.waende.push(w.id.clone());
            }
        }
        if fit.waende.is_empty() {
            return Err("Der Bereich enthält keine vollständige Wand.".into());
        }
        for e in &mut m.ebenen {
            fit.ring(&mut e.kontur);
        }
        for t in m.staffeln.iter_mut().flat_map(|s| &mut s.platten) {
            fit.ring(&mut t.weg);
            fit.ring(&mut t.anbau);
        }
        for f in &mut m.flaechen {
            fit.ring(&mut f.kontur);
        }
        for f in &mut m.teilgeschosse {
            fit.ring(&mut f.kontur);
        }
        for r in &mut m.raeume {
            r.mitte = fit.punkt(r.mitte);
        }
        for d in &mut m.daecher {
            let mitte = d.drehe(mix(d.a, d.b, 0.5), d.drehung);
            if !self.innen(mitte) {
                continue;
            }
            if !d.oeffnungen.is_empty() {
                return Err("Dach mit Ausschnitten vor der Einpassung separat prüfen.".into());
            }
            let alt = d.a;
            d.a = fit.transform(d.a);
            d.b = [d.a[0] + d.b[0] - alt[0], d.a[1] + d.b[1] - alt[1]];
            d.drehung = (d.drehung + fit.drehung).rem_euclid(360.);
        }
        if let Some(stil) = &mut m.ausbau {
            fit.details(stil)?;
        }
        for b in &mut m.bildbezuege {
            if let Some(f) = &mut b.fassade {
                if self.innen(f.a) != self.innen(f.b) {
                    return Err(format!(
                        "Bild {} · Die Grenze schneidet die eingepasste Fassadenachse.",
                        b.bild
                    ));
                }
                f.a = fit.punkt(f.a);
                f.b = fit.punkt(f.b);
            } else if b.punkte.iter().any(|p| self.innen(p.xy)) {
                return Err(format!(
                    "Bild {} · Die Korrektur berührt unabhängige Grundrisspunkte.",
                    b.bild
                ));
            }
        }
        let (vor, nach, k) = fit.werte();
        let offen = k.map_or("Kein separates Kontrollpaar.".into(), |d| {
            format!("Größte Kontrollabweichung {d:.3} m.")
        });
        m.hinweise.push(format!("Teileinpassung am Kartenumriss {} · {} Wände gedreht, {} Anschlusswände. Drehung {:+.3}°. RMS der Passpunkte {vor:.3} m → {nach:.3} m. {offen} Kein örtlicher Nachweis. {}",fit.gebaeude,fit.waende.len(),fit.anschluesse.len(),fit.drehung,self.begruendung));
        m.einpassungen.push(fit);
        Ok(())
    }
}
