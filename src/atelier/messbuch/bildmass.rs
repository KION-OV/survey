//! Zweipunktablesung auf einer entzerrten Zeichnung oder einer Fassadenebene.
//! Die Ablesung ist eine zusätzliche Quelle. Sie bestätigt keine Messung.
use super::*;
use crate::atelier::{
    bildbezug::{bildfolge, Aufnahme, Bildbezug},
    dist, Punkt,
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bildmass {
    pub ziel: Ziel,
    pub feld: usize,
    pub bild: usize,
    pub ebene: usize,
    pub fassade: bool,
    pub sha: String,
    pub zeit: Option<String>,
    passung: String,
    achse: String,
    pub uv: [Punkt; 2],
    pub xy: [Punkt; 2],
    pub wert: f64,
    pub quer: f64,
    pub rms: f64,
    pub kontrolle: Option<f64>,
    pub ausserhalb: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub zurueckgestellt: String,
}

pub(crate) struct Vergleich<'a> {
    pub index: usize,
    pub foto: &'a Bildmass,
    pub veraltet: bool,
    pub konflikt: bool,
}

impl Vergleich<'_> {
    pub fn status(&self) -> &'static str {
        if !self.foto.zurueckgestellt.is_empty() {
            "zurückgestellt"
        } else if self.veraltet {
            "Bild- oder Wandbezug geändert"
        } else if self.konflikt {
            "Abweichung über der Prüfgrenze"
        } else if self.foto.ausserhalb {
            "außerhalb der Passpunkte"
        } else if self.foto.kontrolle.is_none() {
            "Bildkontrolle offen"
        } else {
            "Bildannahme"
        }
    }
}

fn anker(m: &Modell, w: &Wand) -> String {
    digest(&(
        &m.id,
        &m.einheit,
        &w.id,
        w.a,
        w.b,
        w.ebene,
        &w.staffel,
        m.wandfuss(w),
    ))
}

fn moeglich(z: &Ziel, k: usize, fassade: bool) -> bool {
    match z {
        Ziel::Oeffnung(..) => k == 0 || k == 2 || (fassade && matches!(k, 1 | 3)),
        Ziel::Wand(_) => k == 0 || (fassade && k == 1),
        Ziel::Dicke(_) => !fassade && k == 0,
        _ => false,
    }
}

// Vor dem Extrapolieren einer Homographie außerhalb der konvexen Hülle warnen.
// Kontrollpunkte dürfen den als beobachtet ausgewiesenen Bereich nicht erweitern.
fn ausserhalb(b: &Bildbezug, uv: [Punkt; 2]) -> bool {
    fn seite(a: Punkt, b: Punkt, c: Punkt) -> f64 {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    }
    let mut p: Vec<_> = b
        .punkte
        .iter()
        .filter(|x| !x.kontrolle)
        .map(|p| p.uv)
        .collect();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    for _ in 0..2 {
        let mut rand = Vec::new();
        for &c in &p {
            while rand.len() >= 2 && seite(rand[rand.len() - 2], rand[rand.len() - 1], c) <= 0. {
                rand.pop();
            }
            rand.push(c);
        }
        if rand
            .windows(2)
            .any(|s| uv.iter().any(|q| seite(s[0], s[1], *q) < -1e-10))
        {
            return true;
        }
        p.reverse();
    }
    false
}

