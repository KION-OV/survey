//! Zusätzliche Folgen der direkten Bearbeitung über die einzelne Wand hinaus.
use super::{dist, Dach, Modell, Punkt, Wand, EPS};
use crate::atelier::{raum::fassade::schnittstation, Seite};

fn innen(w: &Wand, p: Punkt) -> bool {
    let x = w.station(p);
    x > EPS && x < w.laenge() - EPS && dist(w.punkt(x), p) <= EPS
}

fn auf_achse(w: &Wand, p: Punkt) -> bool {
    let x = w.station(p);
    dist(w.punkt(x.clamp(0., w.laenge())), p) <= EPS
}

fn deckung(w: &Wand, v: &Wand) -> bool {
    let a = w.station(v.a);
    let b = w.station(v.b);
    dist(w.punkt(a), v.a) <= EPS
        && dist(w.punkt(b), v.b) <= EPS
        && w.laenge().min(a.max(b)) - a.min(b).max(0.) > EPS
}

fn kreuz(w: &Wand, v: &Wand) -> bool {
    schnittstation(w, v.a, v.b)
        .is_some_and(|x| x > EPS && x < w.laenge() - EPS && innen(v, w.punkt(x)))
}

fn im_loch(w: &Wand, p: Punkt) -> bool {
    let x = w.station(p);
    auf_achse(w, p)
        && w.oeffnungen
            .iter()
            .any(|o| x > o.ab + EPS && x < o.ab + o.breite - EPS)
}

fn anschluss(w: &Wand, v: &Wand, neu: &Wand, nachbar: &Wand) -> Result<(), String> {
    let fehler = |grund: &str| format!("{} und {} · {grund}", w.id, v.id);
    let gemeinsam = |x: &Wand, y: &Wand| {
        [x.a, x.b]
            .iter()
            .any(|&p| dist(p, y.a) <= EPS || dist(p, y.b) <= EPS)
    };
    if gemeinsam(w, v) && !gemeinsam(neu, nachbar) {
        return Err(fehler(
            "Die Änderung würde eine Wandecke lösen. Den Anschluss im Grundriss verschieben.",
        ));
    }
    if deckung(neu, nachbar) && !deckung(w, v) {
        return Err(fehler("Die Achsen würden sich überlagern."));
    }
    if kreuz(neu, nachbar) && !kreuz(w, v) {
        return Err(fehler("Die Wände würden sich kreuzen."));
    }
    for (alt, a, wand, b) in [(w, v, neu, nachbar), (v, w, nachbar, neu)] {
        for (p, q) in [(a.a, b.a), (a.b, b.b)] {
            if innen(alt, p) && !auf_achse(wand, q) {
                return Err(fehler("Die Änderung würde einen T-Anschluss lösen."));
            }
            if im_loch(wand, q) && !im_loch(alt, p) {
                return Err(fehler("Der Wandanschluss liegt in einer Öffnung."));
            }
        }
    }
    Ok(())
}

fn geschosse(alt: &Modell, neu: &Modell, k: usize) -> Result<(), String> {
    let e = &neu.ebenen[k];
    let Some(z) = e.z else { return Ok(()) };
    for (i, v) in neu.ebenen.iter().enumerate().filter(|(i, _)| *i != k) {
        let Some(y) = v.z else { continue };
        let (unten, oben, abstand) = if i < k { (i, k, z - y) } else { (k, i, y - z) };
        let a = &neu.ebenen[unten];
        let b = &neu.ebenen[oben];
        let fehler = |t: &str| format!("{} → {} · {t}", a.name, b.name);
        if abstand <= EPS {
            return Err(fehler(
                "Die Fußbodenhöhen müssen von unten nach oben ansteigen.",
            ));
        }
        // Fehlt der Aufbau, ist nur die lichte Höhe überprüfbar. Aus einem
        // freien Restmaß wird weder eine Platte noch eine Stärke erzeugt.
        if oben != unten + 1 {
            continue;
        }
        let rest = |m: &Modell| -> Option<f64> {
            let a = &m.ebenen[unten];
            let b = &m.ebenen[oben];
            let mut frei = b.z? - a.z?;
            if let Some(h) = a.hoehe {
                frei -= h;
            }
            if let Some(aufbau) = &b.aufbau {
                frei -= aufbau.roh + aufbau.aufbau;
            }
            Some(frei)
        };
        if rest(neu).is_some_and(|r| r < -EPS && rest(alt).is_none_or(|v| r < v - EPS)) {
            return Err(fehler(
                "Lichte Höhe und vorhandener Plattenaufbau passen nicht zwischen die Fußböden.",
            ));
        }
    }
    Ok(())
}

