//! Getrennte Zeichnungen. Der Kartenvergleich bleibt rein visuell. Ein
//! eigener Punktnachweis erlaubt einen Vergleich im selben XYZ-Bezug.
mod entscheidung;
pub(crate) mod passpunkte;
#[cfg(test)]
mod tests;

use super::{dist, Modell, Oeffnung, Punkt, Wand};
use serde::{Deserialize, Serialize};

pub(crate) use entscheidung::{berechnen, pruefen, ruecknahme, Aenderung, Mass, Pruefung};
use entscheidung::{Korrektur, Stand};
pub(crate) use passpunkte::{Eingabe, Marke, Messstrecke};

/// Ein Eintrag gehört ausschließlich zum linken Entwurf. Die Prüfsummen
/// beschreiben den Ausgangsstand. Ein alter Stand bleibt als Beleg lesbar.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bezugspaar {
    links: Stand,
    rechts: Stand,
    pub(crate) eingabe: Eingabe,
    korrektur: Option<Korrektur>,
    #[serde(skip_serializing_if = "Option::is_none")]
    zurueckgenommen_in: Option<String>,
}

pub fn darstellung(m: &Modell, w: &Wand, o: &Oeffnung) -> String {
    m.ausbau
        .as_ref()
        .map(|a| a.stil(&o.id, &o.art, w.ebene).art)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| o.art.clone())
}