impl Bildmass {
    pub fn ablesen(m: &Modell, b: &Bildbezug, z: Ziel, feld: usize, uv: [Punkt; 2]) -> R<Self> {
        if m.einheit != "m" {
            return Err("Zuerst den Maßstab belegen.".into());
        }
        let fassade = b.fassade.is_some();
        if !moeglich(&z, feld, fassade) {
            return Err("Diese Ansicht zeigt das gewählte Maß nicht.".into());
        }
        let w = m
            .waende
            .iter()
            .find(|w| Some(w.id.as_str()) == z.wand())
            .ok_or("Zuerst eine Wand oder Öffnung wählen.")?;
        if let Ziel::Oeffnung(_, id) = &z {
            if !w.oeffnungen.iter().any(|o| o.id == *id) {
                return Err("Öffnung an dieser Wand nicht vorhanden.".into());
            }
        }
        if !m.bildbezuege.contains(b) || w.laenge() < 1e-6 {
            return Err("Bildbezug und Wandachse prüfen.".into());
        }
        let folge = bildfolge(&m.quellen);
        b.pruefen(m.ebenen.len(), folge.len())?;
        let original = &folge[b.bild - 1];
        let h = b.berechnen()?;
        let xy = uv.map(|p| h.ort(p));
        if uv.iter().flatten().any(|q| !(0.0..=1.0).contains(q))
            || xy.iter().any(|p| h.bild(*p).is_none())
        {
            return Err("Beide Bildpunkte innerhalb der entzerrten Fläche wählen.".into());
        }
        let [a, c] = xy;
        let (lang, quer) = if let Some(f) = &b.fassade {
            if f.staffel != w.staffel || f.station(w.a).is_none() || f.station(w.b).is_none() {
                return Err("Die Wand liegt nicht in der eingepassten Fassadenebene.".into());
            }
            ((c[0] - a[0]).abs(), (c[1] - a[1]).abs())
        } else {
            if b.ebene != w.ebene || original.zeit.is_some() {
                return Err("Eine Grundrissaufnahme des gewählten Geschosses verwenden.".into());
            }
            let dx = c[0] - a[0];
            let dy = c[1] - a[1];
            let l = w.laenge();
            let x = (w.b[0] - w.a[0]) / l;
            let y = (w.b[1] - w.a[1]) / l;
            ((dx * x + dy * y).abs(), (dy * x - dx * y).abs())
        };
        let (wert, quer) = if matches!(z, Ziel::Dicke(_)) || matches!(feld, 1 | 3) {
            (quer, lang)
        } else {
            (lang, quer)
        };
        if !wert.is_finite() || wert < 1e-6 || quer >= wert {
            return Err(
                "Zwei verschiedene Punkte entlang der gewählten Maßrichtung setzen.".into(),
            );
        }
        let neu = Self {
            ziel: z,
            feld,
            bild: b.bild,
            ebene: b.ebene,
            fassade,
            sha: original.sha.clone(),
            zeit: original.zeit.clone(),
            passung: digest(b),
            achse: anker(m, w),
            uv,
            xy,
            wert,
            quer,
            rms: h.rms,
            kontrolle: h.max_kontrolle,
            ausserhalb: ausserhalb(b, uv),
            zurueckgestellt: String::new(),
        };
        neu.pruefen()?;
        Ok(neu)
    }
    pub fn pruefen(&self) -> R<()> {
        if !moeglich(&self.ziel, self.feld, self.fassade)
            || self
                .ziel
                .wand()
                .is_none_or(|id| id.trim().is_empty() || !text_ok(id, 512))
            || self
                .ziel
                .objekt()
                .is_none_or(|id| id.trim().is_empty() || !text_ok(id, 512))
            || self.bild == 0
            || self
                .zeit
                .as_ref()
                .is_some_and(|t| !text_ok(t, 80) || !self.fassade)
            || [&self.achse, &self.passung, &self.sha]
                .iter()
                .any(|h| !hash_ok(h))
            || self.uv.iter().flatten().any(|v| !(0.0..=1.0).contains(v))
            || self
                .xy
                .iter()
                .flatten()
                .any(|x| !x.is_finite() || x.abs() > 1e6)
            || !self.ziel.zulaessig(self.feld, self.wert)
            || self.wert <= 0.
            || self.quer >= self.wert
            || [Some(self.quer), Some(self.rms), self.kontrolle]
                .into_iter()
                .flatten()
                .any(|x| !x.is_finite() || x < 0.)
            || (dist(self.xy[0], self.xy[1]) - self.wert.hypot(self.quer)).abs() > 1e-6
            || !text_ok(&self.zurueckgestellt, 2000)
            || (!self.zurueckgestellt.is_empty() && self.zurueckgestellt.trim().is_empty())
        {
            return Err("Bildmaß, Quelle und Maßrichtung im Messbuch prüfen.".into());
        }
        Ok(())
    }
    pub fn eintragen(self, m: &mut Modell) -> R<()> {
        if m.messbuch.bildmasse.len() >= 10000 {
            return Err("Zu viele Bildmaße für dieses Aufmaß.".into());
        }
        if m.messbuch.bildmasse.iter().any(|b| {
            b.zurueckgestellt.is_empty()
                && b.sha == self.sha
                && b.zeit == self.zeit
                && b.ziel == self.ziel
                && b.feld == self.feld
                && b.passung == self.passung
                && b.achse == self.achse
                && (b.uv == self.uv || b.uv == [self.uv[1], self.uv[0]])
        }) {
            return Err("Dieselbe Bildstrecke ist bereits im Messbuch.".into());
        }
        m.messbuch.bildmasse.push(self);
        Ok(())
    }
    pub fn original(&self, quelle: &Aufnahme) -> bool {
        quelle.sha == self.sha && quelle.zeit == self.zeit
    }
    pub fn name(&self) -> String {
        format!(
            "{} · {}",
            self.ziel.objekt().unwrap_or("Bauteil"),
            self.ziel.namen().get(self.feld).copied().unwrap_or("Maß")
        )
    }
    pub fn beleg(&self, nummer: usize) -> String {
        format!("Bildmaß {} · Bild {} · {}", nummer + 1, self.bild, self.sha)
    }
    pub fn zurueckstellen(&self, m: &Modell, i: usize, grund: &str) -> R<Modell> {
        if Some(self) != m.messbuch.bildmasse.get(i)
            || self.zurueckgestellt.is_empty() == grund.trim().is_empty()
        {
            return Err(
                "Für das Zurückstellen den Grund angeben. Den aktuellen Stand der Ablesung prüfen."
                    .into(),
            );
        }
        let mut neu = m.clone();
        neu.messbuch.bildmasse[i].zurueckgestellt = grund.trim().into();
        neu.pruefen()?;
        Ok(neu)
    }
}

