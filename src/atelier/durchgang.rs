//! Eine Öffnung eines Zwischenpodests bleibt ein einziges Element.
//! Die obere Wand erhält einen abgeleiteten Ausschnitt ohne zweite ID.
use super::{dist, Modell, Oeffnung, Wand};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fortsetzung {
    pub wand: usize,
    pub loch: usize,
    pub von: f64,
    pub bis: f64,
    pub hoehe: f64,
}

pub(crate) fn bereich(w: &Wand, o: &Oeffnung, ziel: &Wand) -> Option<(f64, f64)> {
    if ziel.ebene != w.ebene + 1 || w.staffel != ziel.staffel {
        return None;
    }
    let lage = |s: f64| {
        let p = w.punkt(s);
        let x = ziel.station(p);
        (x >= -1e-6 && x <= ziel.laenge() + 1e-6 && dist(p, ziel.punkt(x)) <= 1e-6)
            .then(|| x.clamp(0., ziel.laenge()))
    };
    let a = lage(o.ab)?;
    let b = lage(o.ab + o.breite)?;
    Some((a.min(b), a.max(b)))
}

impl Modell {
    pub(crate) fn fortsetzungen(&self) -> Result<BTreeMap<usize, Vec<Fortsetzung>>, String> {
        let mut ab: BTreeMap<usize, Vec<Fortsetzung>> = BTreeMap::new();
        if self
            .waende
            .iter()
            .all(|w| w.oeffnungen.iter().all(|o| o.weiter_in.is_empty()))
        {
            return Ok(ab);
        }
        let index = self
            .waende
            .iter()
            .enumerate()
            .map(|(i, w)| (&w.id, i))
            .collect::<BTreeMap<_, _>>();
        for (wand, w) in self.waende.iter().enumerate() {
            for (loch, o) in w
                .oeffnungen
                .iter()
                .enumerate()
                .filter(|(_, o)| !o.weiter_in.is_empty())
            {
                let &n = index
                    .get(&o.weiter_in)
                    .ok_or_else(|| format!("{} · Die obere Wand {} fehlt.", o.id, o.weiter_in))?;
                let ziel = &self.waende[n];
                let (von,bis)=bereich(w,o,ziel).ok_or_else(||format!("{} · {} muss im unmittelbar höheren Geschoss desselben Gebäudeteils beide Laibungen auf derselben Achse aufnehmen.",o.id,ziel.id))?;
                let fehlend = || {
                    format!("{} · Beide Höhenkoten, Wandhöhen, Schwelle und gesamte Öffnungshöhe angeben.",o.id)
                };
                let z = self.wandfuss(w).ok_or_else(fehlend)?;
                let k = self.wandfuss(ziel).ok_or_else(fehlend)?;
                let h = w.hoehe.or(self.ebenen[w.ebene].hoehe).ok_or_else(fehlend)?;
                let oben = ziel
                    .hoehe
                    .or(self.ebenen[ziel.ebene].hoehe)
                    .ok_or_else(fehlend)?;
                let (s, g) = o.bruestung.zip(o.hoehe).ok_or_else(fehlend)?;
                let rest = z + s + g - k;
                if s >= h - 1e-6 || z + h > k + 1e-6 || rest <= 1e-6 || rest > oben + 1e-6 {
                    return Err(format!("{} · Die Schwelle muss in {} und der Sturz in {} liegen. Geschosskoten und Gesamthöhe prüfen.",o.id,w.id,ziel.id));
                }
                if o.quelle.trim().is_empty() && o.offen.iter().all(|s| s.trim().is_empty()) {
                    return Err(format!(
                        "{} · Beleg für den geschossübergreifenden Anschluss angeben.",
                        o.id
                    ));
                }
                let schneidet = |a: f64, b: f64| a < bis - 1e-6 && b > von + 1e-6;
                if let Some(t) = ziel.oeffnungen.iter().find(|q| {
                    schneidet(q.ab, q.ab + q.breite) && q.bruestung.is_none_or(|u| u < rest - 1e-6)
                }) {
                    return Err(format!(
                        "{} · Der Sturz in {} überschneidet {} oder deren Brüstung ist offen.",
                        o.id, ziel.id, t.id
                    ));
                }
                let felder = ab.entry(n).or_default();
                if felder.len() >= 1024 || felder.iter().any(|q| schneidet(q.von, q.bis)) {
                    return Err(format!(
                        "{} · Fortsetzungen an {} überschneiden sich oder sind zu zahlreich.",
                        o.id, ziel.id
                    ));
                }
                felder.push(Fortsetzung {
                    wand,
                    loch,
                    von,
                    bis,
                    hoehe: rest,
                });
            }
        }
        Ok(ab)
    }

    /// Die Fixierung der oberen Wand schließt auch einen aus der
    /// darunterliegenden Wand kommenden Ausschnitt ein.
    pub(crate) fn schutz_oben(&self, alt: &Modell) -> Result<(), String> {
        self.fugen_schutz(alt)?;
        if !alt.waende.iter().any(|w| w.fixiert) {
            return Ok(());
        }
        let ausschnitte =
            |m: &Modell| -> Result<BTreeMap<String, Vec<(String, [f64; 3])>>, String> {
                let mut ids = BTreeMap::new();
                for (i, stellen) in m.fortsetzungen()? {
                    let mut felder = stellen
                        .into_iter()
                        .map(|f| {
                            (
                                m.waende[f.wand].oeffnungen[f.loch].id.clone(),
                                [f.von, f.bis, f.hoehe],
                            )
                        })
                        .collect::<Vec<_>>();
                    felder.sort_by(|a, b| a.0.cmp(&b.0));
                    ids.insert(m.waende[i].id.clone(), felder);
                }
                Ok(ids)
            };
        let vorher = ausschnitte(alt)?;
        let nachher = ausschnitte(self)?;
        if let Some(w) = alt
            .waende
            .iter()
            .find(|w| w.fixiert && vorher.get(&w.id) != nachher.get(&w.id))
        {
            return Err(format!("{} · Die Wand und ihre Öffnung aus dem unteren Geschoss sind fixiert. Zuerst die Fixierung lösen.",w.id));
        }
        Ok(())
    }
}
