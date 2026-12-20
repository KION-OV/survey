//! Stichproben vor Wandöffnungen auf demselben DGM-Dreiecksnetz wie in
//! der Geländeansicht. Die erste Ebene und die Wandachse können Schätzungen
//! sein. Deshalb wird keine dieser Differenzen als Schwelle übernommen.
use super::{umriss, Feld, Modell, Umgebung};
use crate::atelier::{staffel::enthaelt, Punkt};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub(crate) struct Probe {
    pub id: String,
    pub wand: String,
    pub ebene: usize,
    pub staffel: String,
    pub art: String,
    pub schwelle_z: f64,
    pub seite: i8,
    pub punkte: Vec<Punktwert>,
}
#[derive(Debug, Serialize)]
pub(crate) struct Punktwert {
    pub abstand_m: f64,
    pub lokal: Punkt,
    pub karte: Punkt,
    pub dgm_m: f64,
    pub modell_z: Option<f64>,
    pub differenz_m: Option<f64>,
}
#[derive(Debug, Serialize)]
pub(crate) struct Profil {
    pub abzug_m: Option<f64>,
    pub fest: bool,
    pub rasterweite_m: f64,
    pub stand: String,
    pub hinweis: &'static str,
    pub eintraege: Vec<Probe>,
    pub gekuerzt: bool,
}
fn strecke(
    m: &Modell,
    feld: &Feld,
    bezug: Option<f64>,
    grund: &[Vec<Punkt>],
    p: Punkt,
    d: Punkt,
) -> Vec<Punktwert> {
    let Some(lage) = &m.lage else {
        return Vec::new();
    };
    let mut werte = vec![];
    for a in [1., 2., 3., 4., 5.] {
        let lokal = [p[0] + a * d[0], p[1] + a * d[1]];
        // Eine Probe im Gebäude gehört weder zum Hof noch zum Zugang.
        // Auch die dahinter liegenden Proben dieses Strahls auslassen.
        let karte = lage.punkt(lokal);
        if grund.iter().any(|r| enthaelt(r, karte)) {
            break;
        }
        let Some(z) = feld.niveau(karte) else {
            continue;
        };
        werte.push(Punktwert {
            abstand_m: a,
            lokal,
            karte,
            dgm_m: z,
            modell_z: bezug.map(|b| z - b),
            differenz_m: None,
        });
    }
    werte
}
/// Abzug wie in der 3D-Ansicht. Wenn er fehlt, bleiben lokale DGM-Werte
/// und Abstände offen. Absolute DGM-Höhen sind trotzdem ablesbar.
pub(crate) fn berechnen(m: &Modell, abzug: Option<f64>, einzel: Option<&str>) -> Option<Profil> {
    if !Umgebung::vorhanden(m) {
        return None;
    }
    let lage = m.lage.as_ref()?;
    if (lage.faktor - 1.).abs() > 1e-8 {
        return None;
    }
    let feld = Feld::lesen(m)?;
    let fest = lage.hoehenbezug.is_some();
    let bezug = lage
        .hoehenbezug
        .as_ref()
        .map(|h| h.raster_z - h.modell_z)
        .or(abzug);
    let quelle = &m.ort.as_ref()?["hoehen"];
    let stand = quelle["befliegung"]
        .as_str()
        .or(quelle["datensatz"].as_str())
        .unwrap_or("Datenstand offen")
        .to_string();
    // Begrenzte Laufzeit auch für große oder unvollständige Kartenauszüge.
    // Auf eine Auswertung verzichten, bevor Konturen ungeprüft fehlen.
    if m.gebaeude().is_empty() || m.gebaeude().len() > 80 {
        return None;
    }
    let grund = m.gebaeude().iter().map(umriss).collect::<Vec<_>>();
    if grund
        .iter()
        .zip(m.gebaeude())
        .any(|(r, g)| r.len() < 3 || g["kontur"].as_array().is_none_or(|u| u.len() != r.len()))
        || grund.iter().map(Vec::len).sum::<usize>() > 8192
    {
        return None;
    }
    let mut geprueft = 0;
    let mut eintraege = Vec::new();
    let mut gekuerzt = false;
    'aussen: for w in &m.waende {
        let Some(z) = m.wandfuss(w) else { continue };
        let l = w.laenge();
        if l < 0.0001 {
            continue;
        }
        let n = [(w.a[1] - w.b[1]) / l, (w.b[0] - w.a[0]) / l];
        for o in &w.oeffnungen {
            if einzel.is_some_and(|id| id != o.id)
                || !matches!(o.art.as_str(), "Tür" | "Tor" | "Öffnung")
            {
                continue;
            }
            let Some(h) = o.bruestung else { continue };
            geprueft += 1;
            if geprueft > 1000 {
                gekuerzt = true;
                break 'aussen;
            }
            let schwelle = z + h;
            let mitte = w.punkt(o.ab + 0.5 * o.breite);
            for seite in [-1, 1] {
                let d = n.map(|x| x * seite as f64);
                let mut punkte = strecke(m, &feld, bezug, &grund, mitte, d);
                if punkte.is_empty() {
                    continue;
                }
                for p in &mut punkte {
                    p.differenz_m = p.modell_z.map(|z| schwelle - z)
                }
                if eintraege.len() >= 250 {
                    gekuerzt = true;
                    break 'aussen;
                }
                eintraege.push(Probe {
                    id: o.id.clone(),
                    wand: w.id.clone(),
                    ebene: w.ebene,
                    staffel: w.staffel.clone(),
                    art: o.art.clone(),
                    schwelle_z: schwelle,
                    seite,
                    punkte,
                });
            }
        }
    }
    Some(Profil{abzug_m:bezug,fest,rasterweite_m:feld.schritt_m,stand,eintraege,gekuerzt,
        hinweis:"Geländestichproben ab Öffnungsmitte im Abstand von 1 bis 5 m senkrecht zur Wand. Seite +1 entlang [−dy,dx], −1 gegenüber. Nur außerhalb der gespeicherten Kartenumrisse. Ein verdeckter oder fehlender Wert bleibt offen. Differenz = Schwelle minus DGM im Modellbezug. Positiv bedeutet Schwelle höher. Ohne Festpunkt nur Formvergleich mit gemeinsamem Medianabzug vom Dach. Kein Nachweis für Pflaster, Stufen, Rampen, Eingangsfunktion oder Höhenmaß. Änderungen und örtliche Nivellierung prüfen."})
}