#[derive(Default)]
pub(super) struct Tabelle<'a> {
    ziel: BTreeMap<&'a Ziel, Vec<(usize, &'a Bildmass, bool)>>,
}
impl<'a> Tabelle<'a> {
    pub fn neu(m: &'a Modell) -> Self {
        let mut aus = Self::default();
        if m.messbuch.bildmasse.is_empty() {
            return aus;
        }
        let folge = bildfolge(&m.quellen);
        let bilder: BTreeMap<_, _> = m
            .bildbezuege
            .iter()
            .map(|b| ((b.bild, b.ebene), digest(b)))
            .collect();
        let waende: BTreeMap<_, _> = m.waende.iter().map(|w| (w.id.as_str(), w)).collect();
        for (i, b) in m.messbuch.bildmasse.iter().enumerate() {
            if b.feld >= b.ziel.namen().len() {
                continue;
            }
            let gueltig = bilder.get(&(b.bild, b.ebene)) == Some(&b.passung)
                && b.bild
                    .checked_sub(1)
                    .and_then(|k| folge.get(k))
                    .is_some_and(|q| b.original(q))
                && b.ziel
                    .wand()
                    .and_then(|w| waende.get(w))
                    .is_some_and(|w| b.achse == anker(m, w));
            aus.ziel.entry(&b.ziel).or_default().push((i, b, !gueltig));
        }
        aus
    }
    pub fn vergleich(
        &self,
        z: &Ziel,
        werte: &[Option<f64>],
        reihe: Option<&Reihe>,
        status: &mut [Status],
    ) -> Vec<Vergleich<'a>> {
        let Some(liste) = self.ziel.get(z) else {
            return vec![];
        };
        let mut aus = Vec::new();
        for &(index, b, veraltet) in liste {
            let k = b.feld;
            let konflikt = reihe.filter(|r| k < r.werte.len()).is_some_and(|r| {
                let p = &r.werte[k];
                let beleg = r.fuer(k);
                beleg.grenze_mm.is_some_and(|grenze| {
                    [werte[k], p.messung, p.kontrolle]
                        .into_iter()
                        .flatten()
                        .any(|q| (b.wert - q).abs() * 1000. > grenze + 1e-6)
                })
            });
            // Ein Bild darf den Status einer Messung nur herabsetzen. Die
            // Bestätigung bleibt auch bei guter Deckung den Messungen vorbehalten.
            if b.zurueckgestellt.is_empty() {
                if konflikt && !veraltet && status[k] != Status::Veraendert {
                    status[k] = Status::Konflikt;
                } else if veraltet && status[k] == Status::Geprueft {
                    status[k] = Status::Veraendert;
                }
            }
            aus.push(Vergleich {
                index,
                foto: b,
                veraltet,
                konflikt,
            });
        }
        aus
    }
}