pub(crate) fn lage(m: &Modell) -> Option<(&str, &str, Punkt, f32)> {
    let l = m.lage.as_ref()?;
    let o = m.ort.as_ref()?;
    let p = &o["treffer"];
    if m.einheit != "m" || (l.faktor - 1.).abs() > 1e-8 || !o["bezug"].as_str()?.contains("25832") {
        return None;
    }
    Some((
        &l.id,
        p["id"].as_str()?.trim(),
        [p["ost"].as_f64()?, -p["nord"].as_f64()?],
        l.winkel.to_radians() as f32,
    ))
}
pub(crate) fn bezug(a: &Modell, b: &Modell) -> Option<f32> {
    let (a_id, ap, x, u) = lage(a)?;
    let (b_id, bp, y, v) = lage(b)?;
    (a_id == b_id && !a_id.trim().is_empty() && !ap.is_empty() && ap == bp && dist(x, y) < 0.02)
        .then_some(v - u)
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Objekt {
    pub wand: usize,
    pub index: usize,
    pub id: String,
    pub art: String,
    pub darstellung: String,
    pub beleg: String,
    pub staffel: String,
    pub lokaler_fuss_m: Option<f64>,
    pub versatz_m: f64,
    pub lokale_unterkante_m: Option<f64>,
    pub lokaler_sturz_m: Option<f64>,
    pub weiter_in: String,
    pub unterkante_ab_naechster_hauptebene_m: Option<f64>,
    pub mitte: Punkt,
    pub breite: f64,
    pub hoehe: Option<f64>,
    pub bruestung: Option<f64>,
    pub richtung: Punkt,
}
#[derive(Debug, Serialize)]
pub(crate) struct Paar {
    pub links: Objekt,
    pub rechts: Objekt,
    pub horizontal_m: f64,
    pub breitenunterschied_m: f64,
    pub versatzunterschied_m: f64,
    pub unterkante_ab_hauptebene_delta_m: Option<f64>,
    pub sturz_ab_hauptebene_delta_m: Option<f64>,
    pub unterkante_ab_naechster_hauptebene_delta_m: Option<f64>,
    pub befund: String,
}
fn befund(l: &Objekt, r: &Objekt) -> String {
    if l.art == r.art {
        if l.art == "Öffnung" {
            "Öffnungsart offen".into()
        } else {
            "Gleicher Fachtyp".into()
        }
    } else if l.darstellung == r.darstellung {
        format!(
            "Abweichender Fachtyp, beide als {} dargestellt",
            l.darstellung
        )
    } else if l.art == "Öffnung" || r.art == "Öffnung" {
        "Öffnungsart einseitig offen".into()
    } else {
        "Unterschiedliche Typangabe".into()
    }
}
#[derive(Debug, Serialize)]
pub(crate) struct Offen {
    pub objekt: Objekt,
    pub kandidaten: usize,
}
#[derive(Debug, Serialize)]
pub(crate) struct Abgleich {
    pub ebenen: [String; 2],
    pub suchradius_m: f64,
    pub paare: Vec<Paar>,
    pub links: Vec<Offen>,
    pub rechts: Vec<Offen>,
    pub median_horizontal_m: Option<f64>,
}
fn liste(m: &Modell, k: usize, xy: impl Fn(Punkt) -> Punkt, faktor: f64, dz: f64) -> Vec<Objekt> {
    let mut aus = Vec::new();
    for (wand, w) in m.waende.iter().enumerate().filter(|(_, w)| w.ebene == k) {
        let (a, b) = (xy(w.a), xy(w.b));
        let d = dist(a, b);
        if d < 1e-8 {
            continue;
        }
        for (index, o) in w.oeffnungen.iter().enumerate() {
            let p = xy(w.punkt(o.ab + 0.5 * o.breite));
            let fuss = m.wandfuss(w).map(|z| z * faktor + dz);
            let bruestung = o.bruestung.map(|v| v * faktor);
            let hoehe = o.hoehe.map(|v| v * faktor);
            let uk = fuss.zip(bruestung).map(|(z, h)| z + h);
            aus.push(Objekt {
                wand,
                index,
                id: o.id.clone(),
                art: o.art.clone(),
                darstellung: darstellung(m, w, o),
                beleg: o.quelle.chars().take(500).collect(),
                staffel: w.staffel.clone(),
                lokaler_fuss_m: fuss,
                versatz_m: m.dz(&w.staffel) * faktor,
                weiter_in: o.weiter_in.clone(),
                unterkante_ab_naechster_hauptebene_m: m
                    .wandfuss(w)
                    .zip(o.bruestung)
                    .zip(m.ebenen.get(k + 1).and_then(|e| e.z))
                    .and_then(|((z, h), oben)| {
                        m.ebenen[k]
                            .z
                            .filter(|v| *v < oben)
                            .map(|_| (z + h - oben) * faktor)
                    }),
                lokale_unterkante_m: uk,
                lokaler_sturz_m: uk.zip(hoehe).map(|(z, h)| z + h),
                mitte: p,
                breite: o.breite * faktor,
                hoehe,
                bruestung,
                richtung: [(b[0] - a[0]) / d, (b[1] - a[1]) / d],
            });
        }
    }
    aus
}
fn median(paare: &[Paar]) -> Option<f64> {
    let n = paare.len();
    if n == 0 {
        return None;
    }
    Some((paare[(n - 1) / 2].horizontal_m + paare[n / 2].horizontal_m) / 2.)
}
pub(crate) fn vergleichen(
    a: &Modell,
    b: &Modell,
    [i, j]: [usize; 2],
    radius: f64,
) -> Result<Abgleich, &'static str> {
    bezug(a, b).ok_or("Kein eindeutig gemeinsamer Kartenbezug.")?;
    if !(0.02..=5.).contains(&radius) {
        return Err("Suchradius zwischen 0,02 und 5 m wählen.");
    }
    if i >= a.ebenen.len() || j >= b.ebenen.len() {
        return Err("Geschoss fehlt.");
    }
    let pa = lage(a).unwrap().2;
    let pb = lage(b).unwrap().2;
    let links = liste(a, i, |p| a.lage.as_ref().unwrap().punkt(p), 1., 0.);
    let rechts = liste(
        b,
        j,
        |p| {
            let p = b.lage.as_ref().unwrap().punkt(p);
            [p[0] + (pb[0] - pa[0]), p[1] + (pb[1] - pa[1])]
        },
        1.,
        0.,
    );
    zuordnen(
        [a.ebenen[i].name.clone(), b.ebenen[j].name.clone()],
        links,
        rechts,
        radius,
    )
}

