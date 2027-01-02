//! Gemeinsame, im Messprotokoll belegte Kamera. Keine Schätzung einer
//! fehlenden Brennweite oder Verzeichnung aus den Kontrollpunkten.
use super::*;
use crate::{
    design::WARNUNG,
    sprache::{satz, t},
};

const FEHLER: &str = "Kalibrierprotokoll, Bildformat und radiale Korrektur prüfen.";
const ABWEICHUNG: &str = "Die vorgegebene Kalibrierung wurde verändert.";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub(super) struct Eingabe {
    beleg: String,
    werte: [String; 9],
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Kamera {
    source: String,
    image_px: [usize; 2],
    sensor_mm: [f64; 2],
    focal_mm: f64,
    principal_mm: [f64; 2],
    correction_mm: [f64; 2],
}

fn eindeutig([a, b, r]: [f64; 3]) -> bool {
    if !(0. < r && r < 20. && a.is_finite() && b.is_finite()) {
        return false;
    }
    let ende = r * r;
    let extrem = if b > 0. {
        (-0.3 * a / b).clamp(0., ende)
    } else {
        0.
    };
    [ende, extrem].into_iter().all(|x| {
        let ableitung = 1. + x * (3. * a + 5. * b * x);
        ableitung.is_finite() && ableitung > 1e-6
    })
}

impl Kamera {
    fn numerisch(&self) -> Resultat<([f64; 4], [f64; 3])> {
        let [w, h] = self.sensor_mm;
        let [x, y] = self.principal_mm;
        let [u, v] = self.image_px;
        let f = self.focal_mm;
        let [a, b] = self.correction_mm;
        if !auftrag::kennung(&self.source)
            || !(0.01..=1000.).contains(&w)
            || !(0.01..=1000.).contains(&h)
            || !(16..=100000).contains(&u)
            || !(16..=100000).contains(&v)
            || !(0. < x && x < w && 0. < y && y < h && 0. < f && f <= 10000.)
        {
            return Err(FEHLER.into());
        }
        let scale = (2000. / (u.max(v) as f64)).min(1.);
        let (sx, sy) = (scale * (u as f64) / w, scale * (v as f64) / h);
        let correction = [
            a * f.powi(2),
            b * f.powi(4),
            x.max(w - x).hypot(y.max(h - y)) / f,
        ];
        if !eindeutig(correction) {
            return Err(FEHLER.into());
        }
        Ok(([f * sx, f * sy, x * sx, y * sy], correction))
    }
}
impl Eingabe {
    pub(super) fn lesen(&self) -> Resultat<Value> {
        let wert = |i: usize| {
            self.werte[i]
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or(FEHLER)
        };
        let px = |i: usize| self.werte[i].trim().parse::<usize>().map_err(|_| FEHLER);
        let k = Kamera {
            source: self.beleg.trim().into(),
            image_px: [px(0)?, px(1)?],
            sensor_mm: [wert(2)?, wert(3)?],
            focal_mm: wert(4)?,
            principal_mm: [wert(5)?, wert(6)?],
            correction_mm: [wert(7)?, wert(8)?],
        };
        k.numerisch()?;
        Ok(json!(k))
    }

    fn zeigen(&mut self, ui: &mut Ui) {
        ui.small(t("Für alle ausgewählten Bilder und Videobilder muss dasselbe Protokoll gelten. Originalgröße nach Ausrichtung. Ursprung oben links, Y nach unten."));
        field(ui, "Bezeichnung des Kalibrierprotokolls", &mut self.beleg);
        let felder = [
            ("Originalgröße in Pixeln", 0, Some(1)),
            ("Aktives Bildformat in mm", 2, Some(3)),
            ("Kammerkonstante c in mm", 4, None),
            ("Bildhauptpunkt x₀ und y₀ in mm", 5, Some(6)),
            ("Korrektur K₁ in mm⁻² und K₂ in mm⁻⁴", 7, Some(8)),
        ];
        for (titel, a, b) in felder {
            ui.label(t(titel));
            ui.horizontal_wrapped(|ui| {
                for n in [Some(a), b].into_iter().flatten() {
                    ui.add(
                        TextEdit::singleline(&mut self.werte[n])
                            .desired_width(104.)
                            .hint_text(t([
                                "Breite", "Höhe", "Breite", "Höhe", "c", "x₀", "y₀", "K₁", "K₂",
                            ][n])),
                    );
                }
            });
        }
        ui.small(t("Korrektur vom gemessenen zum idealen Radius in mm. Beide Koeffizienten ausdrücklich eintragen. Nur für zentrierte, radial korrigierbare Objektive."));
        ui.monospace("r′ = r + K₁ r³ + K₂ r⁵");
        if self.lesen().is_err() {
            ui.colored_label(WARNUNG, t(FEHLER));
        } else {
            ui.label(satz!("Feste Kalibrierung · {}", self.beleg.trim()));
        }
    }
}
pub(super) fn eingabe(ui: &mut Ui, quelle: &mut Option<Eingabe>) {
    let mut aktiv = quelle.is_some();
    if ui
        .checkbox(
            &mut aktiv,
            t("Kalibrierprotokoll verwenden und Kamerawerte festhalten"),
        )
        .changed()
    {
        *quelle = aktiv.then(Eingabe::default);
    }
    if let Some(q) = quelle {
        ui.group(|ui| q.zeigen(ui));
    }
}

fn identisch<const N: usize>(v: &Value, werte: [f64; N]) -> bool {
    v.as_array().is_some_and(|x| {
        x.len() == N
            && x.iter().zip(werte).all(|(n, soll)| {
                n.as_f64()
                    .is_some_and(|ist| (ist - soll).abs() <= 1.0e-9 * (1. + soll.abs()))
            })
    })
}

pub(super) fn pruefen(g: &Value, files: &[Value]) -> Resultat<()> {
    let kameras = g["cameras"].as_object();
    let Some(spec) = g.get("knownCamera") else {
        if kameras.is_some_and(|k| k.values().any(|c| c.get("rawCorrection").is_some())) {
            return Err(ABWEICHUNG.into());
        }
        return Ok(());
    };
    let k: Kamera = serde_json::from_value(spec.clone()).map_err(|_| FEHLER)?;
    let (param, radial) = k.numerisch()?;
    let cameras = kameras.ok_or(ABWEICHUNG)?;
    if g["metric"] != false || g["sameLens"] != true || cameras.len() < 3 {
        return Err(ABWEICHUNG.into());
    }
    let [u, v] = k.image_px;
    let scale = (2000. / (u.max(v) as f64)).min(1.);
    let size = k
        .image_px
        .map(|i| (i as f64 * scale).round_ties_even() as usize);
    let mut views = BTreeMap::new();
    for file in files {
        for o in file["observations"].as_array().into_iter().flatten() {
            if let Some(name) = o["view"].as_str() {
                if o["sourceSize"] != json!(k.image_px)
                    || o["viewSize"] != json!(size)
                    || !o["scale"]
                        .as_f64()
                        .is_some_and(|s| (s - scale).abs() < 1.0e-10)
                    || !file["sha"].as_str().is_some_and(|s| !s.is_empty())
                    || views.insert(name, &file["sha"]).is_some()
                {
                    return Err(ABWEICHUNG.into());
                }
            }
        }
    }
    for c in cameras.values() {
        if c["camera"] != "PINHOLE"
            || !identisch(&c["parameters"], param)
            || !identisch(&c["rawCorrection"], radial)
            || views.remove(c["view"].as_str().ok_or(ABWEICHUNG)?) != Some(&c["sha"])
        {
            return Err(ABWEICHUNG.into());
        }
    }
    Ok(())
}

pub(super) fn rueckprojektion(v: &Value, r: f64) -> Resultat<f64> {
    let daten: [f64; 3] = serde_json::from_value(v.clone()).map_err(|_| FEHLER)?;
    if !eindeutig(daten) {
        return Err(FEHLER.into());
    }
    let [a, b, mut max] = daten;
    let ideal = |x: f64| x * (1. + x * x * (a + b * x * x));
    if r > ideal(max) + 1.0e-8 {
        return Err("Bildpunkt außerhalb des Kalibrierbereichs.".into());
    }
    if r <= 1.0e-14 {
        return Ok(1.);
    }
    let mut min = 0.;
    for _ in 0..52 {
        let mid = (min + max) * 0.5;
        if ideal(mid) < r {
            min = mid;
        } else {
            max = mid;
        }
    }
    Ok((min + max) * 0.5 / r)
}

pub(super) fn protokoll(g: &Value) -> Option<String> {
    let k: Kamera = serde_json::from_value(g.get("knownCamera")?.clone()).ok()?;
    Some(format!("Feste Kalibrierung · {} · {} × {} px · {} × {} mm · c {} mm · Hauptpunkt ({}, {}) mm ab oben links · Korrektur gemessen → ideal K₁ {} mm⁻², K₂ {} mm⁻⁴",
        k.source,k.image_px[0],k.image_px[1],k.sensor_mm[0],k.sensor_mm[1],k.focal_mm,k.principal_mm[0],k.principal_mm[1],k.correction_mm[0],k.correction_mm[1]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protokoll_bindet_bildformat_und_originalpixel() {
        let mut eingabe = Eingabe::default();
        assert!(eingabe.lesen().is_err());
        eingabe.beleg = "Prüffeld K".into();
        eingabe.werte =
            ["4000", "3000", "8", "6", "10", "4,0", "3", "0,002", "-2e-6"].map(String::from);
        let spec = eingabe.lesen().unwrap();
        let k: Kamera = serde_json::from_value(spec.clone()).unwrap();
        let (param, radial) = k.numerisch().unwrap();
        assert_eq!(param, [2500., 2500., 1000., 750.]);
        let raw: f64 = 0.36;
        let ideal = raw * (1. + 0.2 * raw.powi(2) - 0.02 * raw.powi(4));
        let correction = json!(radial);
        assert!((rueckprojektion(&correction, ideal).unwrap() * ideal - raw).abs() < 1.0e-12);
        assert!(rueckprojektion(&correction, 0.65).is_err());
        assert!(!eindeutig([-5., 5., 1.])); // beide Enden positiv, innen Faltung
        let mut g = json!({"knownCamera":spec,"metric":false,"sameLens":true,"cameras":{}});
        let mut files = vec![];
        for name in ["foto-a", "foto-b", "foto-c"] {
            let hash = sha(&name);
            files.push(json!({"sha":hash,"observations":[{"view":name,"sourceSize":[4000,3000],"viewSize":[2000,1500],"scale":0.5}]}));
            g["cameras"][name] = json!({"view":name,"sha":hash,"camera":"PINHOLE","parameters":param,"rawCorrection":radial});
        }
        pruefen(&g, &files).unwrap();
        assert!(protokoll(&g).unwrap().contains("Prüffeld K"));
        let mut abweichung = g.clone();
        abweichung["cameras"]["foto-c"]["parameters"][0] = json!(2510.);
        assert!(pruefen(&abweichung, &files).is_err());
        abweichung = g.clone();
        abweichung.as_object_mut().unwrap().remove("knownCamera");
        assert!(pruefen(&abweichung, &files).is_err());
        files[2]["observations"][0]["sourceSize"] = json!([3999, 3000]);
        assert!(pruefen(&g, &files).is_err());
        eingabe.werte[7] = "-1".into();
        assert!(eingabe.lesen().is_err());
        eingabe.werte[7].clear();
        assert!(eingabe.lesen().is_err());
    }
}
