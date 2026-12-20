//! Anschlüsse von auf einer Achse gestapelten Wänden verschiedener Gebäudeteile.
//! Der Entwurf behält seine Eingabehöhen. Erst die bestätigte Fuge begrenzt
//! den unteren Wandkörper am beweglichen Fuß der oberen Wand.
use super::{dist, Modell, Wand};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const EPS: f64 = 1e-6;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Fuge {
    pub unten: String,
    pub oben: String,
    pub beleg: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Befund {
    pub unten: String,
    pub oben: String,
    pub anschluss_z: f64,
    pub eingabe_kopf_z: f64,
    pub hoehe_unten: f64,
    pub hoehe_oben: f64,
    pub laenge: f64,
    pub ueberdeckung: f64,
    pub gegenlaeufig: bool,
    pub frei: bool,
    pub hindernis: Option<String>,
    pub beleg: Option<String>,
    pub dachbindung_unten: bool,
}

fn gleiche_kante(a: &Wand, b: &Wand) -> bool {
    (dist(a.a, b.a) <= EPS && dist(a.b, b.b) <= EPS)
        || (dist(a.a, b.b) <= EPS && dist(a.b, b.a) <= EPS)
}
fn eingabe(m: &Modell, w: &Wand) -> Option<(f64, f64)> {
    let z = m.wandfuss(w)?;
    Some((z, z + w.hoehe.or(m.ebenen.get(w.ebene)?.hoehe)?))
}
fn grund(m: &Modell, a: &Wand, b: &Wand) -> Result<(), String> {
    let fehler = |s: &str| format!("{} → {} · {s}", a.id, b.id);
    if a.staffel == b.staffel || !gleiche_kante(a, b) {
        return Err(fehler("Die Wandachsen müssen sich von Ende zu Ende decken und zu zwei unterschiedlichen Gebäudeteilen gehören."));
    }
    let Some(((start, ende), (fuss, kopf))) = eingabe(m, a).zip(eingabe(m, b)) else {
        return Err(fehler("Beide Wandhöhen und beide Fußpunktkoten belegen."));
    };
    if fuss - start <= EPS || fuss > ende + EPS || kopf - ende <= EPS {
        return Err(fehler("Die obere Wand muss innerhalb der unteren beginnen und über deren Eingabehöhe hinausreichen. Höhenbezug prüfen."));
    }
    if !a.oeffnungen.is_empty()
        || !b.oeffnungen.is_empty()
        || m.waende
            .iter()
            .flat_map(|w| &w.oeffnungen)
            .any(|o| o.weiter_in == a.id || o.weiter_in == b.id)
    {
        return Err(fehler(
            "Anschlüsse mit Öffnungen oder durchgehenden Laibungen brauchen einen eigenen Schnitt.",
        ));
    }
    Ok(())
}
fn deckung(a: &Wand, b: &Wand) -> Option<(f64, bool)> {
    let (u, v) = (a.station(b.a), a.station(b.b));
    let l = a.laenge().min(u.max(v)) - u.min(v).max(0.);
    if l <= EPS || dist(a.punkt(u), b.a) > EPS || dist(a.punkt(v), b.b) > EPS {
        return None;
    }
    Some((l, u > v))
}

impl Modell {
    pub(crate) fn wandfuge(&self, w: &Wand) -> Option<&Fuge> {
        self.wandfugen.iter().find(|f| f.unten == w.id)
    }
    pub fn wandhoehe(&self, w: &Wand) -> Option<f64> {
        if let Some(f) = self.wandfuge(w) {
            let oben = self.waende.iter().find(|v| v.id == f.oben)?;
            return Some(self.wandfuss(oben)? - self.wandfuss(w)?);
        }
        w.hoehe.or(self.ebenen.get(w.ebene)?.hoehe)
    }
    pub(super) fn fugen_pruefen(&self) -> Result<(), String> {
        if self.wandfugen.is_empty() {
            return Ok(());
        }
        let mut benutzt = BTreeSet::new();
        let wer = self
            .waende
            .iter()
            .map(|w| (&w.id, w))
            .collect::<BTreeMap<_, _>>();
        for f in &self.wandfugen {
            if f.beleg.trim().is_empty()
                || f.beleg.len() > 6000
                || !benutzt.insert(&f.unten)
                || !benutzt.insert(&f.oben)
            {
                return Err(
                    "Für jede Wand höchstens eine Anschlussfuge mit eigenem Beleg angeben.".into(),
                );
            }
            let suche = |id: &String| {
                wer.get(id).copied().ok_or_else(|| {
                    format!(
                        "{id} · Wand der Anschlussfuge fehlt. Vor dem Löschen die Bindung lösen."
                    )
                })
            };
            grund(self, suche(&f.unten)?, suche(&f.oben)?)?;
        }
        Ok(())
    }
    /// Beide Seiten der Fuge stehen unter dem jeweiligen Fixierungsschutz.
    pub(crate) fn fugen_schutz(&self, alt: &Modell) -> Result<(), String> {
        for w in alt.waende.iter().filter(|w| w.fixiert) {
            let aus = |f: &&Fuge| f.unten == w.id || f.oben == w.id;
            let f = alt.wandfugen.iter().find(aus);
            if self.wandfugen.iter().find(aus) != f
                || f.is_some()
                    && self.waende.iter().find(|n| n.id == w.id).is_none_or(|n| {
                        self.wandhoehe(n) != alt.wandhoehe(w) || self.wandfuss(n) != alt.wandfuss(w)
                    })
            {
                return Err(format!(
                    "{} · Die Wand ist fixiert. Der Anschluss an der Fuge bleibt geschützt.",
                    w.id
                ));
            }
        }
        Ok(())
    }
    pub(crate) fn verbinden(&mut self, neu: Vec<Fuge>) -> Result<(), String> {
        if neu.is_empty() {
            return Err("Die zwei Anschlusswände angeben.".into());
        }
        let mut pruefung = self.clone();
        pruefung.wandfugen.extend(neu);
        pruefung.fugen_pruefen()?;
        pruefung.fugen_schutz(self)?;
        self.wandfugen = pruefung.wandfugen;
        Ok(())
    }

    /// Kollineare Nennachsen im Grundriss und Schnitt. Bekannte Dicken oder
    /// angenommene Darstellungsstärken sind keine Achs- oder Höhenbelege.
    pub(crate) fn anschluesse(&self) -> Vec<Befund> {
        if self.staffeln.is_empty() {
            return Vec::new();
        }
        let mut daten = self
            .waende
            .iter()
            .filter_map(|w| {
                let (z, h) = eingabe(self, w)?;
                Some((
                    w,
                    z,
                    h,
                    w.a[0].min(w.b[0]),
                    w.a[0].max(w.b[0]),
                    w.a[1].min(w.b[1]),
                    w.a[1].max(w.b[1]),
                ))
            })
            .collect::<Vec<_>>();
        daten.sort_by(|x, y| x.3.total_cmp(&y.3));
        let mut treffer = Vec::new();
        for (i, u) in daten.iter().enumerate() {
            for v in &daten[i + 1..] {
                if v.3 > u.4 + EPS {
                    break;
                }
                if u.5 > v.6 + EPS || v.5 > u.6 + EPS || u.0.staffel == v.0.staffel {
                    continue;
                }
                let (a, b) = if u.1 <= v.1 { (u, v) } else { (v, u) };
                if a.2 < b.1 - EPS {
                    continue;
                }
                let (w, o) = (a.0, b.0);
                let Some((l, gegen)) = deckung(w, o) else {
                    continue;
                };
                let f = self.wandfuge(w).filter(|f| f.oben == o.id);
                if f.is_none() && a.1 + self.wandhoehe(w).unwrap_or(0.) <= b.1 + EPS {
                    continue;
                }
                let hindernis = if f.is_some() {
                    None
                } else if w.fixiert || o.fixiert {
                    Some("Eine Wand ist fixiert.".into())
                } else if self.wandfugen.iter().any(|q| {
                    [&q.oben, &q.unten]
                        .iter()
                        .any(|id| **id == w.id || **id == o.id)
                }) {
                    Some("Eine Wand ist schon an eine andere Fuge gebunden.".into())
                } else {
                    grund(self, w, o).err()
                };
                let dachbindung_unten = self.ausbau.as_ref().is_some_and(|s| {
                    s.ans_dach
                        .iter()
                        .any(|id| id == &w.id || (id == "*" && w.ebene + 1 == self.ebenen.len()))
                });
                treffer.push(Befund {
                    unten: w.id.clone(),
                    oben: o.id.clone(),
                    anschluss_z: b.1,
                    eingabe_kopf_z: a.2,
                    hoehe_unten: b.1 - a.1,
                    hoehe_oben: b.2 - b.1,
                    laenge: l,
                    ueberdeckung: (a.2.min(b.2) - b.1).max(0.),
                    gegenlaeufig: gegen,
                    frei: hindernis.is_none() && f.is_none(),
                    hindernis,
                    beleg: f.map(|q| q.beleg.clone()),
                    dachbindung_unten,
                });
                if treffer.len() >= 1024 {
                    return treffer;
                }
            }
        }
        treffer
    }
}