impl Modell {
    pub(crate) fn dachbindung(&self, w: &Wand) -> bool {
        self.wandfuge(w).is_none()
            && self.ausbau.as_ref().is_some_and(|s| {
                s.ans_dach
                    .iter()
                    .any(|id| id == &w.id || id == "*" && w.ebene + 1 == self.ebenen.len())
            })
    }

    /// Die absolute Unterkante am Achspunkt ist nur mit einer eindeutig
    /// zugeordneten Dachfläche und ihrer dokumentierten Dicke bestimmbar.
    pub(crate) fn wandabschluss(&self, w: &Wand, p: Punkt) -> Option<f64> {
        let fuss = self.wandfuss(w)?;
        if !self.dachbindung(w) {
            return Some(fuss + self.wandhoehe(w)?);
        }
        let mut oben: Option<f64> = None;
        for d in self
            .dachlagen()
            .iter()
            .filter(|d| d.staffel == w.staffel && d.traufe > fuss)
        {
            for seite in d.seiten() {
                if enthaelt(&seite, p) {
                    let z = seite.hoehe(d, p) - d.dicke?;
                    if z <= fuss || oben.is_some_and(|h| (z - h).abs() > EPS) {
                        return None;
                    }
                    oben = Some(z);
                }
            }
        }
        oben
    }
}

fn oeffnungen(w: &Wand, hoehe: Option<f64>) -> Result<(), String> {
    let Some(h) = hoehe else { return Ok(()) };
    for o in &w.oeffnungen {
        if !o.weiter_in.is_empty() {
            continue;
        }
        // Auch mit nur einem Höhenmaß kann eine Öffnung bereits unmöglich
        // sein. Keine Brüstung von null zum fehlenden zweiten Maß ergänzen.
        if o.bruestung.is_some_and(|z| z >= h) || o.hoehe.is_some_and(|v| v > h + EPS) {
            return Err(format!(
                "{} · Die Unterkante oder lichte Höhe passt nicht in {}.",
                o.id, w.id
            ));
        }
        if o.ab <= EPS
            && o.ab + o.breite >= w.laenge() - EPS
            && o.bruestung.is_some_and(|b| b <= EPS)
            && o.hoehe.is_some_and(|v| v >= h - EPS)
        {
            return Err(format!(
                "{} · Die Öffnung würde die gesamte Wand {} belegen.",
                o.id, w.id
            ));
        }
    }
    Ok(())
}

fn enthaelt(s: &Seite, p: Punkt) -> bool {
    s.ring
        .iter()
        .zip(s.ring.iter().cycle().skip(1))
        .all(|(a, b)| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) >= -EPS)
}

