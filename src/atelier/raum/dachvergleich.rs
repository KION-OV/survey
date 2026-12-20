//! Stichproben auf denselben Dreiecken, die das Modellfenster zeichnet.
//! Ein unbekannter Höhenbezug bleibt offen. Der Medianversatz dient allein
//! dem Vergleich der Dachform und gelangt nie in die Modellkoordinaten.
use super::{Color32, Dreieck, Modell, Punkt, Szene};
use crate::atelier::lage::Lage;
use serde::Serialize;
pub(crate) mod facetten;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Probe {
    pub gebaeude: String,
    pub staffel: Option<String>,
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
    pub umrisse: Vec<Umriss>,
    pub flaechen: Vec<facetten::Facette>,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Umriss {
    pub id: String,
    pub anzahl: usize,
    pub vorhanden: usize,
    pub rms_m: Option<f64>,
    pub median_abs_m: Option<f64>,
    pub max_abs_m: Option<f64>,
}

/// Gleicher Bezug für alle Baukörper und alle Vorzeichen. Nur solche
/// Dachstellen je Teil verwenden, bei denen in beiden Alternativen weiterhin
/// dieselbe Staffel oben liegt. Die übrigen Teile liefern den Vergleichswert.
fn einzeln(m: &Modell, ist: &Vergleich, ohne: &Vergleich, anders: &Vergleich) -> serde_json::Value {
    use serde_json::json;
    let gemeinsam = ist
        .proben
        .iter()
        .zip(&ohne.proben)
        .zip(&anders.proben)
        .filter_map(|((a, b), c)| {
            if a.karte != b.karte || a.karte != c.karte {
                return None;
            }
            Some((a, a.dach?, b.dach?, c.dach?))
        })
        .collect::<Vec<_>>();
    let mut basis = gemeinsam
        .iter()
        .filter(|(p, a, b, c)| {
            p.staffel.as_deref() == Some("") && (a - b).abs() < 1e-5 && (a - c).abs() < 1e-5
        })
        .map(|(p, a, _, _)| p.dom - a)
        .collect::<Vec<_>>();
    let bezug = if ist.fest {
        Some(ist.versatz_m)
    } else if basis.len() >= 3 {
        Some(median(&mut basis))
    } else {
        None
    };
    let teile=m.staffeln.iter().map(|s|{
        let d=m.dz(&s.name);
        let messung=gemeinsam.iter().filter(|(p,a,b,c)|p.staffel.as_deref()==Some(&s.name) &&
            (a-b-d).abs()<0.0001 && (b-c-d).abs()<0.0001).collect::<Vec<_>>();
        let n=messung.len();
        let rms=|i:usize|bezug.filter(|_|n>=3).map(|h|{
            (messung.iter().map(|(p,a,b,c)|(p.dom-h-[*a,*b,*c][i]).powi(2)).sum::<f64>()/n as f64).sqrt()
        });
        json!({"name":s.name,"anzahl":n,"versatzM":d,"entwurfRmsM":rms(0),"ohneRmsM":rms(1),"umgekehrtRmsM":rms(2)})
    }).collect::<Vec<_>>();
    json!({"abzugM":bezug,"fest":ist.fest,"bezugspunkte":basis.len(),"teile":teile,
        "verfahren":"Unveränderlicher Höhenbezug aus Festpunkt oder ausschließlich aus den unveränderten Dachpunkten des Hauptteils. Je Flügel dieselben freien Dachpunkte in allen drei Varianten. Ab drei Punkten. Keine Fußbodenmessung."})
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
    messen(m, lage, true)
}
/// Die Vergleichsmodelle erhalten dieselben XY-Punkte und denselben
/// Rasterstand. Kein Vergleich verändert den Entwurf oder dessen Bezug.
pub(crate) fn richtungen(m: &Modell, lage: &Lage) -> serde_json::Value {
    use serde_json::{json, Value};
    if m.staffeln.is_empty() {
        return Value::Null;
    }
    let kurz = |v: &Result<Vergleich, &'static str>| match v {
        Err(e) => json!({"offen":e}),
        Ok(d) => {
            json!({"anzahl":d.anzahl,"rmsM":d.rms_m,"medianAbsM":d.median_abs_m,"maxAbsM":d.max_abs_m,"abzugM":d.versatz_m,"fest":d.fest})
        }
    };
    let mut v = m.clone();
    for s in &mut v.staffeln {
        if let Some(q) = &mut s.anteil {
            *q = -*q
        }
        if let Some(q) = &mut s.versatz {
            *q = -*q
        }
    }
    let anders = messen(&v, lage, false);
    // Entfernt nur in der Rechenkopie die Höhenlage der Dachbauteile.
    // Ausdehnung und Grundrisse der Dachflächen bleiben identisch.
    for d in &mut v.daecher {
        d.staffel.clear()
    }
    for d in v.ausbau.iter_mut().flat_map(|a| &mut a.details) {
        d.staffel.clear();
        d.kopien_staffeln.clear();
    }
    let ohne = messen(&v, lage, false);
    let ist = messen(m, lage, false);
    let bezug = match (&ist, &ohne, &anders) {
        (Ok(a), Ok(b), Ok(c)) => einzeln(m, a, b, c),
        _ => Value::Null,
    };
    json!({"ohneVersatz":kurz(&ohne),"entwurf":kurz(&ist),"umgekehrteRichtung":kurz(&anders),"einzelprobe":bezug,
        "verfahren":"Dachform bei gleicher XY-Lage. Alternative ohne Höhenversatz und mit allen Vorzeichen umgekehrt. Je Variante gilt derselbe gemessene Bezug oder bei fest=false der jeweilige Medianabzug. Kein Beweis einer Fußbodenhöhe."})
}
pub(super) fn messen(m: &Modell, lage: &Lage, neigungen: bool) -> Result<Vergleich, &'static str> {
    if m.einheit != "m" || (lage.faktor - 1.).abs() > 1e-8 {
        return Err("Ein metrischer Modellbezug fehlt.");
    }
    let gebaeude = std::iter::once(&lage.id)
        .chain(
            m.staffeln
                .iter()
                .map(|s| &s.gebaeude)
                .filter(|id| !id.is_empty()),
        )
        .map(|id| {
            m.gebaeude()
                .iter()
                .find(|g| g["id"] == *id)
                .ok_or("Den Hauptumriss und die angeschlossenen Umrisse auf der Karte prüfen.")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let raster = gebaeude
        .iter()
        .flat_map(|g| {
            g["raster_m"]["x_y_dom_dgm_n"]
                .as_array()
                .into_iter()
                .flatten()
                .map(move |s| (g["id"].as_str().unwrap_or_default(), s))
        })
        .collect::<Vec<_>>();
    if raster.is_empty() {
        return Err("Getrennte Oberflächen- und Geländewerte fehlen. Die Karten neu abrufen.");
    }
    if raster.len() > 3000 {
        return Err("Für den Dachvergleich einen kleineren Kartenausschnitt wählen.");
    }
    // Dieselben Polygon- und Ausschnittfunktionen wie im 3D-Fenster. Jedem
    // Dachteil für die Dauer der Berechnung eine eigene Flächennummer geben.
    let mut szene = Szene::kamera(0., 1., 1., 0.);
    let mut namen = Vec::new();
    let mut bezuege = Vec::new();
    for (i, d) in m.dachlagen().iter().enumerate() {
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
            bezuege.push(Some(d.staffel.clone()));
        }
    }
    if let Some(a) = &m.ausbau {
        for d in a
            .details
            .iter()
            .filter(|d| d.dach && !d.verdeckt && matches!(d.art.as_str(), "Platte" | "Fläche"))
        {
            // Bei unterschiedlichen Höhen einer Gruppe bleibt jede
            // Wiederholung im Dachvergleich ihrem eigenen Flügel zugeordnet.
            if d.kopien_staffeln.is_empty() {
                szene.detail(&m.detail_lage(d), a, namen.len());
                namen.push(d.name.clone());
                bezuege.push(Some(d.staffel.clone()));
            } else {
                let lage = m.detail_lage(d);
                for (j, delta) in lage.kopien().enumerate() {
                    let mut teil = lage.clone().into_owned();
                    teil.versatz.clear();
                    teil.verschiebe(delta);
                    szene.detail(&teil, a, namen.len());
                    namen.push(format!("{} · Nr. {j}", d.name));
                    bezuege.push(Some(
                        d.kopien_staffeln.get(&j).unwrap_or(&d.staffel).clone(),
                    ));
                }
            }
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
        .filter_map(|&(id, s)| {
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
            let oben = szene
                .dreiecke
                .iter()
                .filter_map(|t| Some((t.id, oberkante(t, lokal)?)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            Some(Probe {
                gebaeude: id.to_owned(),
                staffel: oben.and_then(|(i, _)| bezuege.get(i).cloned().flatten()),
                karte: [x, y],
                lokal,
                dom,
                dgm,
                zellen: n as usize,
                dach: oben.map(|q| q.1),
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
    let umrisse = gebaeude
        .iter()
        .map(|g| {
            let id = g["id"].as_str().unwrap_or_default().to_owned();
            let stellen = proben.iter().filter(|p| p.gebaeude == id);
            let vorhanden = stellen.clone().count();
            let mut abs = stellen
                .filter_map(|p| p.differenz.map(f64::abs))
                .collect::<Vec<_>>();
            let n = abs.len();
            Umriss {
                id,
                anzahl: n,
                vorhanden,
                rms_m: (n > 0).then(|| (abs.iter().map(|e| e * e).sum::<f64>() / n as f64).sqrt()),
                median_abs_m: (n > 0).then(|| median(&mut abs)),
                max_abs_m: abs.last().copied(),
            }
        })
        .collect();
    Ok(Vergleich {
        umrisse,
        bezug,
        versatz_m,
        fest,
        anzahl,
        median_abs_m,
        max_abs_m,
        rms_m: (sum / anzahl as f64).sqrt(),
        flaechen: if neigungen {
            let mut eindeutig = std::collections::BTreeSet::new();
            gebaeude
                .into_iter()
                .flat_map(|g| facetten::pruefen(g, lage, &szene, &namen, versatz_m, &mut eindeutig))
                .collect()
        } else {
            Vec::new()
        },
        proben,
    })
}
