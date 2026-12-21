//! Registrierungen gehören zur nummerierten Quelle und genau einer Modellgeometrie.
//! Weder ein sprachlicher Vorschlag noch eine Zeichnungsänderung kann sie bestätigen.
use super::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

mod blick;
mod versatz;
pub type Welt = [f64; 3];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Serie {
    pub basis: String,
    pub stand: String,
    pub lauf: String,
    pub bilder: Vec<Bild>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verbindungen: Vec<Verbindung>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bildpunkte_von: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kontrollgrund: Option<String>,
    pub korrekturen: Vec<Korrektur>,
    pub offen: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bild {
    pub bild: usize,
    pub sha: String,
    pub zeit: Option<String>,
    pub pixel: [usize; 2],
    pub befund: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gelaende: Option<Standhoehe>,
    pub marken: Vec<Marke>,
    pub projektion: Option<Projektion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linien: Vec<Linie>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vorher: Vec<Linie>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Standhoehe {
    pub stand: String,
    pub fest: bool,
    pub modellnull_m: f64,
    pub boden_m: f64,
    pub ueber_boden_m: f64,
    pub raster_m: f64,
}
/// Der Sampson-Abstand der zurückgehaltenen Merkmalskorrespondenzen
/// kontrolliert zwei Standpunkte unabhängig von den vom KI-Agenten benannten Ecken.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verbindung {
    pub bilder: [usize; 2],
    pub passpaare: usize,
    pub kontrollpaare: usize,
    pub vorher_px: f64,
    pub nachher_px: f64,
    pub grenze_px: f64,
    pub gemeinsam: bool,
    pub konsistent: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projektion {
    /// Projektion aus SURVEY-XYZ in entzerrungsfreie Bildpixel, Zeile 3 ist die Tiefe.
    pub matrix: [[f64; 4]; 3],
    pub standort: Option<Welt>,
    pub brennweite_px: Option<f64>,
    pub optik: String,
    /// Reine Ebenenprojektion. Keine Abbildung von Punkten außerhalb der Ebene.
    pub ebene: Option<[f64; 4]>,
    pub passpunkte: usize,
    pub rms_px: f64,
    pub kontrollen: usize,
    pub kontrolle_px: Option<f64>,
    pub belastbar: bool,
    pub spannweite: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marke {
    pub id: String,
    pub ecke: usize,
    pub xyz: Welt,
    pub uv: Punkt,
    pub rolle: String,
    pub genutzt: bool,
    pub rest_px: Option<f64>,
    pub quelle: String,
}
impl Marke {
    pub(crate) fn vom_agenten(&self) -> bool {
        matches!(self.quelle.as_str(), "KI-Agent" | crate::ki::ALTE_MARKE) // alte Bildmarken
    }
}

/// Normalisierte Bildkoordinaten in Zehntausendsteln. Nur sichtbare Abschnitte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Linie(pub String, pub [u16; 4]);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Korrektur {
    pub id: String,
    pub kante: String,
    pub bilder: Vec<usize>,
    /// Station, Breite, Brüstung, lichte Höhe ab lokalem Wandfuß.
    pub alt: [f64; 4],
    pub neu: [f64; 4],
    pub abweichung: f64,
    pub streuung: f64,
    pub unsicherheit: f64,
    pub blickwinkel_grad: Option<f64>,
    pub pruefung: Vec<Kontrolle>,
    #[serde(default)]
    pub angewandt: bool,
    #[serde(default)]
    pub beleg: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kontrolle {
    pub bild: usize,
    pub vorher_px: f64,
    pub nachher_px: f64,
    pub kantentreffer: f64,
    pub lage: f64,
}

impl Projektion {
    pub fn tiefenpunkt(&self, p: Welt) -> Welt {
        self.matrix
            .map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3])
    }
    pub fn bild(&self, p: Welt, pixel: [usize; 2]) -> Option<Punkt> {
        if self
            .ebene
            .is_some_and(|[x, y, z, d]| (x * p[0] + y * p[1] + z * p[2] + d).abs() > 1e-4)
        {
            return None;
        }
        let [x, y, t] = self.tiefenpunkt(p);
        (t > 1e-6).then_some([x / t / pixel[0] as f64, y / t / pixel[1] as f64])
    }
}

impl Bild {
    pub fn titel(&self) -> String {
        match &self.projektion {
            None => format!("#{} · Standpunkt offen", self.bild),
            Some(p) => format!(
                "#{} · {}{} · {:.1} px · {}",
                self.bild,
                if p.standort.is_some() { "3D" } else { "Ebene" },
                if p.belastbar { "" } else { " vorläufig" },
                p.rms_px,
                p.kontrolle_px
                    .map_or("Kontrolle offen".into(), |x| format!("Kontrolle {x:.1} px"))
            ),
        }
    }
}

pub fn stand(m: &Modell) -> String {
    // Nur geometrisch wirksame Angaben. Ein neuer Kommentar entwertet die Aufnahme nicht.
    let mut h = Sha256::new();
    macro_rules! hash {
        ($v:expr) => {
            h.update(serde_json::to_vec(&$v).unwrap_or_default());
        };
    }
    hash!(m.id);
    hash!(m.einheit);
    for e in &m.ebenen {
        hash!((e.z, e.hoehe, &e.kontur, &e.aufbau));
    }
    for w in &m.waende {
        hash!((&w.id, w.ebene, &w.staffel, w.a, w.b, w.dicke, w.hoehe));
        for o in &w.oeffnungen {
            hash!((
                &o.id,
                &o.art,
                o.ab,
                o.breite,
                o.bruestung,
                o.hoehe,
                &o.weiter_in
            ));
        }
    }
    hash!(m.staffeln);
    hash!(m.wandfugen);
    hash!(m.treppen);
    hash!(m.teilgeschosse);
    hash!(m.decke);
    hash!(m.daecher);
    hash!(m.flaechen);
    hash!(m.ausbau);
    hash!(m.bildbezuege);
    format!("{:x}", h.finalize())
}
/// Der Geländebezug kann sich bei unveränderten Bildecken ändern. Damit
/// bleibt eine Neuberechnung mit denselben Marken möglich, während das
/// bisherige Prüfergebnis nur noch als Archivstand gilt.
pub fn kontrollgrund(m: &Modell) -> String {
    let mut h = Sha256::new();
    h.update(
        serde_json::to_vec(&(&m.lage, m.ort.as_ref().and_then(|o| o.get("hoehen"))))
            .unwrap_or_default(),
    );
    format!("{:x}", h.finalize())
}
impl Serie {
    pub fn aktuell(&self, m: &Modell) -> bool {
        self.stand == stand(m)
            && self.kontrollgrund.as_ref().map_or_else(
                || self.bilder.iter().all(|b| b.gelaende.is_none()) && m.lage.is_none(),
                |h| *h == kontrollgrund(m),
            )
    }
    pub fn aufrufe<'a>(&self, m: &'a Modell) -> Vec<&'a agentenlauf::Aufruf> {
        let mut aufrufe = m
            .protokoll
            .iter()
            .rev()
            .find(|p| p.id == self.lauf)
            .into_iter()
            .flat_map(|p| &p.aufrufe)
            .collect::<Vec<_>>();
        if let Some(id) = &self.bildpunkte_von {
            if !aufrufe.iter().any(|a| &a.id == id) {
                if let Some(p) = m
                    .protokoll
                    .iter()
                    .flat_map(|p| &p.aufrufe)
                    .find(|a| a.schritt == "Bildpunkte" && &a.id == id)
                {
                    aufrufe.insert(0, p);
                }
            }
        }
        aufrufe
    }
}
impl Modell {
    pub fn kamerabild(&self, n: usize) -> Option<(&Serie, &Bild)> {
        self.kameralaeufe
            .iter()
            .rev()
            .find_map(|s| Some((s, s.bilder.iter().find(|b| b.bild == n)?)))
    }
    pub(super) fn kameras_pruefen(&self) -> Result<(), String> {
        if self.kameralaeufe.is_empty() {
            return Ok(());
        }
        let alle = bildbezug::bildfolge(&self.quellen);
        let pruefwert = |s: &str| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit());
        for serie in &self.kameralaeufe {
            let mut nummern = BTreeSet::new();
            if !pruefwert(&serie.stand)
                || !pruefwert(&serie.basis)
                || serie.kontrollgrund.as_ref().is_some_and(|h| !pruefwert(h))
                || serie.lauf.trim().is_empty()
                || serie.bilder.len() > agentenlauf::MAX_BILDER
            {
                return Err("Bildabgleich ohne eindeutigen Modellstand.".into());
            }
            for b in &serie.bilder {
                if !nummern.insert(b.bild)
                    || b.bild == 0
                    || alle
                        .get(b.bild - 1)
                        .is_none_or(|a| a.sha != b.sha || a.zeit != b.zeit)
                    || b.pixel.iter().any(|&v| v == 0 || v > 100000)
                    || b.marken.len() > 2048
                    || b.marken.iter().any(|m| {
                        m.uv.iter().any(|u| !(0.0..=1.0).contains(u))
                            || m.xyz.iter().any(|x| x.abs() > 1e6)
                            || m.id.is_empty()
                    })
                    || b.linien.len() + b.vorher.len() > 8000
                    || b.linien
                        .iter()
                        .chain(&b.vorher)
                        .any(|l| l.1.iter().any(|&u| u > 10000))
                {
                    return Err(format!(
                        "Bild #{} · Quellenbezug, Pixel oder Lage der Bildmarken prüfen.",
                        b.bild
                    ));
                }
                if let Some(h) = &b.gelaende {
                    if b.projektion.as_ref().is_none_or(|p| {
                        p.standort.is_none_or(|v| {
                            (v[2] + h.modellnull_m - h.boden_m - h.ueber_boden_m).abs() > 1e-6
                        }) || p.belastbar && h.ueber_boden_m <= 0.
                    }) || !(0.1..=4.).contains(&h.raster_m)
                    {
                        return Err(format!("Bild #{} · Geländevergleich unplausibel.", b.bild));
                    }
                }
                if let Some(p) = &b.projektion {
                    if p.standort.is_some() == p.ebene.is_some()
                        || p.standort.is_some() != p.brennweite_px.is_some()
                        || p.rms_px < 0.
                        || p.passpunkte < 4
                        || p.kontrolle_px.is_some() != (p.kontrollen > 0)
                        || p.belastbar && p.kontrollen < 2
                        || p.matrix
                            .iter()
                            .flatten()
                            .any(|n| !n.is_finite() || n.abs() > 1e12)
                    {
                        return Err(format!("Bild #{} · Kameralösung ungültig.", b.bild));
                    }
                }
            }
            let mut paare = BTreeSet::new();
            for v in &serie.verbindungen {
                let [a, b] = v.bilder;
                if a >= b
                    || !paare.insert((a, b))
                    || [a, b].iter().any(|n| {
                        !serie.bilder.iter().any(|p| {
                            p.bild == *n
                                && p.projektion.as_ref().is_some_and(|p| p.standort.is_some())
                        })
                    })
                    || v.passpaare < 12
                    || v.kontrollpaare < 6
                    || ![v.vorher_px, v.nachher_px, v.grenze_px]
                        .iter()
                        .all(|e| e.is_finite() && *e >= 0.)
                    || v.grenze_px <= 0.
                    || v.konsistent && v.nachher_px > v.grenze_px
                {
                    return Err("Bildpaar ohne vollständige Gegenprüfung.".into());
                }
            }
            for v in &serie.korrekturen {
                v.pruefen(serie)?;
            }
        }
        Ok(())
    }
}
impl Korrektur {
    pub fn pruefen(&self, s: &Serie) -> Result<(), String> {
        let mut original = BTreeSet::new();
        let kameras = self
            .bilder
            .iter()
            .filter(|n| {
                s.bilder.iter().any(|b| {
                    b.bild == **n && b.projektion.as_ref().is_some_and(|p| p.standort.is_some())
                })
            })
            .count();
        if kameras < 2
            || !self
                .blickwinkel_grad
                .is_some_and(|w| (3.0..=180.).contains(&w))
            || s.verbindungen
                .iter()
                .any(|p| !p.konsistent && p.bilder.iter().all(|n| self.bilder.contains(n)))
            || self.pruefung.len() != self.bilder.len()
            || !matches!(
                self.kante.as_str(),
                "Brüstung" | "Sturz" | "Anfang" | "Ende"
            )
            || self.bilder.iter().any(|&n| {
                s.bilder.iter().find(|b| b.bild == n).is_none_or(|b| {
                    !original.insert((&b.sha, &b.zeit))
                        || b.projektion.as_ref().is_none_or(|p| !p.belastbar)
                        || b.marken.iter().any(|a| a.id == self.id && a.genutzt)
                        || b.marken
                            .iter()
                            .filter(|a| a.id == self.id && a.rolle == "Ziel" && a.vom_agenten())
                            .count()
                            < 2
                        || !self.pruefung.iter().any(|q| {
                            q.bild == n
                                && q.nachher_px >= 0.
                                && q.nachher_px < q.vorher_px
                                && q.kantentreffer >= 0.5
                        })
                })
            })
            || self.unsicherheit <= 0.
            || self.abweichung.abs() <= self.unsicherheit
            || self.streuung < 0.
            || self.neu.iter().any(|x| !x.is_finite() || *x < 0.)
            || self.neu[1] <= 0.
            || self.neu[3] <= 0.
        {
            return Err(format!("{} · Für diese Korrektur fehlen getrennte, geprüfte Blickwinkel oder die Bildabweichung wird nicht kleiner.",self.id));
        }
        Ok(())
    }
}

