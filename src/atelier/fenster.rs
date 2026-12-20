//! Öffnungsfelder in Richtung der Wandachse. Der geschlossene Teil unter
//! einem Fenster ist Bestandteil der Wand, auch bei einer gemeinsamen Laibung.
use super::{ausbau::Gruppe, bildbezug, Modell, Oeffnung, Punkt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Feld {
    pub art: String,
    /// Anteil an der gesamten Breite einschließlich Rahmen.
    pub anteil: f64,
    pub bruestung: f64,
    #[serde(default)]
    pub hoehe: Option<f64>,
    #[serde(default)]
    pub fluegel: Option<u8>,
    #[serde(default)]
    pub oberlicht: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Vorschlag {
    pub ids: Vec<String>,
    pub vorher: String,
    pub befund: String,
    pub beleg: String,
    #[serde(default)]
    pub bilder: Vec<usize>,
    #[serde(default)]
    pub ab: Option<f64>,
    #[serde(default)]
    pub breite: Option<f64>,
    #[serde(default)]
    pub sturz: Option<f64>,
    #[serde(default)]
    pub felder: Vec<Feld>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eintrag {
    pub wand: String,
    pub achse: [Punkt; 2],
    pub einheit: String,
    pub befund: String,
    pub beleg: String,
    pub bilder: Vec<usize>,
    pub vorher: Oeffnung,
    pub nachher: Vec<Oeffnung>,
    pub stil: Vec<Gruppe>,
    pub ohne_ausbau: bool,
}
impl Eintrag {
    pub fn enthaelt(&self, id: &str) -> bool {
        self.nachher.iter().any(|o| o.id == id)
    }
    pub fn aenderung(&self) -> bool {
        self.nachher.as_slice() != std::slice::from_ref(&self.vorher) || !self.stil.is_empty()
    }
    /// Ein späterer Befund zu einem anderen Teilfeld ändert weder die
    /// Lage noch den Bildbeleg dieses Felds. Die Rücknahme prüft separat
    /// den vollständigen damaligen Schritt einschließlich aller Geschwister.
    pub fn feld_veraendert(&self, m: &Modell, id: &str) -> bool {
        let Some(w) = m.waende.iter().find(|w| w.id == self.wand) else {
            return true;
        };
        let Some(alt) = self.nachher.iter().find(|f| f.id == id) else {
            return true;
        };
        if self.einheit != m.einheit || self.achse != [w.a, w.b] || !w.oeffnungen.contains(alt) {
            return true;
        }
        let Some(g) = self.stil.iter().find(|g| g.ids.iter().any(|k| k == id)) else {
            return false;
        };
        let Some(a) = &m.ausbau else { return true };
        let jetzt = a.stil(id, &alt.art, w.ebene);
        !a.gruppen.contains(g)
            || jetzt.art != g.art
            || jetzt.felder != g.felder
            || jetzt.oberlicht != g.oberlicht
    }
    pub fn veraendert(&self, m: &Modell) -> bool {
        let Some(w) = m.waende.iter().find(|w| w.id == self.wand) else {
            return true;
        };
        self.achse != [w.a, w.b]
            || self.einheit != m.einheit
            || self.nachher.iter().any(|n| !w.oeffnungen.contains(n))
            || self
                .stil
                .iter()
                .any(|g| !m.ausbau.as_ref().is_some_and(|a| a.gruppen.contains(g)))
    }
}
/// Zusammenhängende Felder einer geteilten Öffnung, in Stationsrichtung.
/// Auch bei einer weiteren Unterteilung bleibt die erste Kennung erhalten.
#[derive(Debug, Serialize)]
pub struct Feldgruppe<'a> {
    pub ursprung: &'a str,
    pub wand: &'a str,
    pub felder: Vec<&'a str>,
    pub aktuell: bool,
}
impl Modell {
    pub fn fenstergruppen(&self) -> Vec<Feldgruppe<'_>> {
        let mut gruppen: Vec<Feldgruppe> = Vec::new();
        let mut zuordnung = BTreeMap::<&str, usize>::new();
        let mut zuletzt = BTreeMap::<&str, &Eintrag>::new();
        for e in &self.fensterbuch {
            let id = e.vorher.id.as_str();
            let index = zuordnung.get(id).copied().or_else(|| {
                if e.nachher.len() < 2 {
                    return None;
                }
                gruppen.push(Feldgruppe {
                    ursprung: id,
                    wand: &e.wand,
                    felder: Vec::new(),
                    aktuell: true,
                });
                Some(gruppen.len() - 1)
            });
            let Some(i) = index else { continue };
            let g = &mut gruppen[i];
            if let Some(alt) = zuletzt.get(id) {
                // Keine neu vergebene Kennung an eine alte Öffnung hängen.
                g.aktuell &= e.wand == alt.wand
                    && e.einheit == alt.einheit
                    && e.achse == alt.achse
                    && alt.nachher.contains(&e.vorher);
            }
            for f in &e.nachher {
                let key = f.id.as_str();
                if let Some(vorher) = zuordnung.get(key) {
                    if *vorher != i || key != id {
                        g.aktuell = false;
                        continue;
                    }
                } else {
                    zuordnung.insert(key, i);
                    g.felder.push(key);
                }
                zuletzt.insert(key, e);
            }
        }
        for g in &mut gruppen {
            let Some(w) = self.waende.iter().find(|w| w.id == g.wand) else {
                g.aktuell = false;
                continue;
            };
            let stand = w
                .oeffnungen
                .iter()
                .map(|o| (o.id.as_str(), o))
                .collect::<BTreeMap<_, _>>();
            g.aktuell &= g.felder.len() >= 2
                && g.felder.iter().all(|id| {
                    let e = zuletzt[*id];
                    e.wand == g.wand && !e.feld_veraendert(self, id)
                });
            g.felder.sort_by(|x, y| {
                let ab = |id: &str| stand.get(id).map_or(f64::INFINITY, |o| o.ab);
                ab(x).total_cmp(&ab(y))
            });
            if g.aktuell {
                g.aktuell = g.felder.windows(2).all(|p| {
                    let a = stand[p[0]];
                    (a.ab + a.breite - stand[p[1]].ab).abs() <= 1e-6
                });
            }
        }
        gruppen
    }

    pub fn offene_feldwechsel(&self) -> Vec<&str> {
        let mut gesehen = BTreeSet::new();
        let mut offen = Vec::new();
        for e in self.fensterbuch.iter().rev() {
            for f in &e.nachher {
                if gesehen.insert(&f.id) && e.feld_veraendert(self, &f.id) {
                    offen.push(f.id.as_str());
                }
            }
        }
        offen.sort_unstable();
        offen
    }
    pub fn fensterpruefung(&self, id: &str) -> Option<&Eintrag> {
        self.fensterbuch.iter().rev().find(|e| e.enthaelt(id))
    }
    pub(super) fn fensterbuch_pruefen(&self) -> Result<(), String> {
        if self.fensterbuch.len() > 20000 {
            return Err("Zu viele Fensterbefunde in diesem Stand.".into());
        }
        let n = bildbezug::bildfolge(&self.quellen).len();
        for v in &self.fensterbuch {
            if v.wand.trim().is_empty()
                || v.beleg.trim().is_empty()
                || v.beleg.len() > 4096
                || !matches!(
                    v.befund.as_str(),
                    "sichtbar" | "Annahme" | "offen" | "Aufmaß"
                )
                || v.bilder.iter().any(|p| *p == 0 || *p > n)
                || v.vorher.id.is_empty()
                || v.nachher.is_empty()
                || v.nachher.len() > 8
                || !v.enthaelt(&v.vorher.id)
                || v.stil.len() > v.nachher.len()
                || v.stil
                    .iter()
                    .any(|g| g.ids.len() != 1 || !v.enthaelt(&g.ids[0]))
                || v.befund == "offen" && v.aenderung()
            {
                return Err(format!(
                    "{} · Ungültiger Fensterbefund oder unbekannter Bildbeleg.",
                    v.vorher.id
                ));
            }
        }
        Ok(())
    }
    /// Alle ausgewählten Felder auf einem unveränderten Ausgangsstand prüfen.
    /// Bei einer Kollision wird kein Teil einer Serie übernommen.
    pub fn fenster_aendern(&self, liste: &[Vorschlag], manuell: bool) -> Result<Self, String> {
        let mut m = self.clone();
        let mut fertig = BTreeSet::new();
        for v in liste {
            if v.ids.is_empty()
                || v.beleg.trim().is_empty()
                || v.beleg.len() > 4096
                || !matches!(v.befund.as_str(), "sichtbar" | "Annahme" | "offen")
                    && !(manuell && v.befund == "Aufmaß")
                || !manuell && v.bilder.is_empty()
                || !manuell && v.bilder.iter().any(|n| *n == 0)
            {
                return Err("Für jede Fenstergruppe Kennungen, Bildnummern, Befund und nachvollziehbaren Beleg angeben. Aufmaße nur von Hand übernehmen.".into());
            }
            if v.felder.is_empty() {
                if v.sturz.is_some() || v.ab.is_some() || v.breite.is_some() {
                    return Err("Für eine Maßänderung mindestens ein Feld angeben.".into());
                }
            } else if v.befund == "offen"
                || v.felder.len() > 8
                || (v.felder.iter().map(|f| f.anteil).sum::<f64>() - 1.).abs() > 1e-6
                || v.felder.iter().any(|f| {
                    !matches!(f.art.as_str(), "Fenster" | "Tür")
                        || !f.anteil.is_finite()
                        || f.anteil <= 0.
                        || f.bruestung < 0.
                        || f.fluegel.is_some_and(|n| !(1..=16).contains(&n))
                })
            {
                return Err(format!("{} · Bis acht Felder mit Typ, Brüstung und positiven Anteilen mit Summe 1 angeben. Offene Befunde ändern keine Maße.",v.ids.join(", ")));
            }
            for id in &v.ids {
                if !fertig.insert(id) || fertig.len() > 2000 {
                    return Err(format!(
                        "{id} · Mehrfacher Vorschlag oder zu viele Öffnungen."
                    ));
                }
                let (k, j) = self
                    .waende
                    .iter()
                    .enumerate()
                    .find_map(|(k, w)| {
                        w.oeffnungen
                            .iter()
                            .position(|o| &o.id == id)
                            .map(|j| (k, j))
                    })
                    .ok_or_else(|| format!("{id} · Öffnung nicht gefunden."))?;
                let w = &self.waende[k];
                let alt = &w.oeffnungen[j];
                if w.fixiert
                    || alt.art != v.vorher
                    || !matches!(alt.art.as_str(), "Tür" | "Fenster" | "Öffnung")
                    || !v.felder.is_empty()
                        && (!alt.weiter_in.is_empty()
                            || alt.anschlag.is_some()
                            || alt.plan_als_tuer)
                {
                    return Err(format!(
                        "{id} · Bisherige Art, Fixierung, Anschlag oder Fortsetzung prüfen."
                    ));
                }
                let stil = self
                    .ausbau
                    .as_ref()
                    .map(|a| a.stil(id, &alt.art, w.ebene))
                    .unwrap_or_default();
                let mut e = Eintrag {
                    wand: w.id.clone(),
                    achse: [w.a, w.b],
                    einheit: self.einheit.clone(),
                    vorher: alt.clone(),
                    nachher: vec![],
                    stil: vec![],
                    ohne_ausbau: self.ausbau.is_none(),
                    befund: v.befund.clone(),
                    bilder: v.bilder.clone(),
                    beleg: v.beleg.trim().into(),
                };
                if v.felder.is_empty() {
                    e.nachher.push(alt.clone());
                } else {
                    let breite = v.breite.unwrap_or(alt.breite);
                    let anfang = v.ab.unwrap_or(alt.ab);
                    let oben = v
                        .sturz
                        .or_else(|| alt.bruestung.zip(alt.hoehe).map(|(z, h)| z + h));
                    let haupt = v.felder.iter().position(|f| f.art == alt.art).unwrap_or(0);
                    let mut pos = anfang;
                    for (i, f) in v.felder.iter().enumerate() {
                        let mut o = alt.clone();
                        if i != haupt {
                            let name = format!("{id}-F{}", i + 1);
                            o.id =
                                if m.waende.iter().any(|w| {
                                    w.id == name || w.oeffnungen.iter().any(|o| o.id == name)
                                }) || m.reserviert(&name)
                                    || m.zuordnungen.iter().any(|z| z.vorher.id == name)
                                {
                                    m.id_frei(&name)
                                } else {
                                    name
                                };
                        }
                        o.art = f.art.clone();
                        o.ab = pos;
                        o.breite = if i + 1 == v.felder.len() {
                            anfang + breite - pos
                        } else {
                            breite * f.anteil
                        };
                        pos += o.breite;
                        o.bruestung = Some(f.bruestung);
                        o.hoehe=Some(f.hoehe.or_else(||oben.map(|z|z-f.bruestung))
                            .ok_or_else(||format!("{id} · Bisheriger Sturz offen. Sturz oder Feldhöhe ergänzen."))?);
                        if !o.quelle.is_empty() {
                            o.quelle.push_str(" · ")
                        }
                        o.quelle.push_str(&format!(
                            "{id} Feld {} · {} · {}",
                            i + 1,
                            v.befund,
                            v.beleg.trim()
                        ));
                        if v.befund != "Aufmaß" {
                            let hinweis =
                                "Bildvorschlag · Unterkante, Breite und Höhe am Bau prüfen.";
                            if !o.offen.iter().any(|h| h == hinweis) {
                                o.offen.push(hinweis.into())
                            }
                        }
                        let mut g = stil.clone();
                        g.ids = vec![o.id.clone()];
                        g.art = if o.art == "Fenster" {
                            "Fenster"
                        } else {
                            "Glas"
                        }
                        .into();
                        g.felder = f
                            .fluegel
                            .or_else(|| (v.felder.len() == 1).then_some(g.felder).flatten())
                            .or(Some(1));
                        g.oberlicht = f.oberlicht.or(g.oberlicht);
                        g.quelle = format!("{id} · {}", v.beleg.trim());
                        e.stil.push(g.clone());
                        m.ausbau
                            .get_or_insert_with(Default::default)
                            .gruppen
                            .push(g);
                        if i == haupt {
                            m.waende[k].oeffnungen[j] = o.clone()
                        } else {
                            m.waende[k].oeffnungen.push(o.clone())
                        }
                        e.nachher.push(o);
                    }
                }
                m.fensterbuch.push(e);
            }
        }
        m.pruefen()?;
        Ok(m)
    }
    /// Einzelne Öffnungsänderung auch nach dem Wiederöffnen zurücknehmen.
    /// Spätere Änderungen, abweichende Achsen oder neue Kollisionen schützen.
    pub fn fenster_zurueck(&self, id: &str) -> Result<Self, String> {
        let ix = self
            .fensterbuch
            .iter()
            .rposition(|e| e.enthaelt(id))
            .ok_or("Kein Fensterbefund.")?;
        let e = &self.fensterbuch[ix];
        if e.veraendert(self)
            || self.fensterbuch[ix + 1..]
                .iter()
                .any(|a| a.nachher.iter().any(|o| e.enthaelt(&o.id)))
        {
            return Err("Spätere Änderungen zuerst prüfen und zurücknehmen.".into());
        }
        let mut m = self.clone();
        let w = m
            .waende
            .iter_mut()
            .find(|w| w.id == e.wand && !w.fixiert)
            .ok_or("Wand fehlt oder ist fixiert.")?;
        if e.aenderung() {
            w.oeffnungen
                .retain(|o| !e.enthaelt(&o.id) || o.id == e.vorher.id);
            *w.oeffnungen
                .iter_mut()
                .find(|o| o.id == e.vorher.id)
                .ok_or("Ursprüngliche Kennung fehlt.")? = e.vorher.clone();
            if let Some(a) = &mut m.ausbau {
                for g in &e.stil {
                    let j = a
                        .gruppen
                        .iter()
                        .rposition(|k| k == g)
                        .ok_or("Darstellung wurde geändert.")?;
                    if a.gruppen[j + 1..]
                        .iter()
                        .any(|k| k.ids.iter().any(|s| g.ids.contains(s)))
                    {
                        return Err("Spätere Darstellungsänderung zuerst prüfen.".into());
                    }
                    a.gruppen.remove(j);
                }
                if e.ohne_ausbau && *a == Default::default() {
                    m.ausbau = None
                }
            }
        }
        m.fensterbuch.remove(ix);
        m.pruefen()?;
        Ok(m)
    }
}
