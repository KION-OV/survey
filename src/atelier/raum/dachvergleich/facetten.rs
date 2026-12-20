//! Robuster Flächenvergleich mit den ursprünglichen, nicht interpolierten DOM-Zellen.
//! Die Kontrollzellen bleiben bei allen Anpassungs- und Gewichtungsschritten außen vor.
use super::{median, oberkante, Lage, Punkt, Szene};
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Facette {
    pub gebaeude: String,
    pub name: String,
    pub rasterzellen: usize,
    pub kontrolle: usize,
    pub neigung: Option<Ergebnis>,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Ergebnis {
    pub modell_prozent: f64,
    pub raster_prozent: f64,
    pub gradient_modell: Punkt,
    pub gradient_raster: Punkt,
    pub versatz_nach_bezug_m: f64,
    pub median_kontrolle_m: f64,
    pub p90_kontrolle_m: f64,
    pub p90_modell_m: f64,
    pub p90_neigung_allein_m: f64,
}
struct Zelle {
    x: f64,
    y: f64,
    z: f64,
    modell: f64,
    kontrolle: bool,
}
#[derive(Clone, Copy, Default)]
struct Ebene {
    ax: f64,
    ay: f64,
    z: f64,
}
impl Ebene {
    fn wert(&self, p: &Zelle) -> f64 {
        self.ax * p.x + self.ay * p.y + self.z
    }
    fn neigung(&self) -> f64 {
        100. * self.ax.hypot(self.ay)
    }
}

fn anpassen(daten: &[Zelle], vorher: Option<Ebene>, modell: bool) -> Option<Ebene> {
    let delta = vorher.map(|v| {
        let mut r = daten
            .iter()
            .filter(|p| !p.kontrolle)
            .map(|p| (v.wert(p) - p.z).abs())
            .collect::<Vec<_>>();
        (median(&mut r) * 1.5).max(0.03)
    });
    let gewicht = |p: &Zelle| match (vorher, delta) {
        (Some(v), Some(k)) => (k / (p.z - v.wert(p)).abs().max(1e-10)).min(1.),
        _ => 1.,
    };
    let get_z = |p: &Zelle| if modell { p.modell } else { p.z };
    let (mut n, mut x, mut y, mut z) = (0., 0., 0., 0.);
    for p in daten.iter().filter(|p| !p.kontrolle) {
        let w = gewicht(p);
        n += w;
        x += p.x * w;
        y += p.y * w;
        z += get_z(p) * w;
    }
    if n < 12. {
        return None;
    }
    x /= n;
    y /= n;
    z /= n;
    let (mut xx, mut xy, mut yy, mut xz, mut yz) = (0., 0., 0., 0., 0.);
    for p in daten.iter().filter(|p| !p.kontrolle) {
        let w = gewicht(p);
        let (u, v, h) = (p.x - x, p.y - y, get_z(p) - z);
        xx += w * u * u;
        xy += w * u * v;
        yy += w * v * v;
        xz += w * u * h;
        yz += w * v * h;
    }
    // Eine einzelne Zellenreihe bestimmt keine Dachebene.
    let streuung = (xx + yy - (xx - yy).hypot(2. * xy)) / (2. * n);
    let det = xx * yy - xy * xy;
    if det <= 1e-8 || streuung < 0.25 {
        return None;
    }
    let ax = (yy * xz - xy * yz) / det;
    let ay = (xx * yz - xy * xz) / det;
    Some(Ebene {
        ax,
        ay,
        z: z - ax * x - ay * y,
    })
}
fn auswerten(punkte: &[Zelle], versatz: f64) -> Option<Ergebnis> {
    if punkte.iter().filter(|p| p.kontrolle).count() < 6
        || punkte.iter().filter(|p| !p.kontrolle).count() < 24
    {
        return None;
    }
    let modell = anpassen(punkte, None, true)?;
    let mut raster = anpassen(punkte, None, false)?;
    for _ in 0..8 {
        raster = anpassen(punkte, Some(raster), false)?;
    }
    let mut verschiebungen = punkte
        .iter()
        .filter(|p| !p.kontrolle)
        .map(|p| p.z - p.modell - versatz)
        .collect::<Vec<_>>();
    let d = median(&mut verschiebungen);
    let mut rest = Vec::new();
    let mut alt = Vec::new();
    let mut form = Vec::new();
    for p in punkte.iter().filter(|p| p.kontrolle) {
        rest.push((p.z - raster.wert(p)).abs());
        alt.push((p.z - p.modell - versatz).abs());
        form.push((p.z - p.modell - versatz - d).abs());
    }
    fn p90(mut l: Vec<f64>) -> f64 {
        l.sort_unstable_by(f64::total_cmp);
        l[(l.len() * 9).div_ceil(10) - 1]
    }
    Some(Ergebnis {
        modell_prozent: modell.neigung(),
        raster_prozent: raster.neigung(),
        gradient_modell: [modell.ax, modell.ay],
        gradient_raster: [raster.ax, raster.ay],
        versatz_nach_bezug_m: d,
        median_kontrolle_m: median(&mut rest),
        p90_kontrolle_m: p90(rest),
        p90_modell_m: p90(alt),
        p90_neigung_allein_m: p90(form),
    })
}

pub(super) fn pruefen(
    g: &Value,
    lage: &Lage,
    szene: &Szene,
    namen: &[String],
    versatz: f64,
    gesehen: &mut std::collections::BTreeSet<(i32, i32)>,
) -> Vec<Facette> {
    let Some(rows) = g["raster_m"]["dom_zeilen"].as_array() else {
        return vec![];
    };
    let Some(step) = g["raster_m"]["schritt_m"]
        .as_f64()
        .filter(|s| (0.01..=5.).contains(s))
    else {
        return vec![];
    };
    let anzahl = rows
        .iter()
        .map(|r| r[2].as_array().map_or(0, Vec::len))
        .sum::<usize>();
    if anzahl > 16000 || anzahl.saturating_mul(szene.dreiecke.len()) > 16_000_000 {
        return vec![];
    }
    let mut flaechen = namen.iter().map(|_| Vec::new()).collect::<Vec<_>>();
    for row in rows {
        let (Some(x), Some(y), Some(zs)) = (row[0].as_f64(), row[1].as_f64(), row[2].as_array())
        else {
            continue;
        };
        if y.abs() > 1000. || x.abs() > 1000. {
            continue;
        }
        for (i, z) in zs.iter().enumerate() {
            let Some(z) = z.as_f64().filter(|n| n.abs() < 10000.) else {
                continue;
            };
            let u = x + i as f64 * step;
            if u.abs() > 1000.
                || !gesehen.insert(((u * 1000.).round() as i32, (y * 1000.).round() as i32))
            {
                continue;
            }
            let xy = lage.lokal([u, y]);
            let oben = szene
                .dreiecke
                .iter()
                .filter_map(|t| Some((t.id, oberkante(t, xy)?)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((id, h)) = oben {
                let Some(werte) = flaechen.get_mut(id) else {
                    continue;
                };
                let kontrolle =
                    ((u / step).round() as i64 + 2 * (y / step).round() as i64).rem_euclid(5) == 0;
                werte.push(Zelle {
                    x: xy[0],
                    y: xy[1],
                    z,
                    modell: h,
                    kontrolle,
                });
            }
        }
    }
    let mut ergebnis = namen
        .iter()
        .zip(flaechen)
        .filter(|(_, punkte)| !punkte.is_empty())
        .map(|(name, punkte)| Facette {
            gebaeude: g["id"].as_str().unwrap_or_default().into(),
            name: name.clone(),
            rasterzellen: punkte.len(),
            kontrolle: punkte.iter().filter(|p| p.kontrolle).count(),
            neigung: auswerten(&punkte, versatz),
        })
        .collect::<Vec<_>>();
    ergebnis.sort_by_key(|r| std::cmp::Reverse(r.rasterzellen));
    ergebnis
}
