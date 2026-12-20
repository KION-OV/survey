//! Stichproben auf denselben Dreiecken, die das Modellfenster zeichnet.
//! Ein unbekannter Höhenbezug bleibt offen. Der Medianversatz dient allein
//! dem Vergleich der Dachform und gelangt nie in die Modellkoordinaten.
use super::{Color32, Dreieck, Modell, Punkt, Szene};
use crate::atelier::lage::Lage;
use serde::Serialize;
pub(crate) mod facetten;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Probe {
    pub karte: Punkt,
    pub lokal: Punkt,
    pub dom: f64,
    pub dgm: f64,
    pub zellen: usize,
    pub dach: Option<f64>,
    pub differenz: Option<f64>,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Vergleich {
    pub bezug: &'static str,
    pub versatz_m: f64,
    pub fest: bool,
    pub anzahl: usize,
    pub rms_m: f64,
    pub median_abs_m: f64,
    pub max_abs_m: f64,
    pub proben: Vec<Probe>,
    pub flaechen: Vec<facetten::Facette>,
}

fn oberkante(t: &Dreieck, [x, y]: Punkt) -> Option<f64> {
    let [a, b, c] = t.welt.map(|p| p.map(f64::from));
    let (u, v) = (b[0] - a[0], b[1] - a[1]);
    let (s, r) = (c[0] - a[0], c[1] - a[1]);
    let det = u * r - v * s;
    if det.abs() < 1e-8 {
        return None;
    }
    let i = ((x - a[0]) * r - (y - a[1]) * s) / det;
    let j = ((y - a[1]) * u - (x - a[0]) * v) / det;
    (i >= -1e-6 && j >= -1e-6 && i + j <= 1.000001)
        .then(|| a[2] + i * (b[2] - a[2]) + j * (c[2] - a[2]))
}
fn median(z: &mut [f64]) -> f64 {
    z.sort_unstable_by(f64::total_cmp);
    (z[(z.len() - 1) / 2] + z[z.len() / 2]) * 0.5
}
pub(crate) fn berechnen(m: &Modell, lage: &Lage) -> Result<Vergleich, &'static str> {
    if m.einheit != "m" || (lage.faktor - 1.).abs() > 1e-8 {
        return Err("Ein metrischer Modellbezug fehlt.");
    }
    let g = m
        .gebaeude()
        .iter()
        .find(|g| g["id"] == lage.id)
        .ok_or("Bitte das Gebäude auf der Karte zuordnen.")?;
    let raster = g["raster_m"]["x_y_dom_dgm_n"]
        .as_array()
        .ok_or("Getrennte Oberflächen- und Geländewerte fehlen. Die Karten neu abrufen.")?;
    if raster.len() > 3000 {
        return Err("Für den Dachvergleich einen kleineren Kartenausschnitt wählen.");
    }
    // Dieselben Polygon- und Ausschnittfunktionen wie im 3D-Fenster. Jedem
    // Dachteil für die Dauer der Berechnung eine eigene Flächennummer geben.
    let mut szene = Szene::kamera(0., 1., 1., 0.);
    let mut namen = Vec::new();
    for (i, d) in m.daecher.iter().enumerate() {
        for (k, s) in d.seiten().into_iter().enumerate() {
            let start = szene.dreiecke.len();
            let loecher = d
                .oeffnungen
                .iter()
                .filter(|o| s.enthaelt(o))
                .map(|o| (o.a, o.b))
                .collect::<Vec<_>>();
            szene.platte(
                &s.ring,
                |p| s.hoehe(d, p),
                0.,
                &loecher,
                Color32::WHITE,
                Color32::WHITE,
            );
            for t in &mut szene.dreiecke[start..] {
                t.id = namen.len();
            }
            namen.push(format!("Dach {} · Seite {}", i + 1, k + 1));
        }
    }
    if let Some(a) = &m.ausbau {
        for d in a
            .details
            .iter()
            .filter(|d| d.dach && !d.verdeckt && matches!(d.art.as_str(), "Platte" | "Fläche"))
        {
            szene.detail(d, a, namen.len());
            namen.push(d.name.clone());
        }
    }
    if szene.dreiecke.is_empty() {
        return Err("Keine sichtbaren Dachflächen im Modell.");
    }
    if szene.dreiecke.len().saturating_mul(raster.len()) > 10_000_000 {
        return Err("Zu viele Flächen für den lokalen Rastervergleich.");
    }
    let mut gesehen = std::collections::BTreeSet::new();
    let mut proben = raster
        .iter()
        .filter_map(|s| {
            let [x, y, dom, dgm] = [
                s[0].as_f64()?,
                s[1].as_f64()?,
                s[2].as_f64()?,
                s[3].as_f64()?,
            ];
            let n = s[4].as_u64()?;
            if !(5..=9).contains(&n)
                || x.abs() > 1000.
                || y.abs() > 1000.
                || dom.abs() > 10000.
                || dgm.abs() > 10000.
                || !gesehen.insert(((x * 1000.).round() as i32, (y * 1000.).round() as i32))
            {
                return None;
            }
            let lokal = lage.lokal([x, y]);
            let dach = szene
                .dreiecke
                .iter()
                .filter_map(|t| oberkante(t, lokal))
                .max_by(f64::total_cmp);
            Some(Probe {
                karte: [x, y],
                lokal,
                dom,
                dgm,
                zellen: n as usize,
                dach,
                differenz: None,
            })
        })
        .collect::<Vec<_>>();
    let mut werte = proben
        .iter()
        .filter_map(|p| Some(p.dom - p.dach?))
        .collect::<Vec<_>>();
    let anzahl = werte.len();
    if anzahl < 3 {
        return Err("Weniger als drei gültige Rasterstützstellen auf der modellierten Dachfläche.");
    }
    let fest = lage.hoehenbezug.is_some();
    let versatz_m = lage
        .hoehenbezug
        .as_ref()
        .map_or_else(|| median(&mut werte), |p| p.raster_z - p.modell_z);
    let mut sum = 0.;
    let mut abs = Vec::new();
    for p in &mut proben {
        if let Some(h) = p.dach {
            let d = p.dom - (h + versatz_m);
            sum += d * d;
            abs.push(d.abs());
            p.differenz = Some(d);
        }
    }
    let median_abs_m = median(&mut abs);
    let max_abs_m = abs[anzahl - 1];
    let bezug = if fest {
        "Oberflächenraster minus Modell mit eingegebenem Höhenbezug"
    } else {
        "Reiner Formvergleich. Median aus Oberfläche minus Dach als gemeinsamer Z-Versatz abgezogen. Absolute Höhe offen."
    };
    Ok(Vergleich {
        bezug,
        versatz_m,
        fest,
        anzahl,
        median_abs_m,
        max_abs_m,
        rms_m: (sum / anzahl as f64).sqrt(),
        flaechen: facetten::pruefen(g, lage, &szene, &namen, versatz_m),
        proben,
    })
}
