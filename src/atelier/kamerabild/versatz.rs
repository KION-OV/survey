//! Gemeinsame Bildabweichung benachbarter Felder erkennen. Eine Abweichung
//! in Pixeln belegt noch keine neue räumliche Position des Wandstücks.
use super::{Bild, Korrektur, Punkt, Serie};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize)]
pub struct Versatz {
    pub bild: usize,
    pub ziel: String,
    pub weitere: Vec<String>,
    /// Projektion minus Beobachtung, nach rechts und nach unten positiv.
    pub versatz_px: Punkt,
    pub ecken: usize,
}

impl Versatz {
    pub fn hinweis(&self) -> String {
        let [x, y] = self.versatz_px;
        let lage = if x.abs() >= y.abs() {
            format!(
                "{:.1} px zu weit {}",
                x.abs(),
                if x >= 0. { "rechts" } else { "links" }
            )
        } else {
            format!(
                "{:.1} px zu {}",
                y.abs(),
                if y >= 0. { "tief" } else { "hoch" }
            )
        };
        format!("#{} · {} liegt im Modell im Mittel {lage}. Ähnlicher Versatz bei {}. Gemeinsame Wandlage und Bildbezug prüfen.",self.bild,self.ziel,self.weitere.join(", "))
    }
}

struct Feld<'a> {
    id: &'a str,
    ziel: bool,
    mitte: Punkt,
    fehler: Punkt,
    n: usize,
}
fn laenge([x, y]: Punkt) -> f64 {
    x.hypot(y)
}
fn ab(a: Punkt, b: Punkt) -> Punkt {
    [a[0] - b[0], a[1] - b[1]]
}
fn mittel(a: &[Punkt]) -> Punkt {
    [0, 1].map(|i| a.iter().map(|p| p[i]).sum::<f64>() / a.len() as f64)
}

