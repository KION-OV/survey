//! Zweiter Gebäudekörper in derselben Lage. Ein benachbarter Umriss ist
//! zunächst nur ein Kandidat. Erst die explizite Auswahl mit Quelle und
//! Höhenzuordnung erzeugt eigene Platten, Bauteile und Öffnungen.
use super::*;
use serde_json::{json, Value};

const EPS: f64 = 1e-6;
fn kanten(p: &[Punkt]) -> impl Iterator<Item = (Punkt, Punkt)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}
fn fuss(a: Punkt, b: Punkt, p: Punkt) -> (f64, f64) {
    let v = [b[0] - a[0], b[1] - a[1]];
    let t = ((p[0] - a[0]) * v[0] + (p[1] - a[1]) * v[1]) / (v[0] * v[0] + v[1] * v[1]).max(1e-18);
    let u = t.clamp(0., 1.);
    (u, dist(p, mix(a, b, u)))
}
fn schnitt(a: Punkt, b: Punkt, p: Punkt) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}
// Die beiden Innenflächen dürfen sich eine Kante, aber keine Fläche teilen.
// An allen Randberührungen aufteilen. So werden T-Stöße, Kollinearität und
// nur teilweise gemeinsame Kanten auch bei entgegengesetztem Umlauf erkannt.
pub(super) fn im_innern(p: &[Punkt], q: &[Punkt]) -> bool {
    let gleiche_richtung = flaeche(p) * flaeche(q) > 0.;
    for (a, b) in kanten(p) {
        let mut ts = vec![0., 1.];
        for (u, v) in kanten(q) {
            let (t, d) = fuss(a, b, u);
            if d < EPS {
                ts.push(t);
            }
            if schnitt(a, b, u) * schnitt(a, b, v) < -1e-14
                && schnitt(u, v, a) * schnitt(u, v, b) < -1e-14
            {
                return true;
            }
        }
        ts.sort_by(f64::total_cmp);
        for w in ts.windows(2) {
            if (w[1] - w[0]) * dist(a, b) < EPS {
                continue;
            }
            let m = mix(a, b, 0.5 * (w[0] + w[1]));
            if let Some((u, v)) = kanten(q).find(|&(u, v)| fuss(u, v, m).1 < EPS) {
                let parallel = (v[0] - u[0]) * (b[0] - a[0]) + (v[1] - u[1]) * (b[1] - a[1]) > 0.;
                if parallel == gleiche_richtung
                    && schnitt(u, v, a).abs() < EPS
                    && schnitt(u, v, b).abs() < EPS
                {
                    return true;
                }
            } else if staffel::enthaelt(q, m) {
                return true;
            }
        }
    }
    false
}
/// Auch einen schmalen Rücksprung zwischen den Wandenden erfassen.
/// Zwischen zwei Randberührungen ist die Lage innen/außen konstant.
pub(super) fn achse_in_ring(a: Punkt, b: Punkt, ring: &[Punkt]) -> bool {
    let mut ts = vec![0., 1.];
    for (u, v) in kanten(ring) {
        let (t, d) = fuss(a, b, u);
        if d < EPS {
            ts.push(t);
        }
        let (da, db) = (schnitt(u, v, a), schnitt(u, v, b));
        if da * db < 0. {
            let t = da / (da - db);
            if fuss(u, v, mix(a, b, t)).1 < EPS {
                ts.push(t);
            }
        }
    }
    ts.sort_by(f64::total_cmp);
    ts.windows(2).all(|p| {
        (p[1] - p[0]) * dist(a, b) < EPS || staffel::enthaelt(ring, mix(a, b, 0.5 * (p[0] + p[1])))
    })
}
pub(super) fn pruefe_platten(m: &Modell, k: usize) -> Result<(), String> {
    let e = &m.ebenen[k];
    let mut geprueft = vec![e.kontur.as_slice()];
    for s in &m.staffeln {
        let Some(t) = s
            .platten
            .iter()
            .find(|t| t.ebene == k && (!t.anbau.is_empty() || t.teilgeschoss.is_some()))
        else {
            continue;
        };
        let ring = t
            .sonderplatte(m)?
            .map_or(t.anbau.as_slice(), |p| p.kontur.as_slice());
        if geprueft
            .iter()
            .any(|q| im_innern(ring, q) || im_innern(q, ring))
        {
            return Err(format!("{} · {} · Die zusätzliche Kontur überschneidet eine vorhandene Platte. Anschlussecken im Grundriss prüfen.",s.name,e.name));
        }
        geprueft.push(ring);
    }
    Ok(())
}
pub fn abstand(ring: &[Punkt], rest: &[Punkt]) -> Option<f64> {
    let punkt_zu_ring = |p: &[Punkt], q: &[Punkt]| {
        p.iter()
            .map(|&x| {
                kanten(q)
                    .map(|(a, b)| fuss(a, b, x).1)
                    .fold(f64::INFINITY, f64::min)
            })
            .fold(f64::INFINITY, f64::min)
    };
    let d = punkt_zu_ring(ring, rest).min(punkt_zu_ring(rest, ring));
    d.is_finite().then_some(d)
}
/// Lückenlose Abdeckung der Kante durch Bestand, auch bei mehreren
/// Teilwänden. Eine punktuelle Kreuzung ist keine gemeinsame Fuge.
pub fn deckung(m: &Modell, k: usize, a: Punkt, b: Punkt) -> (f64, f64) {
    let laenge = dist(a, b);
    if laenge < EPS {
        return (0., 0.);
    }
    let mut segmente = m
        .waende
        .iter()
        .filter(|w| w.ebene == k)
        .filter_map(|w| {
            if [w.a, w.b]
                .into_iter()
                .any(|p| schnitt(a, b, p).abs() > EPS * laenge)
            {
                return None;
            }
            let u = fuss(a, b, w.a).0;
            let v = fuss(a, b, w.b).0;
            ((v - u).abs() * laenge > EPS).then_some((u.min(v), u.max(v)))
        })
        .collect::<Vec<_>>();
    segmente.sort_by(|x, y| x.0.total_cmp(&y.0));
    let (mut ende, mut l) = (0.0_f64, 0.);
    for (x, y) in segmente {
        l += (y - ende.max(x)).max(0.);
        ende = ende.max(y);
    }
    (l * laenge, (1. - l).max(0.) * laenge)
}
fn runden(a: f64) -> f64 {
    (a * 1000.).round() / 1000.
}
fn lokal(g: &Value, l: &lage::Lage) -> Vec<Punkt> {
    lage::umriss(g)
        .into_iter()
        .map(|p| l.lokal(p).map(runden))
        .collect()
}
/// Kartenpunkte, Dachstützstellen und mögliche Anschlussecken lokal
/// darstellen. Der Agent entscheidet über die Zuordnung anhand der Belege.
pub(super) fn nachbarn(m: &Modell) -> Value {
    let (Some(ort), Some(l)) = (&m.ort, &m.lage) else {
        return Value::Null;
    };
    let mut werte = vec![];
    for g in m.gebaeude().iter().take(80) {
        let Some(id) = g["id"].as_str() else { continue };
        if id == l.id || m.staffeln.iter().any(|s| s.gebaeude == id) {
            continue;
        }
        let eingang = ort["weitere_adresspunkte"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                if !p["kandidaten"]
                    .as_array()?
                    .iter()
                    .any(|k| k["id"] == id && k["im_umriss"] == true)
                {
                    return None;
                }
                let xy = l
                    .lokal([p["xy"][0].as_f64()?, p["xy"][1].as_f64()?])
                    .map(runden);
                Some(json!([p["nummer"], xy]))
            })
            .collect::<Vec<_>>();
        let r = lokal(g, l);
        if eingang.is_empty() || !(3..=128).contains(&r.len()) {
            continue;
        }
        let mut nah = vec![];
        let mut gesehen = std::collections::BTreeSet::new();
        for (k, e) in m.ebenen.iter().take(32).enumerate() {
            if e.kontur.len() > 1024 {
                continue;
            }
            for (i, p) in r.iter().enumerate() {
                if let Some((j, d)) = e
                    .kontur
                    .iter()
                    .enumerate()
                    .map(|(j, &x)| (j, dist(*p, x)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                {
                    if d < 1.6 && gesehen.insert((i, j, runden(d).to_bits())) {
                        nah.push(json!([i, k, j, runden(d)]))
                    }
                }
            }
        }
        let raster = g["raster_m"]["x_y_dom_dgm_n"]
            .as_array()
            .into_iter()
            .flatten()
            .take(60)
            .filter_map(|p| {
                let xy = l.lokal([p[0].as_f64()?, p[1].as_f64()?]).map(runden);
                Some(json!([xy, p[2], p[3], p[4]]))
            })
            .collect::<Vec<_>>();
        werte.push(
            json!({"id":id,"lokalerUmriss":r,"hausnummern":eingang,"benachbarteEcken":nah,
            "lokaleDachproben":raster,"innenringe":g["loecher"].as_array().map(Vec::len)}),
        );
    }
    Value::Array(werte)
}

#[derive(Default, Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Anbau {
    pub name: String,
    pub grund: String,
    pub gebaeude: String,
    pub prefix: String,
    pub geschosse: Vec<usize>,
    pub bezug: Option<[usize; 2]>,
    pub anteil: Option<f64>,
    pub versatz: Option<f64>,
    pub umriss: Vec<Punkt>,
    pub anschluesse: Vec<[usize; 3]>,
    pub fugen: Vec<[usize; 2]>,
    pub oeffnungen: Vec<Einbau>,
    pub ans_dach: bool,
    pub daecher: Vec<Dach>,
    pub flaechen: Vec<Flaeche>,
    pub details: Vec<ausbau::Detail>,
    pub gruppen: Vec<ausbau::Gruppe>,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Einbau {
    ebene: usize,
    kante: usize,
    oeffnung: Oeffnung,
}
impl Anbau {
    pub fn kontur(&self, m: &Modell) -> Result<Vec<Punkt>, String> {
        let l = m
            .lage
            .as_ref()
            .ok_or("Bitte vor der Ergänzung den Hauptumriss zuordnen.")?;
        let g = m
            .gebaeude()
            .iter()
            .find(|g| g["id"] == self.gebaeude)
            .ok_or("Der ausgewählte Kartenumriss fehlt.")?;
        if self.gebaeude == l.id
            || self.gebaeude.is_empty()
            || m.staffeln.iter().any(|s| s.gebaeude == self.gebaeude)
        {
            return Err("Dieser Kartenumriss gehört schon zum Modell.".into());
        }
        if g["loecher"].as_array().is_some_and(|v| !v.is_empty()) {
            return Err(
                "Ein Innenhof im Anbau braucht einen eigenen belegten Plattenausschnitt.".into(),
            );
        }
        let mut ring = if self.umriss.is_empty() {
            lokal(g, l)
        } else {
            self.umriss.clone()
        };
        let mut bewegt = BTreeSet::new();
        for &[i, k, j] in &self.anschluesse {
            let p = ring
                .get_mut(i)
                .ok_or("Unbekannte Anschlussecke des Anbaus.")?;
            if !bewegt.insert(i) {
                return Err("Ecke des Anbaus mehrfach zugeordnet.".into());
            }
            *p = *m
                .ebenen
                .get(k)
                .and_then(|e| e.kontur.get(j))
                .ok_or("Anschlussecke am Bestand fehlt.")?;
        }
        if !ring_ok(&ring) {
            return Err("Kontur und Eckzuordnung des Anbaus prüfen.".into());
        }
        // Mindestens ein echter räumlicher Bezug zum gewählten Kartenobjekt.
        let original = lokal(g, l);
        if !ring_ok(&original) || !(im_innern(&ring, &original) || im_innern(&original, &ring)) {
            return Err("Der Anbau liegt außerhalb des zugeordneten Kartenumrisses.".into());
        }
        Ok(ring)
    }

    pub fn ergaenzen(self, m: &mut Modell) -> Result<(), String> {
        let ring = self.kontur(m)?;
        let n = ring.len();
        let ebenen = self.geschosse.iter().copied().collect::<BTreeSet<_>>();
        let Some(&oben) = ebenen.last() else {
            return Err("Geschosse des Anbaus auswählen.".into());
        };
        if oben >= m.ebenen.len()
            || ebenen.len() != self.geschosse.len()
            || self.prefix.trim().is_empty()
            || self.prefix.len() > 32
            || !self
                .prefix
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
            || self.grund.trim().is_empty()
            || self.grund.len() > 4000
            || n * ebenen.len() + m.waende.len() > 10000
        {
            return Err("Geschosse, Umfang, Kennung und Belege des Anbaus prüfen.".into());
        }
        let stufe = staffel::Stufe {
            name: self.name.clone(),
            grund: self.grund.clone(),
            gebaeude: self.gebaeude.clone(),
            bezug: self.bezug,
            anteil: self.anteil,
            versatz: self.versatz,
            platten: ebenen
                .iter()
                .map(|&k| staffel::Trennung {
                    ebene: k,
                    anbau: ring.clone(),
                    ..Default::default()
                })
                .collect(),
        };
        stufe.delta(m)?;
        let fugen = self.fugen.iter().copied().collect::<BTreeSet<_>>();
        if fugen.len() != self.fugen.len()
            || fugen.iter().any(|&[k, i]| !ebenen.contains(&k) || i >= n)
        {
            return Err("Anschlussfugen des Anbaus prüfen.".into());
        }
        let mut neu = BTreeSet::new();
        let mut oben_ids = vec![];
        let mut offen = std::collections::BTreeMap::<[usize; 2], Vec<Oeffnung>>::new();
        for e in self.oeffnungen {
            let mut o = e.oeffnung;
            if o.quelle.trim().is_empty() || o.plan_als_tuer {
                return Err(format!(
                    "{} · Öffnungsbeleg angeben. PLAN-Zuordnung bleibt manuell.",
                    o.id
                ));
            }
            if o.offen.is_empty() {
                o.offen
                    .push("Lage, Art und Abmessungen vor Ort prüfen.".into())
            }
            neu.insert(o.id.clone());
            offen.entry([e.ebene, e.kante]).or_default().push(o);
        }
        let quelle = format!(
            "{} · Kartenkontur {} · Höhenbezug und Belege beim Gebäudeteil",
            self.name, self.gebaeude
        );
        let mut waende = vec![];
        for &k in &ebenen {
            let start = waende.len();
            for (i, (a, b)) in kanten(&ring).enumerate() {
                let (gemeinsam, frei) = deckung(m, k, a, b);
                if fugen.contains(&[k, i]) {
                    if frei > EPS {
                        return Err(format!("Ebene {k} · Kante {i} ist keine durchgehend gemeinsame Fuge. Wand belassen oder die Anschlussecken berichtigen."));
                    }
                    continue;
                }
                if gemeinsam > EPS {
                    return Err(format!("Ebene {k} · Kante {i} überlagert {gemeinsam:.3} vorhandene Längeneinheiten. Eine voll belegte Kante als Fuge [{k},{i}] auswählen, eine nur teilweise belegte zunächst aufteilen."));
                }
                let id = format!("{}-{k}-{i}", self.prefix);
                neu.insert(id.clone());
                if k == oben && self.ans_dach {
                    oben_ids.push(id.clone());
                }
                waende.push(Wand {
                    id,
                    ebene: k,
                    staffel: self.name.clone(),
                    a,
                    b,
                    quelle: quelle.clone(),
                    oeffnungen: offen.remove(&[k, i]).unwrap_or_default(),
                    offen: vec![
                        "Belegter Umriss als Entwurf. Wandachse, Dicke und Anschlusshöhen prüfen."
                            .into(),
                    ],
                    ..Default::default()
                });
            }
            if start == waende.len() {
                return Err("Eine Platte des Anbaus hat keine Außenwände.".into());
            }
        }
        if let Some(([k, i], _)) = offen.first_key_value() {
            return Err(format!("Ebene {k} · Öffnung ohne Außenwand auf Kante {i}."));
        }
        if self
            .gruppen
            .iter()
            .flat_map(|g| &g.ids)
            .any(|id| !neu.contains(id))
        {
            return Err("Darstellungsgruppen des Anbaus nur neuen konkreten Wand- und Öffnungskennungen zuordnen.".into());
        }
        m.waende.extend(waende);
        for mut d in self.daecher {
            if d.quelle.trim().is_empty() {
                return Err("Dachbeleg des Anbaus fehlt.".into());
            }
            d.staffel = self.name.clone();
            m.daecher.push(d);
        }
        for mut f in self.flaechen {
            if !ebenen.contains(&f.ebene) || f.quelle.trim().is_empty() {
                return Err("Platte des Anbaus ohne Bezug oder Beleg.".into());
            }
            f.staffel = self.name.clone();
            m.flaechen.push(f);
        }
        let a = m.ausbau.get_or_insert_with(Default::default);
        a.ans_dach.extend(oben_ids);
        a.gruppen.extend(self.gruppen);
        for mut d in self.details {
            if d.ebene.is_some_and(|k| !ebenen.contains(&k))
                || !d.kopien_staffeln.is_empty()
                || d.quelle.trim().is_empty()
            {
                return Err(format!(
                    "{} · Detail auf den neuen Flügel und dessen Geschosse beziehen und belegen.",
                    d.name
                ));
            }
            d.staffel = self.name.clone();
            a.details.push(d);
        }
        m.staffeln.push(stufe);
        if !self.fugen.is_empty() {
            m.hinweise.push(format!("{} · Anschlusskanten {:?} ohne zweite Wand. Höhenabschluss und Wandaufbau an der Fuge prüfen.",self.name,self.fugen));
        }
        m.pruefen()
    }
}
