//! Lagekontrolle mit den getrennten WCS-Oberflächen. Keine Änderung der
//! Modellkoordinaten, keine Übernahme des Geländes als CAD-Objekt.
use super::*;
use crate::atelier::lage::{umriss, Lage};
use serde::Deserialize;
pub(crate) mod plan;
pub(crate) mod umgebung;
pub(crate) mod zugang;

/// Nur eine unabhängige Gegenprobe. Die Geländehöhe wird niemals als
/// geschätzte Aufnahmehöhe oder als Zwangsbedingung in die Kamera eingerechnet.
pub(crate) fn standpunkte(m: &Modell, serie: &mut crate::atelier::kamerabild::Serie) {
    if m.einheit != "m" {
        return;
    }
    let (Some(l), Some(f), Some(ort)) = (&m.lage, Feld::lesen(m), &m.ort) else {
        return;
    };
    let fest = l.hoehenbezug.is_some();
    let abzug = l
        .hoehenbezug
        .as_ref()
        .map(|h| h.raster_z - h.modell_z)
        .or_else(|| dachvergleich::messen(m, l, false).ok().map(|v| v.versatz_m));
    let Some(abzug) = abzug else { return };
    let stand = ort["hoehen"]["befliegung"]
        .as_str()
        .or(ort["hoehen"]["datensatz"].as_str())
        .unwrap_or("Datenstand offen");
    for b in &mut serie.bilder {
        let Some(p) = &mut b.projektion else { continue };
        let Some([x, y, z]) = p.standort else {
            continue;
        };
        let Some(boden) = f.niveau(l.punkt([x, y])) else {
            continue;
        };
        let abstand = z + abzug - boden;
        b.gelaende = Some(crate::atelier::kamerabild::Standhoehe {
            stand: stand.to_owned(),
            fest,
            modellnull_m: abzug,
            boden_m: boden,
            ueber_boden_m: abstand,
            raster_m: f.schritt_m,
        });
        if abstand <= 0. {
            p.belastbar = false;
            b.befund=format!("Standort liegt rechnerisch {:.2} m unter dem Geländeraster. Kote, Gelände und Bildbezug prüfen. Keine Korrektur.",-abstand);
            serie.offen.push(format!(
                "#{} · {} {}",
                b.bild,
                b.befund,
                if fest {
                    "Bezug über Festpunkt."
                } else {
                    "Vorläufiger Dachbezug."
                }
            ));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) enum Umgebung {
    #[default]
    Aus,
    Gelaende,
    Oberflaeche,
    Sonne,
}
impl Umgebung {
    pub(crate) fn vorhanden(m: &Modell) -> bool {
        m.einheit == "m"
            && m.lage.is_some()
            && m.ort
                .as_ref()
                .is_some_and(|o| o["hoehen"]["relief"].is_object())
    }
    pub(crate) fn aktiv(self) -> bool {
        self != Self::Aus
    }
}
#[derive(Deserialize)]
struct Feld {
    ost_m: f64,
    sued_m: f64,
    schritt_m: f64,
    basis_m: f64,
    dgm_cm: Vec<Vec<Option<i32>>>,
    dom_cm: Vec<Vec<Option<i32>>>,
}
impl Feld {
    fn lesen(m: &Modell) -> Option<Self> {
        let r: Self = serde_json::from_value(m.ort.as_ref()?["hoehen"]["relief"].clone()).ok()?;
        let n = r.dgm_cm.len();
        let k = r.dgm_cm.first()?.len();
        if !(2..=150).contains(&n)
            || !(2..=150).contains(&k)
            || r.dom_cm.len() != n
            || !(0.1..=4.).contains(&r.schritt_m)
            || r.ost_m.abs() > 500.
            || r.sued_m.abs() > 500.
            || r.basis_m.abs() > 10000.
            || r.dgm_cm
                .iter()
                .chain(&r.dom_cm)
                .any(|s| s.len() != k || s.iter().flatten().any(|z| z.unsigned_abs() > 500000))
        {
            return None;
        }
        Some(r)
    }
    fn kartenpunkt(&self, x: usize, y: usize) -> Punkt {
        [
            self.ost_m + x as f64 * self.schritt_m,
            self.sued_m + y as f64 * self.schritt_m,
        ]
    }
    fn z(&self, x: usize, y: usize, ob: bool) -> Option<f64> {
        let h = if ob { &self.dom_cm } else { &self.dgm_cm };
        Some(self.basis_m + (*h.get(y)?.get(x)?)? as f64 * 0.01)
    }
    /// Dieselbe Teilung der Zelle wie beim Aufbau des Höhenreliefs.
    fn niveau(&self, p: Punkt) -> Option<f64> {
        let u = (p[0] - self.ost_m) / self.schritt_m;
        let v = (p[1] - self.sued_m) / self.schritt_m;
        if u < 0. || v < 0. {
            return None;
        }
        let (x, y) = (u as usize, v as usize);
        let (a, b) = (u.fract(), v.fract());
        let z = |i: usize, j: usize| self.z(x.checked_add(i)?, y.checked_add(j)?, false);
        if a >= b {
            Some(z(0, 0)? * (1. - a) + z(1, 0)? * (a - b) + z(1, 1)? * b)
        } else {
            Some(z(0, 0)? * (1. - b) + z(0, 1)? * (b - a) + z(1, 1)? * a)
        }
    }
    fn linie(&self, s: &mut Szene, l: &Lage, abzug: f64, a: Punkt, b: Punkt, c: Color32) {
        let d = crate::atelier::dist(a, b);
        if d < 0.001 || d > 350. {
            return;
        }
        let n = (d / 0.4).ceil() as usize;
        let v = [(a[1] - b[1]) * 0.062 / d, (b[0] - a[0]) * 0.062 / d];
        let kante = |j: usize| -> Option<[V; 2]> {
            let t = j as f64 / n as f64;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let z = self.niveau(p)? - abzug + 0.045;
            Some([1., -1.].map(|f| punkt(l.lokal([p[0] + f * v[0], p[1] + f * v[1]]), z)))
        };
        let mut start = kante(0);
        for j in 1..=n {
            let ende = kante(j);
            if let (Some([a, b]), Some([d, e])) = (start, ende) {
                s.quad([a, b, e, d], c, NICHTS);
            }
            start = ende;
        }
    }
}
/// IDs für das Ablesen sind nur im Bildpuffer dieser Ansicht gültig.
const ANFANG: usize = usize::MAX - 100000;
#[derive(Default)]
pub(crate) struct Hinweis {
    pub(super) text: String,
    pub(super) zusatz: String,
    pub(crate) fehler: bool,
    pub(crate) umfeld: umgebung::Umfeld,
    pub(crate) ergebnis: Option<super::schatten::Auswertung>,
    pub(super) fenster: std::collections::BTreeMap<usize, String>,
    pub(super) werte: Vec<(Punkt, f64, f64)>,
}
impl Hinweis {
    pub(super) fn an(&self, id: usize) -> Option<String> {
        if let Some(t) = self.fenster.get(&id) {
            return Some(t.clone());
        }
        if let Some(t) = self.umfeld.beschreibung(id) {
            return Some(t);
        }
        let (xy, z0, z1) = self.werte.get(id.checked_sub(ANFANG)?)?;
        Some(format!(
            "ΔOst {:+.1} m · ΔSüd {:+.1} m · Z {:.2} bis {:.2} m",
            xy[0], xy[1], z0, z1
        ))
    }
}
fn stufe(d: f64) -> Color32 {
    // Kontinuierliche Farbskala für DOM minus DGM. Keine Materialaussage.
    let stop = [
        (0., [224., 230., 216.]),
        (2., [174., 199., 175.]),
        (8., [113., 169., 160.]),
        (16., [67., 125., 151.]),
        (28., [54., 78., 115.]),
    ];
    let d = d.clamp(0., 28.);
    for pair in stop.windows(2) {
        let [(u, p), (v, q)] = [pair[0], pair[1]];
        if d <= v {
            let f = (d - u) / (v - u);
            let k = |i: usize| (p[i] + (q[i] - p[i]) * f) as u8;
            return Color32::from_rgb(k(0), k(1), k(2));
        }
    }
    PAPER
}
pub(super) fn zeichnen(
    m: &Modell,
    s: &mut Szene,
    modus: Umgebung,
) -> Result<Hinweis, &'static str> {
    let l = m
        .lage
        .as_ref()
        .ok_or("Bitte den Umriss in der Lageansicht zuordnen.")?;
    if m.einheit != "m" || (l.faktor - 1.).abs() > 1e-8 {
        return Err("Für den Geländevergleich ist ein metrischer Bezug nötig.");
    }
    let feld = Feld::lesen(m)
        .ok_or("Höhenraster fehlt oder ist unvollständig. Kartendaten neu abrufen.")?;
    let ob = modus == Umgebung::Oberflaeche;
    let fest = l.hoehenbezug.is_some();
    let abzug = if let Some(h) = &l.hoehenbezug {
        h.raster_z - h.modell_z
    } else {
        match dachvergleich::berechnen(m, l) {
            Ok(r) => r.versatz_m,
            Err(_) if ob => feld.basis_m,
            Err(_) => return Err(
                "Modellbezug offen. Unter Lage einen Höhenbezug setzen oder die Dachform prüfen.",
            ),
        }
    };
    let mut neu = Hinweis::default();
    let bounds = s.bounds;
    let vorher = s.dreiecke.len();
    let breite = feld.dgm_cm[0].len();
    let hoehe = feld.dgm_cm.len();
    let alt = s.ebene.take();
    let old = s.material;
    s.material = Material::Stein;
    let muster = |i: usize, j: usize| {
        let p = feld.kartenpunkt(i, j);
        let z = feld.z(i, j, ob)?;
        let h = z - feld.z(i, j, false)?;
        Some((punkt(l.lokal(p), z - abzug), p, z, h))
    };
    for j in 0..hoehe - 1 {
        for i in 0..breite - 1 {
            let v = [
                muster(i, j),
                muster(i + 1, j),
                muster(i + 1, j + 1),
                muster(i, j + 1),
            ];
            for idx in [[0, 1, 2], [0, 2, 3]] {
                let [Some(a), Some(b), Some(c)] = idx.map(|k| v[k]) else {
                    continue;
                };
                let id = ANFANG + neu.werte.len();
                let farbe = if ob {
                    stufe((a.3 + b.3 + c.3) / 3.)
                } else {
                    Color32::from_rgb(220, 229, 212)
                };
                s.dreieck([a.0, b.0, c.0], farbe, id);
                neu.werte.push((
                    [
                        (a.1[0] + b.1[0] + c.1[0]) / 3.,
                        (a.1[1] + b.1[1] + c.1[1]) / 3.,
                    ],
                    a.2.min(b.2).min(c.2),
                    a.2.max(b.2).max(c.2),
                ));
            }
        }
    }
    if neu.werte.is_empty() {
        s.material = old;
        s.ebene = alt;
        return Err("Keine zusammenhängenden Höhenzellen.");
    }
    if ob {
        s.dreiecke.drain(..vorher);
    } else {
        let mut kanten = 0;
        for g in m.gebaeude().iter().take(75) {
            let pfad = umriss(g);
            let farbe = if g["id"] == l.id
                || m.staffeln
                    .iter()
                    .any(|s| !s.gebaeude.is_empty() && g["id"] == s.gebaeude)
            {
                TEAL
            } else {
                Color32::from_rgb(116, 142, 137)
            };
            for (&a, &b) in pfad.iter().zip(pfad.iter().cycle().skip(1)) {
                kanten += 1;
                if kanten > 8000 || s.dreiecke.len() > 350000 {
                    break;
                }
                feld.linie(s, l, abzug, a, b, farbe);
            }
        }
    }
    s.material = old;
    s.ebene = None;
    if bounds.is_positive() {
        s.bounds = bounds;
    }
    s.gelände = Color32::from_rgb(237, 241, 245);
    let quelle = &m.ort.as_ref().unwrap()["hoehen"];
    let zeit = quelle["befliegung"]
        .as_str()
        .unwrap_or_else(|| quelle["datensatz"].as_str().unwrap_or("Stand offen"));
    neu.text = if ob {
        "Oberfläche · Raster ohne Gebäudemodell".into()
    } else if fest {
        "Modell und Gelände · manueller Höhenbezug".into()
    } else {
        "Modell und Gelände · Höhe offen".into()
    };
    neu.zusatz = if ob {
        format!(
            "Land Südtirol · {zeit} · {:.1} m · Grün bis Blau nach Höhe über Grund",
            feld.schritt_m
        )
    } else {
        let typ = if fest {
            "Beleg"
        } else {
            "Dachmedian als Sichtbezug"
        };
        format!("Land Südtirol · {zeit} · {typ} {abzug:+.2} m")
    };
    Ok(neu)
}
#[test]
fn lage_behaelt_hoehen_und_fehlstellen() {
    let r = Feld {
        ost_m: -2.,
        sued_m: 3.,
        schritt_m: 1.,
        basis_m: 200.,
        dgm_cm: vec![vec![Some(-100), Some(100)], vec![None, Some(300)]],
        dom_cm: vec![vec![Some(1300), Some(1200)], vec![None, Some(1500)]],
    };
    assert_eq!(r.kartenpunkt(1, 1), [-1., 4.]);
    assert_eq!(r.niveau([-1.5, 3.25]), Some(200.5));
    assert_eq!(r.z(0, 0, true), Some(213.));
    assert!(r.niveau([-1.75, 3.5]).is_none());
    assert!(r.niveau([2., 2.]).is_none());
}
