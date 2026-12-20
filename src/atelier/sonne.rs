//! Standortbezogener Sonnenstand für den geometrischen Schattenwurf.
//! NOAA General Solar Position Calculations, geometrische Sonnenmitte.
//! https://www.gml.noaa.gov/grad/solcalc/solareqns.PDF
use super::Modell;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Ort {
    pub breite: f64,
    pub laenge: f64,
    /// Winkel im Uhrzeigersinn ab Blatt-oben zur geographischen Nordrichtung.
    pub nord_grad: f64,
    /// Manuell angegebene Ortszeit mit festem UTC-Bezug, sonst MEZ/MESZ.
    pub utc_minuten: Option<i32>,
    pub beleg: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Korrektur {
    pub id: String,
    pub ausblenden: bool,
    pub dach_z: Option<f64>,
    pub beleg: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Studie {
    /// Ortszeit in ISO-Schreibweise. Auch beim Versenden der Datei eindeutig.
    pub zeit: String,
    pub zweite_stunde: bool,
    pub manuell: Option<Ort>,
    pub umgebung: bool,
    pub horizont: bool,
    pub korrekturen: Vec<Korrektur>,
    /// Für den Vergleich mit nicht klassifizierten DOM-Erhebungen.
    pub restflaechen: bool,
    /// Nur gekennzeichnete bewegliche Teile. Feste Bauteile bleiben erhalten.
    pub aufnahmezustand: bool,
    /// In der Gegenprobe bleibt eine Wand ohne Dickenmaß eine Achsfläche.
    pub ohne_wandannahmen: bool,
}
impl Default for Studie {
    fn default() -> Self {
        Self {
            zeit: "2026-12-21T12:00".into(),
            zweite_stunde: false,
            manuell: None,
            umgebung: true,
            horizont: true,
            korrekturen: vec![],
            restflaechen: false,
            aufnahmezustand: false,
            ohne_wandannahmen: false,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Sonnenstand {
    pub ort: Ort,
    pub ortszeit: String,
    pub utc_minuten: i32,
    pub azimut_grad: f64,
    pub hoehe_grad: f64,
    pub fernhorizont_grad: Option<f64>,
    pub ferne_aktiv: bool,
    pub strahl: [f64; 3],
}
impl Sonnenstand {
    pub fn direkt(&self) -> bool {
        self.hoehe_grad > 0.
            && !(self.ferne_aktiv && self.fernhorizont_grad.is_some_and(|h| h >= self.hoehe_grad))
    }
    pub fn zone(&self) -> String {
        match self.utc_minuten {
            60 => "MEZ".into(),
            120 => "MESZ".into(),
            n => format!(
                "UTC{}{:02}:{:02}",
                if n >= 0 { "+" } else { "−" },
                n.abs() / 60,
                n.abs() % 60
            ),
        }
    }
    pub fn status(&self) -> &'static str {
        if self.hoehe_grad <= 0. {
            "Sonne unter dem Horizont"
        } else if !self.direkt() {
            "Sonne hinter dem Geländeprofil"
        } else if !self.ferne_aktiv {
            "Ohne Fernhorizont"
        } else if self.fernhorizont_grad.is_none() {
            "Fernhorizont fehlt"
        } else {
            "Sonne über dem Geländeprofil"
        }
    }
}
/// Lokale Zivilzeit. Seit 1996 letzte Sonntage März und Oktober,
/// Sommerzeitwechsel 01:00 UTC. Die Doppelstunde explizit auswählen.
fn zeitpunkt(t: &str, zweite: bool, offset: Option<i32>) -> Result<(f64, f64, i32), String> {
    let ungueltig = "Ortszeit als JJJJ-MM-TT und HH:MM eingeben.";
    if t.len() != 16
        || !t.is_ascii()
        || &t[4..5] != "-"
        || &t[7..8] != "-"
        || &t[10..11] != "T"
        || &t[13..14] != ":"
    {
        return Err(ungueltig.into());
    }
    let zahl = |s: &str| {
        s.parse::<i32>()
            .ok()
            .filter(|_| s.bytes().all(|v| v.is_ascii_digit()))
            .ok_or(ungueltig)
    };
    let (jahr, monat, tag, stunde, min) = (
        zahl(&t[..4])?,
        zahl(&t[5..7])?,
        zahl(&t[8..10])?,
        zahl(&t[11..13])?,
        zahl(&t[14..])?,
    );
    let schalt = jahr % 4 == 0 && (jahr % 100 != 0 || jahr % 400 == 0);
    let tage = [
        31,
        if schalt { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1901..=2099).contains(&jahr)
        || !(1..=12).contains(&monat)
        || !(1..=tage[(monat - 1) as usize]).contains(&tag)
        || stunde > 23
        || min > 59
    {
        return Err("Ungültiges Kalenderdatum oder ungültige Ortszeit.".into());
    }
    let ordinal = tage[..monat as usize - 1].iter().sum::<i32>() + tag;
    let utc = if let Some(n) = offset {
        if !(-720..=840).contains(&n) {
            return Err("UTC-Versatz prüfen.".into());
        }
        n
    } else {
        if jahr < 1996 {
            return Err("Für frühere Jahre den UTC-Versatz ausdrücklich eingeben.".into());
        }
        let j = jahr - 1;
        let sonntag =
            |m: usize| 31 - (j + j / 4 - j / 100 + j / 400 + tage[..m].iter().sum::<i32>()) % 7;
        let maerz = sonntag(3);
        let oktober = sonntag(10);
        if monat == 3 && tag == maerz && stunde == 2 {
            return Err("Diese Stunde entfällt bei der Umstellung auf Sommerzeit.".into());
        }
        let sommer = (monat, tag, stunde) >= (3, maerz, 3)
            && (monat, tag, stunde) < (10, oktober, if zweite { 2 } else { 3 });
        if sommer {
            120
        } else {
            60
        }
    };
    let minuten = f64::from(stunde * 60 + min);
    let gamma = std::f64::consts::TAU / f64::from(tage.iter().sum::<i32>())
        * (f64::from(ordinal - 1) + (minuten - 720.) / 1440.);
    Ok((gamma, minuten, utc))
}
/// Höhenwinkel aus dem zyklischen JRC-Profil in geographischer Azimutrichtung.
fn horizont(m: &Modell, azimut: f64) -> Option<f64> {
    let p = &m.ort.as_ref()?["fernhorizont"]["nord_hoehe_grad"];
    let mut ring: Vec<[f64; 2]> = serde_json::from_value(p.clone()).ok()?;
    if !(12..=720).contains(&ring.len())
        || ring
            .iter()
            .any(|&[a, h]| !(0. ..360.).contains(&a) || !(-15. ..=90.).contains(&h))
    {
        return None;
    }
    let [a, h] = ring[0];
    ring.push([a + 360., h]);
    if ring
        .windows(2)
        .any(|p| p[1][0] <= p[0][0] || p[1][0] - p[0][0] > 30.001)
    {
        return None;
    }
    let winkel = if azimut < a { azimut + 360. } else { azimut };
    let p = ring
        .windows(2)
        .find(|p| winkel >= p[0][0] && winkel <= p[1][0])?;
    Some(p[0][1] + (p[1][1] - p[0][1]) * (winkel - p[0][0]) / (p[1][0] - p[0][0]))
}
impl Studie {
    pub fn pruefen(&self) -> Result<(), String> {
        if let Some(o) = &self.manuell {
            if !(-90. ..=90.).contains(&o.breite)
                || !(-180. ..=180.).contains(&o.laenge)
                || !(-360. ..=360.).contains(&o.nord_grad)
                || o.beleg.trim().is_empty()
                || o.beleg.len() > 4096
            {
                return Err("Breite, Länge, geographische Nordrichtung und Beleg angeben.".into());
            }
        }
        zeitpunkt(
            &self.zeit,
            self.zweite_stunde,
            self.manuell.as_ref().and_then(|o| o.utc_minuten),
        )?;
        let mut ids = std::collections::BTreeSet::new();
        if self.korrekturen.len() > 512
            || self.korrekturen.iter().any(|k| {
                k.beleg.trim().is_empty()
                    || k.id.is_empty()
                    || !ids.insert(&k.id)
                    || k.ausblenden == k.dach_z.is_some()
                    || k.dach_z.is_some_and(|z| !z.is_finite() || z.abs() > 10000.)
            })
        {
            return Err("Jede Änderung am Umgebungsmodell braucht eine eindeutige Kennung, Höhe oder Ausschluss und einen Beleg.".into());
        }
        Ok(())
    }
    pub fn ort(&self, m: &Modell) -> Result<Ort, String> {
        if let Some(p) = &self.manuell {
            return Ok(p.clone());
        }
        let l=m.lage.as_ref().ok_or("Bitte Gebäude und Nordrichtung unter Lage zuordnen oder den Standort manuell eintragen.")?;
        let [laenge, breite] = m
            .ort
            .as_ref()
            .and_then(|o| serde_json::from_value::<[f64; 2]>(o["treffer"]["wgs84"].clone()).ok())
            .ok_or("Geographische Koordinaten fehlen. Standort eingeben oder Adresse prüfen.")?;
        if !(6. ..=15.).contains(&laenge) || !(40. ..=55.).contains(&breite) {
            return Err("Standort außerhalb der unterstützten Kartenlage. Norden und Koordinaten manuell eintragen.".into());
        }
        // Meridianstreifenkonvergenz im Bezugsgebiet UTM 32N.
        let gamma = ((laenge - 9.).to_radians().tan() * breite.to_radians().sin())
            .atan()
            .to_degrees();
        Ok(Ort {
            breite,
            laenge,
            nord_grad: -l.winkel - gamma,
            utc_minuten: None,
            beleg: format!(
                "Hausnummer · UTM 32N · Drehung {:.3}° · Meridiankonvergenz ca. {gamma:.3}°",
                l.winkel
            ),
        })
    }
    pub fn stand(&self, m: &Modell) -> Result<Sonnenstand, String> {
        self.pruefen()?;
        let ort = self.ort(m)?;
        let (g, minuten, utc) = zeitpunkt(&self.zeit, self.zweite_stunde, ort.utc_minuten)?;
        let eq = 229.18
            * (0.000075 + 0.001868 * g.cos()
                - 0.032077 * g.sin()
                - 0.014615 * (2. * g).cos()
                - 0.040849 * (2. * g).sin());
        let delta = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2. * g).cos()
            + 0.000907 * (2. * g).sin()
            - 0.002697 * (3. * g).cos()
            + 0.00148 * (3. * g).sin();
        let h = ((minuten + eq + 4. * ort.laenge - f64::from(utc)) * 0.25 - 180.).to_radians();
        let lat = ort.breite.to_radians();
        let ost = -delta.cos() * h.sin();
        let sued = lat.sin() * delta.cos() * h.cos() - lat.cos() * delta.sin();
        let z = lat.sin() * delta.sin() + lat.cos() * delta.cos() * h.cos();
        let azimut_grad = ost.atan2(-sued).to_degrees().rem_euclid(360.);
        let hoehe_grad = z.clamp(-1., 1.).asin().to_degrees();
        let (s, c) = (azimut_grad + ort.nord_grad).to_radians().sin_cos();
        let b = ost.hypot(sued);
        let fernhorizont_grad = if self.manuell.is_none() {
            horizont(m, azimut_grad)
        } else {
            None
        };
        Ok(Sonnenstand {
            ort,
            ortszeit: self.zeit.clone(),
            utc_minuten: utc,
            azimut_grad,
            hoehe_grad,
            fernhorizont_grad,
            ferne_aktiv: self.horizont,
            strahl: [b * s, -b * c, z],
        })
    }
}