impl Bild {
    pub fn versatz(&self) -> Vec<Versatz> {
        let Some(p) = self
            .projektion
            .as_ref()
            .filter(|p| p.standort.is_some() && p.belastbar)
        else {
            return vec![];
        };
        let groesse = self.pixel.map(|x| x as f64);
        let d = laenge(groesse);
        let pixel = |q: Punkt| [q[0] * groesse[0], q[1] * groesse[1]];
        let schwelle = (0.008 * d)
            .max(2.5 * p.rms_px)
            .max(2.5 * p.kontrolle_px.unwrap_or_default());
        let mut gruppen = BTreeMap::<&str, Vec<_>>::new();
        for q in &self.marken {
            if q.quelle == "Astra" {
                gruppen.entry(&q.id).or_default().push(q);
            }
        }
        let mut felder = vec![];
        for (id, qs) in gruppen {
            if qs.len() < 2 || qs.iter().any(|q| q.genutzt) {
                continue;
            }
            let ort = qs.iter().map(|q| pixel(q.uv)).collect::<Vec<_>>();
            let rest = qs
                .iter()
                .filter_map(|q| Some(pixel(ab(p.bild(q.xyz, self.pixel)?, q.uv))))
                .collect::<Vec<_>>();
            if rest.len() != qs.len() {
                continue;
            }
            let fehler = mittel(&rest);
            let betrag = laenge(fehler);
            if betrag < schwelle
                || betrag > d * 0.4
                || rest.iter().any(|r| laenge(ab(*r, fehler)) > betrag * 0.45)
            {
                continue;
            }
            felder.push(Feld {
                id,
                ziel: qs.iter().all(|q| q.rolle == "Ziel"),
                mitte: mittel(&ort),
                fehler,
                n: qs.len(),
            });
        }
        let mut result = vec![];
        for feld in felder.iter().filter(|f| f.ziel) {
            let mut weitere = vec![];
            for q in &felder {
                if feld.id == q.id {
                    continue;
                }
                let delta = ab(q.mitte, feld.mitte);
                if laenge(delta) < 0.02 * d
                    || laenge(delta) > 0.6 * d
                    || delta[0].abs().min(delta[1].abs()) > 0.13 * d
                {
                    continue;
                }
                if laenge(ab(q.fehler, feld.fehler))
                    <= laenge(feld.fehler).min(laenge(q.fehler)) * 0.4
                {
                    weitere.push(q.id.to_owned());
                }
            }
            if !weitere.is_empty() {
                result.push(Versatz {
                    bild: self.bild,
                    ziel: feld.id.to_owned(),
                    weitere,
                    versatz_px: feld.fehler,
                    ecken: feld.n,
                });
            }
        }
        result
    }
}
impl Serie {
    pub fn versatz(&self) -> Vec<Versatz> {
        self.bilder.iter().flat_map(Bild::versatz).collect()
    }
    /// Nur die betroffene Kantenrichtung blockieren. Verschobene Laibungen
    /// schließen eine unabhängig sichtbare Brüstungskorrektur nicht aus.
    pub fn gemeinsamer_fehler(&self, k: &Korrektur, werte: &[Versatz]) -> bool {
        let kanten = match k.kante.as_str() {
            "Sturz" => [0, 1],
            "Brüstung" => [2, 3],
            "Anfang" => [3, 0],
            "Ende" => [1, 2],
            _ => return false,
        };
        let mut bilder = BTreeMap::<&str, BTreeSet<usize>>::new();
        for v in werte
            .iter()
            .filter(|v| v.ziel == k.id && k.bilder.contains(&v.bild))
        {
            let Some(b) = self.bilder.iter().find(|q| q.bild == v.bild) else {
                continue;
            };
            let ecke = |n| {
                b.marken
                    .iter()
                    .find(|q| q.id == k.id && q.rolle == "Ziel" && q.ecke == n)
                    .map(|q| [q.uv[0] * b.pixel[0] as f64, q.uv[1] * b.pixel[1] as f64])
            };
            let [Some(a), Some(b)] = kanten.map(ecke) else {
                continue;
            };
            let [dx, dy] = ab(a, b);
            let [x, y] = v.versatz_px;
            if (dx * y - dy * x).abs() <= 0.6 * dx.hypot(dy) * x.hypot(y) {
                continue;
            }
            for id in &v.weitere {
                let merkmal = bilder.entry(id).or_default();
                merkmal.insert(v.bild);
                if merkmal.len() >= 2 {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Marke, Projektion};
    use super::*;

    #[test]
    fn gleiche_abweichung_in_der_fensterachse_schuetzt_die_betroffene_kante() {
        let bild = |nr| {
            let mut marken = vec![];
            for (id, y, rolle) in [("Unten", 0.6, "Ziel"), ("Oben", 0.3, "Passpunkt")] {
                for (ecke, [x, y]) in [[0.3, y], [0.5, y], [0.5, y + 0.1], [0.3, y + 0.1]]
                    .into_iter()
                    .enumerate()
                {
                    marken.push(Marke {
                        id: id.into(),
                        ecke,
                        xyz: [x + 0.03, y, 1.],
                        uv: [x, y],
                        rolle: rolle.into(),
                        genutzt: false,
                        rest_px: Some(30.),
                        quelle: "Astra".into(),
                    });
                }
            }
            Bild {
                bild: nr,
                sha: format!("{nr:064}"),
                zeit: None,
                pixel: [1000, 1000],
                befund: String::new(),
                gelaende: None,
                marken,
                linien: vec![],
                vorher: vec![],
                projektion: Some(Projektion {
                    matrix: [[1000., 0., 0., 0.], [0., 1000., 0., 0.], [0., 0., 1., 0.]],
                    standort: Some([0.; 3]),
                    brennweite_px: Some(1000.),
                    optik: String::new(),
                    ebene: None,
                    passpunkte: 15,
                    rms_px: 1.,
                    kontrollen: 4,
                    kontrolle_px: Some(1.),
                    belastbar: true,
                    spannweite: 0.3,
                }),
            }
        };
        let mut s = Serie {
            basis: String::new(),
            stand: String::new(),
            lauf: String::new(),
            bilder: vec![bild(1), bild(2)],
            verbindungen: vec![],
            bildpunkte_von: None,
            kontrollgrund: None,
            korrekturen: vec![],
            offen: vec![],
        };
        let mut k = Korrektur {
            id: "Unten".into(),
            kante: "Anfang".into(),
            bilder: vec![1, 2],
            alt: [0.; 4],
            neu: [0.; 4],
            abweichung: 0.,
            streuung: 0.,
            unsicherheit: 0.,
            blickwinkel_grad: None,
            pruefung: vec![],
            angewandt: false,
            beleg: String::new(),
        };
        let v = s.versatz();
        assert_eq!(v.len(), 2);
        assert!(s.gemeinsamer_fehler(&k, &v));
        k.kante = "Brüstung".into();
        assert!(!s.gemeinsamer_fehler(&k, &v));
        s.bilder[1].projektion.as_mut().unwrap().belastbar = false;
        k.kante = "Anfang".into();
        assert!(!s.gemeinsamer_fehler(&k, &s.versatz()));
    }
}