fn zuordnen(
    ebenen: [String; 2],
    links: Vec<Objekt>,
    rechts: Vec<Objekt>,
    radius: f64,
) -> Result<Abgleich, &'static str> {
    if links.len().saturating_mul(rechts.len()) > 3_000_000 || links.len() + rechts.len() > 10000 {
        return Err("Zu viele Öffnungen für den interaktiven Geschossvergleich.");
    }
    // Gegenseitig genau ein Kandidat im Suchradius. Keine erzwungene
    // Paarung bei mehreren Nachbarn. Umgekehrte Wandachsen sind zulässig.
    let mut l = vec![(0usize, 0usize); links.len()];
    let mut r = vec![(0usize, 0usize); rechts.len()];
    let g = 15f64.to_radians().cos();
    for (x, a) in links.iter().enumerate() {
        for (y, b) in rechts.iter().enumerate() {
            let (u, v) = (a.richtung, b.richtung);
            if (u[0] * v[0] + u[1] * v[1]).abs() >= g && dist(a.mitte, b.mitte) <= radius {
                l[x] = (l[x].0 + 1, y);
                r[y] = (r[y].0 + 1, x);
            }
        }
    }
    let mut paare = Vec::new();
    let mut offen = Vec::new();
    let mut frei = Vec::new();
    for (a, (n, y)) in links.into_iter().zip(&l) {
        if *n == 1 && r[*y].0 == 1 {
            let b = rechts[*y].clone();
            let versatz = b.versatz_m - a.versatz_m;
            let schwelle = b.bruestung.zip(a.bruestung).map(|(r, l)| versatz + r - l);
            paare.push(Paar {
                horizontal_m: dist(a.mitte, b.mitte),
                breitenunterschied_m: b.breite - a.breite,
                versatzunterschied_m: versatz,
                unterkante_ab_hauptebene_delta_m: schwelle,
                unterkante_ab_naechster_hauptebene_delta_m: b
                    .unterkante_ab_naechster_hauptebene_m
                    .zip(a.unterkante_ab_naechster_hauptebene_m)
                    .map(|(r, l)| r - l),
                sturz_ab_hauptebene_delta_m: schwelle
                    .zip(b.hoehe)
                    .zip(a.hoehe)
                    .map(|((d, r), l)| d + r - l),
                befund: befund(&a, &b),
                links: a,
                rechts: b,
            });
        } else {
            offen.push(Offen {
                objekt: a,
                kandidaten: *n,
            });
        }
    }
    for (b, (n, x)) in rechts.into_iter().zip(r) {
        if n != 1 || l[x].0 != 1 {
            frei.push(Offen {
                objekt: b,
                kandidaten: n,
            });
        }
    }
    paare.sort_by(|x, y| y.horizontal_m.total_cmp(&x.horizontal_m));
    Ok(Abgleich {
        ebenen,
        suchradius_m: radius,
        median_horizontal_m: median(&paare),
        paare,
        links: offen,
        rechts: frei,
    })
}
pub(crate) fn bericht(
    a: &Modell,
    b: &Modell,
    ebenen: &[[usize; 2]],
    radius: f64,
) -> Result<serde_json::Value, String> {
    let mut ab = std::collections::BTreeSet::new();
    let mut zu = std::collections::BTreeSet::new();
    let mut werte = Vec::new();
    for &[i, j] in ebenen {
        if !ab.insert(i) || !zu.insert(j) {
            return Err("Eine Ebene kommt mehrfach vor.".into());
        }
        werte.push(vergleichen(a, b, [i, j], radius)?);
    }
    if werte.is_empty() {
        return Err("Bitte die zu vergleichenden Geschosspaare angeben.".into());
    }
    Ok(
        serde_json::json!({"format":"kionov.survey/oeffnungsvergleich-1",
        "links":a.uebersicht(),"rechts":b.uebersicht(),"lageLinks":a.lage,"lageRechts":b.lage,
        "geschosspaare":ebenen,"vergleich":werte,
        "hoehenbezug":"Örtliche Koten gelten ab dem jeweiligen Modellnullpunkt. Die Differenzen der Unterkante und des Sturzes sind rechts minus links, jeweils ab eigener unversetzter Bezugsebene des gewählten Geschosspaars. Höhenversatz eingeschlossen. Kein Vergleich absoluter Höhen.",
        "verfahren":"Manuell gewählte Geschosse. Gegenseitig nur eine Öffnungsmitte im Suchradius bei maximal 15 Grad Achsabweichung. Mitte ab linkem Adresspunkt, X Ost, Y Süd. Breitenunterschied rechts minus links in Metern. Öffnungsart und Z sind keine Zuordnungskriterien. Mehrdeutigkeiten und fehlende Gegenstücke bleiben offen. Geteilte Kartenquellen. Kein Messbeleg und keine Zusammenführung."}),
    )
}

pub(crate) fn speichern(
    a: &Modell,
    b: &Modell,
    ebenen: &[[usize; 2]],
    radius: f64,
    p: &std::path::Path,
) -> Result<(), String> {
    if !p
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
    {
        return Err("Neue Vergleichsdatei mit Endung .json wählen.".into());
    }
    super::agentenlauf::schreiben(p, &bericht(a, b, ebenen, radius)?)
}