/// Die Knicke zwischen Dachflächen gehören zur Prüfung. Allein an den
/// Öffnungsecken bliebe eine dazwischenliegende Traufe unentdeckt.
fn dachkopf(
    w: &Wand,
    fuss: Option<f64>,
    vorher: Option<f64>,
    alt: &[Dach],
    neu: &[Dach],
    aenderung: bool,
    oben: &[(f64, f64, f64, &str)],
) -> Result<(), String> {
    for (alt, d) in alt.iter().zip(neu).filter(|(_, d)| d.staffel == w.staffel) {
        if !aenderung && alt == d {
            continue;
        }
        for seite in d.seiten() {
            let mut xs = vec![0., w.laenge()];
            for (&a, &b) in seite.ring.iter().zip(seite.ring.iter().cycle().skip(1)) {
                if let Some(x) = schnittstation(w, a, b) {
                    xs.push(x);
                }
            }
            xs.retain(|x| enthaelt(&seite, w.punkt(*x)));
            if xs.is_empty() {
                continue;
            }
            let Some(z) = fuss else {
                return Err(format!(
                    "{} · Für die Dachbindung zuerst die Fußbodenhöhe ergänzen.",
                    w.id
                ));
            };
            let war_aktiv = vorher.is_some_and(|v| alt.traufe > v);
            let aktiv = d.traufe > z;
            if !aktiv && !war_aktiv {
                continue;
            }
            if w.fixiert && alt != d {
                return Err(format!(
                    "{} ist fixiert. Der Wandkopf folgt diesem Dach.",
                    w.id
                ));
            }
            if !aktiv {
                return Err(format!(
                    "{} · Die Traufe würde die Dachbindung am Wandfuß lösen.",
                    w.id
                ));
            }
            for &(a, b, sturz, id) in oben {
                for x in xs.iter().copied().chain([a, b]) {
                    if x < a - EPS || x > b + EPS || !enthaelt(&seite, w.punkt(x)) {
                        continue;
                    }
                    // Die vorhandene Dachstärke nach unten berücksichtigen.
                    // Bei offener Stärke ist nur die Dachfläche bekannt.
                    let mut kopf = seite.hoehe(d, w.punkt(x));
                    if let Some(t) = d.dicke {
                        kopf -= t;
                    }
                    if z + sturz > kopf + EPS {
                        return Err(format!(
                            "{id} · Der Sturz schneidet das gebundene Dach an {}.",
                            w.id
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn massfolgen(alt: &Modell, neu: &Modell) -> Result<(), String> {
    // Dieser Vergleich ist nur für Mess- und Geometrieänderungen am
    // selben Objektbestand definiert. Einfügen und Löschen prüfen eigene Wege.
    if alt.ebenen.len() != neu.ebenen.len()
        || alt.waende.len() != neu.waende.len()
        || alt
            .waende
            .iter()
            .zip(&neu.waende)
            .any(|(a, b)| a.id != b.id)
        || alt.einheit != neu.einheit
    {
        return Ok(());
    }
    for (k, (a, b)) in alt.ebenen.iter().zip(&neu.ebenen).enumerate() {
        if a.z != b.z || a.hoehe != b.hoehe || a.aufbau != b.aufbau {
            geschosse(alt, neu, k)?;
        }
    }
    let vorher = alt.dachlagen();
    let nachher = neu.dachlagen();
    let dach_geaendert = vorher != nachher;
    let weiter = neu.fortsetzungen()?;
    for (k, (w, n)) in alt.waende.iter().zip(&neu.waende).enumerate() {
        let fuss = neu.wandfuss(n);
        let verschoben = alt.wandfuss(w) != fuss || alt.wandhoehe(w) != neu.wandhoehe(n);
        let bindung = alt.dachbindung(w) != neu.dachbindung(n);
        let nur_fixierung = w.fixiert != n.fixiert
            && *w
                == (Wand {
                    fixiert: w.fixiert,
                    ..n.clone()
                });
        let andere_geometrie = (w != n && !nur_fixierung) || bindung;
        if w.fixiert && (andere_geometrie || verschoben) {
            return Err(format!(
                "{} ist fixiert. Auch Fußpunkt, Wandhöhe und Öffnungen bleiben geschützt.",
                w.id
            ));
        }
        if andere_geometrie || verschoben {
            oeffnungen(n, neu.wandhoehe(n))?;
        }
        if w.a != n.a || w.b != n.b || w.oeffnungen != n.oeffnungen {
            for (j, v) in alt
                .waende
                .iter()
                .enumerate()
                .filter(|(j, v)| *j != k && w.ebene == v.ebene && w.staffel == v.staffel)
            {
                anschluss(w, v, n, &neu.waende[j])?;
            }
        }
        if !neu.dachbindung(n) {
            continue;
        }
        let fort = weiter.get(&k).map(Vec::as_slice).unwrap_or_default();
        let betroffen = andere_geometrie
            || verschoben
            || fort.iter().any(|f| {
                let host = &neu.waende[f.wand];
                host != &alt.waende[f.wand]
                    || neu.wandfuss(host) != alt.wandfuss(&alt.waende[f.wand])
            });
        if !betroffen && !dach_geaendert {
            continue;
        }
        let mut felder = n
            .oeffnungen
            .iter()
            .filter(|o| o.weiter_in.is_empty())
            .filter_map(|o| {
                Some((
                    o.ab,
                    o.ab + o.breite,
                    o.bruestung? + o.hoehe?,
                    o.id.as_str(),
                ))
            })
            .collect::<Vec<_>>();
        for f in fort {
            let o = &neu.waende[f.wand].oeffnungen[f.loch];
            felder.push((f.von, f.bis, f.hoehe, &o.id));
        }
        dachkopf(
            n,
            fuss,
            alt.wandfuss(w),
            &vorher,
            &nachher,
            betroffen,
            &felder,
        )?;
    }
    Ok(())
}