pub fn bericht(m: &Modell) -> Value {
    if m.kameralaeufe.is_empty() {
        return json!([]);
    }
    let hash = stand(m);
    let ort = kontrollgrund(m);
    json!(m.kameralaeufe.iter().map(|s|json!({
        "aktuell":s.stand==hash && s.kontrollgrund.as_ref().map_or_else(||s.aktuell(m),|h|*h==ort),
        "aufrufe":s.aufrufe(m),"gemeinsamerVersatz":s.versatz(),"zielblicke":s.zielblicke(),"bildabgleich":s,"einheit":m.einheit,"masskontrolle":false,
        "hinweis":"Bildrest in Pixeln am orientierten Bild. Prüfung an zurückgehaltenen Ecken. Die Rückprojektion auf die Wandachse oder bekannte Außenfläche ist eine Modellkorrektur, keine örtliche Messung."
    })).collect::<Vec<_>>())
}

#[derive(Serialize, Clone)]
pub struct Rahmen {
    pub id: String,
    pub art: String,
    pub wand: usize,
    pub loch: Option<usize>,
    /// Von oben A nach oben B, unten B und unten A.
    pub ecken: [Welt; 4],
    pub aussen: Option<Punkt>,
    pub laenge: f64,
    pub lage: [f64; 4],
    pub teil: String,
    pub seite: String,
    pub aenderbar: bool,
    pub dicke: Option<f64>,
    pub bildhinweis: String,
}
impl Rahmen {
    pub fn werte(&self) -> Value {
        let r = |q: Welt| q.map(|x| (x * 1000.).round() / 1000.);
        json!([
            self.id,
            self.art,
            r(self.ecken[3]),
            r(self.ecken[2]),
            r(self.ecken[0])[2],
            self.seite,
            self.bildhinweis
        ])
    }
}
pub fn rahmen(m: &Modell) -> Vec<Rahmen> {
    let mut result = Vec::new();
    let platten: Vec<_> = (0..m.ebenen.len())
        .map(|k| m.platten(k).unwrap_or_default())
        .collect();
    for (i, w) in m.waende.iter().enumerate() {
        let (Some(z), Some(h)) = (m.wandfuss(w), m.wandhoehe(w)) else {
            continue;
        };
        let l = w.laenge();
        let mut neu = |loch: Option<usize>,
                       id: &str,
                       art: &str,
                       lage: [f64; 4],
                       quelle: &str,
                       aenderbar: bool| {
            let [ab, b, br, h] = lage;
            let aussen = raum::schatten::aussenseite(w, ab, b, &platten[w.ebene]);
            let seite = aussen.map_or("", |[x, y]| {
                if x * (w.a[1] - w.b[1]) + y * (w.b[0] - w.a[0]) > 0. {
                    "A"
                } else {
                    "B"
                }
            });
            let punkt = |s: f64, v: f64| {
                let p = w.punkt(s);
                let d = w.dicke.unwrap_or(0.) * 0.5;
                let [x, y] = aussen.unwrap_or([0., 0.]);
                [p[0] + x * d, p[1] + y * d, z + v]
            };
            let ecken = [
                punkt(ab, br + h),
                punkt(ab + b, br + h),
                punkt(ab + b, br),
                punkt(ab, br),
            ];
            result.push(Rahmen {
                id: id.to_string(),
                art: art.to_string(),
                wand: i,
                loch,
                ecken,
                aussen,
                laenge: l,
                lage,
                seite: seite.to_string(),
                aenderbar,
                dicke: w.dicke,
                teil: w.staffel.clone(),
                bildhinweis: quelle.chars().take(105).collect(),
            });
        };
        neu(None, &w.id, "Wand", [0., l, 0., h], &w.quelle, false);
        for (j, o) in w.oeffnungen.iter().enumerate() {
            if let Some((br, hoehe)) = o.bruestung.zip(o.hoehe) {
                let frei = !w.fixiert
                    && o.weiter_in.is_empty()
                    && o.anschlag.is_none()
                    && !o.plan_als_tuer
                    && matches!(o.art.as_str(), "Fenster" | "Tür")
                    && !m
                        .fensterbuch
                        .iter()
                        .any(|e| e.enthaelt(&o.id) && e.befund == "Aufmaß");
                neu(
                    Some(j),
                    &o.id,
                    &o.art,
                    [o.ab, o.breite, br, hoehe],
                    &o.quelle,
                    frei,
                );
            }
        }
    }
    result
}
