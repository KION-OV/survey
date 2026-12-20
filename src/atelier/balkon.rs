//! Rechteckige, übereinanderliegende Balkonplatten mit gemeinsamem
//! Wandanschluss. Die Vorderkante wird entlang der Wandnormalen versetzt.
//! Die Bauteile gehören nur dann zusammen, wenn auch ihre Höhen passen.
use super::{ausbau::Detail, bildbezug, Modell, Punkt, Wand};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const TOL: f64 = 0.005;
fn gleich(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOL
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Vorschlag {
    pub wand: String,
    pub bisher_m: f64,
    pub tiefe_m: f64,
    pub flaechen: Vec<usize>,
    pub details: Vec<usize>,
    pub bilder: Vec<usize>,
    pub beleg: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Aenderung {
    pub auftrag: Vorschlag,
    pub manuell: bool,
    pub waende: Vec<String>,
    achse: [Punkt; 2],
    flaechen: Vec<super::Flaeche>,
    details: Vec<Detail>,
}
#[derive(Clone, Debug)]
pub struct Verband {
    pub daten: Vorschlag,
    pub waende: Vec<String>,
    richtung: Punkt,
}
#[derive(Clone, Copy)]
struct Rahmen {
    von: f64,
    bis: f64,
    tiefe: f64,
}
fn abstand(p: Punkt, a: Punkt, n: Punkt) -> f64 {
    (p[0] - a[0]) * n[0] + (p[1] - a[1]) * n[1]
}
fn schiebe(p: &mut [f64], n: Punkt, d: f64) {
    p[0] += n[0] * d;
    p[1] += n[1] * d;
}
impl Rahmen {
    fn aus(w: &Wand, n: Punkt, ring: &[Punkt]) -> Option<Self> {
        if ring.len() != 4 {
            return None;
        }
        let mut t = [0.; 4];
        let mut d = [0.; 4];
        for (i, &p) in ring.iter().enumerate() {
            t[i] = w.station(p);
            d[i] = abstand(p, w.a, n);
        }
        let von = t.iter().copied().reduce(f64::min)?;
        let bis = t.iter().copied().reduce(f64::max)?;
        let tiefe = d.iter().copied().reduce(f64::max)?;
        if von < -TOL || bis > w.laenge() + TOL || bis - von < 0.05 || tiefe < 0.05 {
            return None;
        }
        for s in [von, bis] {
            for z in [0., tiefe] {
                if !(0..4).any(|i| gleich(t[i], s) && gleich(d[i], z)) {
                    return None;
                }
            }
        }
        Some(Self { von, bis, tiefe })
    }
    fn deckt(self, q: Self) -> bool {
        gleich(q.von, self.von) && gleich(q.bis, self.bis) && gleich(q.tiefe, self.tiefe)
    }
}

#[derive(Clone, Copy)]
enum Quelle {
    Flaeche(usize),
    Detail(usize),
}
struct Platte {
    ort: Quelle,
    rahmen: Rahmen,
    z: Vec<f64>,
}

fn vertikal(d: &Detail) -> bool {
    d.kopien_staffeln.is_empty()
        && d.versatz
            .iter()
            .all(|v| v[0].abs() < 1e-6 && v[1].abs() < 1e-6)
}

impl Modell {
    /// Nur vollständige Reihen anbieten. Kopien in anderen Geschossen
    /// dürfen nach der Korrektur nicht neben oder vor ihrer Platte liegen.
    pub fn balkon(&self, w: &Wand) -> Option<Verband> {
        if self.einheit != "m"
            || (self.flaechen.is_empty()
                && self
                    .ausbau
                    .as_ref()
                    .is_none_or(|a| !a.details.iter().any(|d| d.art == "Platte")))
        {
            return None;
        }
        let n =
            super::raum::schatten::aussenseite(w, 0., w.laenge(), &self.platten(w.ebene).ok()?)?;
        let plattendatum = self.wandfuss(w)?;
        let dz = self.dz(&w.staffel);
        let mut platten = Vec::new();
        for (i, p) in self.flaechen.iter().enumerate() {
            if p.staffel != w.staffel {
                continue;
            }
            if let Some(rahmen) = Rahmen::aus(w, n, &p.kontur) {
                platten.push(Platte {
                    ort: Quelle::Flaeche(i),
                    rahmen,
                    z: vec![p.z + dz],
                });
            }
        }
        for (i, d) in self.ausbau.iter().flat_map(|a| &a.details).enumerate() {
            if d.art != "Platte"
                || d.staffel != w.staffel
                || d.dach
                || d.verdeckt
                || !vertikal(d)
                || d.punkte.len() != 4
            {
                continue;
            }
            let ring = d.punkte.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>();
            if let Some(rahmen) = Rahmen::aus(w, n, &ring) {
                let z = d.punkte[0][2];
                if d.punkte.iter().any(|p| !gleich(p[2], z)) {
                    continue;
                }
                platten.push(Platte {
                    ort: Quelle::Detail(i),
                    rahmen,
                    z: d.kopien().map(|v| z + v[2] + dz).collect(),
                });
            }
        }
        let mut hier = platten
            .iter()
            .filter(|p| p.z.iter().any(|&a| gleich(a, plattendatum)));
        let r = hier.next()?.rahmen;
        if hier.next().is_some() {
            return None;
        }
        let mut flaechen = vec![];
        let mut details = vec![];
        let mut waende = vec![];
        let mut lagen = vec![];
        for p in platten.into_iter().filter(|p| r.deckt(p.rahmen)) {
            for z in p.z {
                let mut treffer = self.waende.iter().filter(|t| {
                    t.staffel == w.staffel
                        && self.wandfuss(t).is_some_and(|x| gleich(x, z))
                        && ((super::dist(w.a, t.a) < TOL && super::dist(w.b, t.b) < TOL)
                            || (super::dist(w.a, t.b) < TOL && super::dist(w.b, t.a) < TOL))
                });
                let t = treffer.next()?;
                if treffer.next().is_some() || waende.contains(&t.id) {
                    return None;
                }
                if let Quelle::Flaeche(i) = p.ort {
                    if self.flaechen[i].ebene != t.ebene {
                        return None;
                    }
                }
                let a = super::raum::schatten::aussenseite(
                    t,
                    0.,
                    t.laenge(),
                    &self.platten(t.ebene).ok()?,
                )?;
                if n[0] * a[0] + n[1] * a[1] < 0.999 {
                    return None;
                }
                waende.push(t.id.clone());
                lagen.push((z, self.wandhoehe(t)?));
            }
            match p.ort {
                Quelle::Flaeche(i) => flaechen.push(i),
                Quelle::Detail(i) => details.push(i),
            }
        }
        for (i, d) in self.ausbau.iter().flat_map(|a| &a.details).enumerate() {
            if d.staffel != w.staffel
                || d.dach
                || d.verdeckt
                || d.art == "Platte"
                || d.punkte.is_empty()
            {
                continue;
            }
            let im_grundriss = |v: [f64; 3]| {
                d.punkte.iter().all(|p| {
                    let q = [p[0] + v[0], p[1] + v[1]];
                    let station = w.station(q);
                    let ab = abstand(q, w.a, n);
                    (r.von - TOL..=r.bis + TOL).contains(&station)
                        && (-TOL..=r.tiefe + TOL).contains(&ab)
                })
            };
            let passt = |v: [f64; 3]| {
                im_grundriss(v)
                    && lagen.iter().any(|&(z, h)| {
                        d.punkte
                            .iter()
                            .all(|p| (z - TOL..=z + h + TOL).contains(&(p[2] + v[2] + dz)))
                    })
            };
            if !d.kopien().any(passt) {
                continue;
            }
            // Keine ganz an der Wand liegenden Details oder reinen
            // Fassadenbehänge als Geländer verschieben.
            if d.punkte
                .iter()
                .all(|p| abstand([p[0], p[1]], w.a, n) <= r.tiefe * 0.5)
            {
                continue;
            }
            if !vertikal(d)
                || !d.kopien().all(passt)
                || d.sonnenschutz.is_some()
                || !matches!(
                    d.art.as_str(),
                    "Stab"
                        | "Rohr"
                        | "Geländer"
                        | "Glasgeländer"
                        | "Holzgeländer"
                        | "Handlauf"
                        | "Brüstung"
                        | "Fläche"
                )
            {
                return None;
            }
            details.push(i);
        }
        details.sort_unstable();
        Some(Verband {
            richtung: n,
            waende,
            daten: Vorschlag {
                wand: w.id.clone(),
                bisher_m: r.tiefe,
                tiefe_m: r.tiefe,
                flaechen,
                details,
                bilder: vec![],
                beleg: String::new(),
            },
        })
    }

    pub fn balkon_vorschlag(&self, v: &Vorschlag, manuell: bool) -> Result<Self, String> {
        let w = self
            .waende
            .iter()
            .find(|w| w.id == v.wand)
            .ok_or("Bezugswand fehlt.")?;
        let gruppe=self.balkon(w).ok_or("Kein eindeutiger gemeinsamer Plattenanschluss. Wandachse, Ebenen und Wiederholungen prüfen.")?;
        let alt = &gruppe.daten;
        let ids = |a: &[usize], b: &[usize]| {
            let mut l = a.to_vec();
            l.sort_unstable();
            l == b
        };
        if !ids(&v.flaechen, &alt.flaechen)
            || !ids(&v.details, &alt.details)
            || !gleich(v.bisher_m, alt.bisher_m)
        {
            return Err(format!("Zuordnung oder Ausgangsmaß hat sich geändert. Flächen {:?}, Details {:?}, Tiefe {:.3} m kontrollieren.",alt.flaechen,alt.details,alt.bisher_m));
        }
        if self
            .waende
            .iter()
            .any(|w| w.fixiert && gruppe.waende.contains(&w.id))
        {
            return Err("Eine zugehörige Wand ist fixiert.".into());
        }
        let bilder = bildbezug::bildfolge(&self.quellen);
        if v.bilder.len() > 48
            || (!manuell && v.bilder.is_empty())
            || v.bilder.iter().any(|&n| n == 0 || n > bilder.len())
            || v.bilder.iter().collect::<BTreeSet<_>>().len() != v.bilder.len()
            || v.beleg.trim().is_empty()
            || v.beleg.len() > 4096
        {
            return Err("Begründung und gültige Bildbelege prüfen.".into());
        }
        let n = gruppe.richtung;
        let vorher = alt.bisher_m;
        let delta = v.tiefe_m - vorher;
        if !(0.05..=100.).contains(&v.tiefe_m)
            || delta.abs() < 0.0001
            || self.waende.iter().any(|w| {
                gruppe.waende.contains(&w.id) && w.dicke.is_some_and(|d| v.tiefe_m <= d * 0.5)
            })
        {
            return Err(
                "Geänderte, positive Ausladung ab Wandachse über die Wand hinaus erforderlich."
                    .into(),
            );
        }
        let mut neu = self.clone();
        let art = if manuell {
            "Manuelle Eingabe"
        } else {
            "Bildannahme"
        };
        let beleg = format!(
            "{} · {art} · Ausladung ab Wandachse {:.3} → {:.3} m · {}",
            w.id,
            vorher,
            v.tiefe_m,
            v.beleg.trim()
        );
        let mut schritt = Aenderung {
            auftrag: v.clone(),
            manuell,
            waende: gruppe.waende,
            achse: [w.a, w.b],
            flaechen: vec![],
            details: vec![],
        };
        for &i in &v.flaechen {
            let f = &mut neu.flaechen[i];
            schritt.flaechen.push(f.clone());
            for p in &mut f.kontur {
                if abstand(*p, w.a, n) > vorher * 0.5 {
                    schiebe(p, n, delta)
                }
            }
            f.quelle.push_str(&format!(" · {beleg}"));
        }
        if let Some(a) = &mut neu.ausbau {
            for &i in &v.details {
                let d = &mut a.details[i];
                schritt.details.push(d.clone());
                let (lo, hi) = d
                    .punkte
                    .iter()
                    .map(|p| abstand([p[0], p[1]], w.a, n))
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), s| {
                        (a.min(s), b.max(s))
                    });
                let verschieben = lo > vorher * 0.5;
                if !verschieben && hi + delta <= lo + TOL || verschieben && lo + delta <= 0. {
                    return Err(format!(
                        "{} · Die neue Vorderkante würde das Detail umkehren.",
                        d.name
                    ));
                }
                for p in &mut d.punkte {
                    let t = abstand([p[0], p[1]], w.a, n);
                    let anteil = if d.art == "Platte" {
                        if t > vorher * 0.5 {
                            1.
                        } else {
                            0.
                        }
                    } else if verschieben {
                        1.
                    } else {
                        (t - lo) / (hi - lo)
                    };
                    schiebe(p, n, anteil * delta);
                }
                d.quelle.push_str(&format!(" · {beleg}"));
            }
        }
        neu.ausladungen.push(schritt);
        neu.pruefen()?;
        let k = neu
            .balkon(w)
            .ok_or("Geänderter Anschluss ist nicht mehr eindeutig.")?;
        if !gleich(k.daten.bisher_m, v.tiefe_m)
            || !ids(&v.flaechen, &k.daten.flaechen)
            || !ids(&v.details, &k.daten.details)
        {
            return Err("Platten oder angeschlossene Teile würden nach der Änderung eine andere Gruppe bilden.".into());
        }
        Ok(neu)
    }
}
impl Modell {
    pub fn letzte_ausladung(&self, wand: &str) -> Option<usize> {
        self.ausladungen
            .iter()
            .rposition(|v| v.waende.iter().any(|id| id == wand))
    }
    pub(super) fn ausladungen_pruefen(&self) -> Result<(), String> {
        if self.ausladungen.len() > 512 {
            return Err("Zu viele Korrekturen der Balkontiefe.".into());
        }
        let n = bildbezug::bildfolge(&self.quellen).len();
        for v in &self.ausladungen {
            let a = &v.auftrag;
            if a.flaechen.len() != v.flaechen.len()
                || a.details.len() != v.details.len()
                || v.waende.is_empty()
                || !v.waende.contains(&a.wand)
                || (!v.manuell && a.bilder.is_empty())
                || a.bilder.iter().any(|&i| i == 0 || i > n)
                || a.beleg.trim().is_empty()
                || a.beleg.len() > 4096
                || a.bisher_m <= 0.
                || a.tiefe_m <= 0.
            {
                return Err("Historie der Plattenkorrektur ist unvollständig.".into());
            }
        }
        Ok(())
    }
    /// Rekonstruktion des letzten Schritts mit dem heutigen Kontext.
    /// Bei einer abweichenden Gruppe oder einer zwischenzeitlichen Korrektur
    /// keine alten Detailstände zurückschreiben.
    pub fn ausladung_zurueck(&self, wand: &str) -> Result<Self, String> {
        let mut alt = self.clone();
        let k = self
            .letzte_ausladung(wand)
            .ok_or("Keine Plattenkorrektur für diese Wand.")?;
        let e = alt.ausladungen.remove(k);
        let a = &e.auftrag;
        let fehler = "Plattenanschluss oder Details inzwischen verändert.";
        let w = alt.waende.iter().find(|w| w.id == a.wand).ok_or(fehler)?;
        if e.achse != [w.a, w.b]
            || a.flaechen.len() != e.flaechen.len()
            || a.details.len() != e.details.len()
        {
            return Err(fehler.into());
        }
        for (&i, f) in a.flaechen.iter().zip(&e.flaechen) {
            *alt.flaechen.get_mut(i).ok_or(fehler)? = f.clone();
        }
        for (&i, d) in a.details.iter().zip(&e.details) {
            *alt.ausbau
                .as_mut()
                .and_then(|b| b.details.get_mut(i))
                .ok_or(fehler)? = d.clone();
        }
        alt.pruefen()?;
        let kontrolle = alt.balkon_vorschlag(a, e.manuell)?;
        if kontrolle.flaechen != self.flaechen
            || kontrolle.ausbau != self.ausbau
            || kontrolle.ausladungen.last() != Some(&e)
        {
            return Err(fehler.into());
        }
        Ok(alt)
    }
}
