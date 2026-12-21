//! Gemeinsamer lokaler Höhenbezug für versetzte Gebäudeteile. Die Eingaben
//! bleiben in ihren bisherigen Koordinaten. Erst das Auflösen eines Punktes
//! im Gesamtmodell addiert den Versatz. Er lässt sich dadurch auch nach
//! erneutem Öffnen korrigieren, ohne Rundung oder kumulierte Verschiebung.
use super::{ausbau::Detail, *};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stufe {
    pub name: String,
    pub grund: String,
    /// Zusätzlicher Kartenumriss für einen Anbau oder einen bereits
    /// gezeichneten Teil. Die Zuordnung erzeugt keine weitere Geometrie.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub gebaeude: String,
    /// Entweder Anteil eines real vorhandenen Geschossabstands oder
    /// unmittelbarer Versatz im Maßsystem des Entwurfs.
    pub bezug: Option<[usize; 2]>,
    pub anteil: Option<f64>,
    pub versatz: Option<f64>,
    pub platten: Vec<Trennung>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trennung {
    pub ebene: usize,
    /// Bereits gezeichnete, getrennte Platte derselben Ebene. Name statt
    /// Listenposition, damit eine Umordnung keine andere Kontur bindet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub teilgeschoss: Option<String>,
    /// Einschließlich der beiden Ecken, in Laufrichtung der Kontur.
    pub von: Option<usize>,
    pub bis: Option<usize>,
    /// Optionaler Rückweg von bis nach von, nur die Zwischenpunkte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weg: Vec<Punkt>,
    /// Eigener Plattenring außerhalb der Bezugskontur. Keine Teilung der
    /// bestehenden Platte, auch wenn sie ganz einem anderen Teil gehört.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anbau: Vec<Punkt>,
}

/// Die Listen adressieren nur den geprüften Ausgangsstand. Im Modell tragen
/// anschließend die Bauteile selbst den Namen ihres Höhenbezugs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Auswahl {
    pub stufe: Stufe,
    pub waende: Option<Vec<String>>,
    pub daecher: Vec<usize>,
    pub flaechen: Vec<usize>,
    pub details: Vec<usize>,
    pub kopien: BTreeMap<usize, Vec<usize>>,
    pub treppen: Vec<usize>,
    /// Bildnummer ab 1. Nur für lokale Fassadenbezüge.
    pub bilder: Vec<usize>,
}
#[derive(Clone, Debug)]
pub struct Platte {
    pub staffel: String,
    pub z: f64,
    pub ring: Vec<Punkt>,
}

impl Stufe {
    pub fn eigenstaendig(&self) -> bool {
        self.platten.iter().any(|t| !t.anbau.is_empty())
    }

    /// Die Zuordnung ist eine bewusste Auswahl. Eine benachbarte Adresse
    /// oder bloße Berührung an der Grundstücksgrenze genügt nicht.
    pub fn deckt_karte(&self, m: &Modell, l: &lage::Lage, g: &Value) -> bool {
        let ziel = lage::umriss(g)
            .into_iter()
            .map(|p| l.lokal(p))
            .collect::<Vec<_>>();
        if !ring_ok(&ziel) {
            return false;
        }
        self.platten.iter().any(|p| {
            let Some(e) = m.ebenen.get(p.ebene) else {
                return false;
            };
            let Ok((ring, _)) = p.teile(m, &e.kontur, &e.kontur) else {
                return false;
            };
            anbau::im_innern(&ring, &ziel) || anbau::im_innern(&ziel, &ring)
        })
    }

    pub fn delta(&self, m: &Modell) -> Result<f64, String> {
        let dz = match (self.bezug, self.anteil, self.versatz) {
            (Some([a, b]), Some(q), None) if a != b && q.is_finite() && q.abs() <= 10. => {
                let z = |k: usize| {
                    m.ebenen.get(k).and_then(|e| e.z).ok_or_else(|| {
                        format!("{} · Beide Höhen des Geschossbezugs angeben.", self.name)
                    })
                };
                let abstand = z(b)? - z(a)?;
                if abstand <= 0. {
                    return Err(format!(
                        "{} · Geschossbezug von unten nach oben wählen.",
                        self.name
                    ));
                }
                q * abstand
            }
            (None, None, Some(d)) => d,
            _ => {
                return Err(format!(
                    "{} · Geschossanteil mit Bezug oder direkten Versatz wählen.",
                    self.name
                ))
            }
        };
        if !dz.is_finite() || dz.abs() > 10000. || (dz.abs() < 1e-5 && !self.eigenstaendig()) {
            return Err(format!("{} · Den Höhenversatz prüfen.", self.name));
        }
        Ok(dz)
    }
}

fn kantenbogen(p: &[Punkt], a: usize, b: usize) -> Vec<Punkt> {
    (0..=((p.len() + b - a) % p.len()))
        .map(|i| p[(i + a) % p.len()])
        .collect()
}
impl Trennung {
    pub(super) fn sonderplatte<'a>(
        &self,
        m: &'a Modell,
    ) -> Result<Option<&'a Teilgeschoss>, String> {
        let Some(name) = &self.teilgeschoss else {
            return Ok(None);
        };
        if self.von.is_some()
            || self.bis.is_some()
            || !self.weg.is_empty()
            || !self.anbau.is_empty()
        {
            return Err("Für ein eigenes Teilgeschoss nur Ebene und Name angeben.".into());
        }
        let mut auswahl = m
            .teilgeschosse
            .iter()
            .filter(|t| t.ebene == self.ebene && t.name == *name);
        let t = auswahl
            .next()
            .ok_or_else(|| format!("Teilgeschoss „{name}“ fehlt auf der gewählten Ebene."))?;
        if auswahl.next().is_some() || name.trim().is_empty() {
            return Err(format!(
                "Teilgeschoss „{name}“ ist auf dieser Ebene nicht eindeutig."
            ));
        }
        if !ring_ok(&t.kontur)
            || !t.z.is_finite()
            || !m
                .ebenen
                .get(t.ebene)
                .and_then(|e| e.z)
                .is_some_and(|z| (t.z - z).abs() < 1e-6)
        {
            return Err(format!("„{name}“ benötigt eine eigene geschlossene Kontur auf der unversetzten Geschosshöhe. Keine zweite Höhenverschiebung eintragen."));
        }
        Ok(Some(t))
    }

    fn teile(
        &self,
        m: &Modell,
        quelle: &[Punkt],
        rest: &[Punkt],
    ) -> Result<(Vec<Punkt>, Vec<Punkt>), String> {
        if let Some(t) = self.sonderplatte(m)? {
            return Ok((t.kontur.clone(), rest.to_vec()));
        }
        if !self.anbau.is_empty() {
            if self.von.is_some()
                || self.bis.is_some()
                || !self.weg.is_empty()
                || !ring_ok(&self.anbau)
            {
                return Err(
                    "Für einen Anbau eine eigene geschlossene Kontur ohne Schnittlinie angeben."
                        .into(),
                );
            }
            return Ok((self.anbau.clone(), rest.to_vec()));
        }
        if rest.is_empty() {
            return Err("Die Platte ist leer oder bereits vollständig zugeordnet.".into());
        }
        let (Some(a), Some(b)) = (self.von, self.bis) else {
            if self.von.is_some() || self.bis.is_some() || !self.weg.is_empty() || rest != quelle {
                return Err("Für eine Teilung beide Ecknummern eingeben.".into());
            }
            return Ok((rest.to_vec(), Vec::new()));
        };
        if a == b || a >= quelle.len() || b >= quelle.len() || self.weg.len() > 128 {
            return Err(format!(
                "Plattenteilung · Zwei unterschiedliche Ecken von 0 bis {} wählen.",
                quelle.len().saturating_sub(1)
            ));
        }
        let stelle = |i: usize| {
            rest.iter()
                .position(|p| *p == quelle[i])
                .ok_or("Die Teilplatten überlagern sich.")
        };
        let (i, j) = (stelle(a)?, stelle(b)?);
        let mut neu = kantenbogen(rest, i, j);
        if neu != kantenbogen(quelle, a, b) {
            return Err("Überschneidung mit einer anderen Teilplatte.".into());
        }
        let mut alt = kantenbogen(rest, j, i);
        neu.extend(&self.weg);
        alt.extend(self.weg.iter().rev());
        let fl = flaeche(rest);
        if !ring_ok(&neu)
            || !ring_ok(&alt)
            || fl * flaeche(&neu) <= 0.
            || fl * flaeche(&alt) <= 0.
            || (fl - flaeche(&neu) - flaeche(&alt)).abs() > 1e-6
        {
            return Err(format!("Ecken {a} bis {b} · Die Trennlinie muss zwei geschlossene Teilflächen ohne Überlappung bilden."));
        }
        Ok((neu, alt))
    }
}
/// Randpunkte gehören zur Kontur. Geprüft wird in der Grundrissebene.
pub fn enthaelt(r: &[Punkt], p: Punkt) -> bool {
    let mut innen = false;
    for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
        let (x, y) = (b[0] - a[0], b[1] - a[1]);
        let (u, v) = (p[0] - a[0], p[1] - a[1]);
        let t = ((x * u + y * v) / (x * x + y * y).max(1e-18)).clamp(0., 1.);
        if (u - x * t).hypot(v - y * t) < 1e-5 {
            return true;
        }
        if (a[1] > p[1]) != (b[1] > p[1]) && x * v / y > u {
            innen = !innen;
        }
    }
    innen
}

impl Modell {
    pub fn teilbezug(&self, t: &Teilgeschoss) -> Option<&Stufe> {
        self.staffeln.iter().find(|s| {
            s.platten
                .iter()
                .any(|p| p.ebene == t.ebene && p.teilgeschoss.as_deref() == Some(t.name.as_str()))
        })
    }
    pub fn teilhoehe(&self, t: &Teilgeschoss) -> f64 {
        t.z + self.teilbezug(t).map_or(0., |s| self.dz(&s.name))
    }
    /// Nach einer ausdrücklichen Änderung der Ebenenkote führen gebundene
    /// Teilplatten dieselbe lokale Kote. Der Versatz wird erst im Modell addiert.
    pub fn teilplatten_nachfuehren(&mut self) {
        for s in &self.staffeln {
            for p in &s.platten {
                let Some(name) = &p.teilgeschoss else {
                    continue;
                };
                let Some(z) = self.ebenen.get(p.ebene).and_then(|e| e.z) else {
                    continue;
                };
                for t in self
                    .teilgeschosse
                    .iter_mut()
                    .filter(|t| t.ebene == p.ebene && &t.name == name)
                {
                    t.z = z;
                }
            }
        }
    }
    pub fn dz(&self, name: &str) -> f64 {
        if name.is_empty() {
            return 0.;
        }
        self.staffeln
            .iter()
            .find(|q| q.name == name)
            .and_then(|s| s.delta(self).ok())
            .unwrap_or_default()
    }
    pub fn wandfuss(&self, w: &Wand) -> Option<f64> {
        Some(self.ebenen.get(w.ebene)?.z? + self.dz(&w.staffel))
    }
    pub fn dachlagen(&self) -> Vec<Dach> {
        let mut d = self.daecher.clone();
        for a in &mut d {
            a.traufe += self.dz(&a.staffel);
        }
        d
    }
    pub fn detail_lage<'a>(&self, d: &'a Detail) -> std::borrow::Cow<'a, Detail> {
        if d.staffel.is_empty() && d.kopien_staffeln.is_empty() {
            return std::borrow::Cow::Borrowed(d);
        }
        let mut neu = d.clone();
        let delta = |i| self.dz(d.kopien_staffeln.get(&i).unwrap_or(&d.staffel));
        let z = delta(0);
        neu.verschiebe([0., 0., z]);
        for (i, v) in neu.versatz.iter_mut().enumerate() {
            v[2] += delta(i + 1) - z
        }
        std::borrow::Cow::Owned(neu)
    }
    pub fn platten(&self, k: usize) -> Result<Vec<Platte>, String> {
        let e = self
            .ebenen
            .get(k)
            .ok_or("Plattengeschoss nicht gefunden.")?;
        let mut rest = e.kontur.clone();
        let mut teile = Vec::new();
        for s in &self.staffeln {
            for t in s.platten.iter().filter(|t| t.ebene == k) {
                let z = e.z.ok_or("Fußbodenhöhe der Teilplatte fehlt.")? + s.delta(self)?;
                let (ring, r) = t
                    .teile(self, &e.kontur, &rest)
                    .map_err(|e2| format!("{} · {} · {e2}", s.name, e.name))?;
                teile.push(Platte {
                    staffel: s.name.clone(),
                    z,
                    ring,
                });
                rest = r;
            }
        }
        if !rest.is_empty() {
            teile.push(Platte {
                staffel: String::new(),
                z: e.z.unwrap_or_default(),
                ring: rest,
            })
        }
        Ok(teile)
    }
    fn staffel_namen(&self) -> Vec<&str> {
        let mut n = Vec::<&str>::new();
        n.extend(self.waende.iter().map(|w| w.staffel.as_str()));
        n.extend(self.daecher.iter().map(|d| d.staffel.as_str()));
        n.extend(self.treppen.iter().map(|t| t.staffel.as_str()));
        n.extend(self.flaechen.iter().map(|d| d.staffel.as_str()));
        n.extend(
            self.bildbezuege
                .iter()
                .filter_map(|b| b.fassade.as_ref().map(|f| f.staffel.as_str())),
        );
        if let Some(a) = &self.ausbau {
            for d in &a.details {
                n.push(&d.staffel);
                n.extend(d.kopien_staffeln.values().map(|s| s.as_str()));
            }
        }
        n
    }
    pub fn staffeln_pruefen(&self) -> Result<(), String> {
        if self.staffeln.len() > 64 {
            return Err("Zu viele Höhenbezüge.".into());
        }
        let mut namen = BTreeSet::new();
        let mut ebenen = BTreeSet::new();
        let mut gebaeude = BTreeSet::<&str>::new();
        let mut sonderplatten = BTreeSet::new();
        if let Some(l) = &self.lage {
            gebaeude.insert(&l.id);
        }
        for s in &self.staffeln {
            if s.name.trim().is_empty()
                || s.name.trim() != s.name
                || s.name.len() > 128
                || !namen.insert(s.name.as_str())
                || s.grund.trim().is_empty()
            {
                return Err("Eindeutigen Gebäudeteil und Begründung der Höhenlage angeben.".into());
            }
            s.delta(self)?;
            if !s.gebaeude.is_empty()
                && (!gebaeude.insert(&s.gebaeude)
                    || s.gebaeude.len() > 256
                    || self.lage.is_some()
                        && self
                            .gebaeude()
                            .iter()
                            .filter(|g| g["id"] == s.gebaeude)
                            .count()
                            != 1)
            {
                return Err(format!("{} · Die Kartenkennung fehlt, ist mehrdeutig oder bereits vergeben. Zuordnung prüfen.",s.name));
            }
            if s.platten.is_empty() || s.platten.len() > self.ebenen.len() {
                return Err(
                    "Mindestens eine und je Ebene nur eine Plattenzuordnung angeben.".into(),
                );
            }
            let mut k = BTreeSet::new();
            for p in &s.platten {
                if p.anbau.is_empty() == s.eigenstaendig() {
                    return Err("Anbauten und geteilte Platten getrennt zuordnen.".into());
                }
                if !k.insert(p.ebene) || p.ebene >= self.ebenen.len() {
                    return Err("Teilplatte mehrfach oder unbekannt.".into());
                }
                if let Some(t) = p.sonderplatte(self)? {
                    if !sonderplatten.insert((p.ebene, &t.name)) {
                        return Err(format!(
                            "Teilgeschoss „{}“ ist mehreren Gebäudeteilen zugeordnet.",
                            t.name
                        ));
                    }
                    for w in self
                        .waende
                        .iter()
                        .filter(|w| w.staffel == s.name && w.ebene == p.ebene)
                    {
                        if !anbau::achse_in_ring(w.a, w.b, &t.kontur) {
                            return Err(format!(
                                "{} · Die Wandachse liegt außerhalb des Teilgeschosses „{}“.",
                                w.id, t.name
                            ));
                        }
                    }
                }
                ebenen.insert(p.ebene);
            }
            if !s.gebaeude.is_empty() && !s.eigenstaendig() {
                if let Some(l) = &self.lage {
                    let g = self
                        .gebaeude()
                        .iter()
                        .find(|g| g["id"] == s.gebaeude)
                        .ok_or("Zusätzlicher Kartenumriss fehlt.")?;
                    if !s.deckt_karte(self, l, g) {
                        return Err(format!("{} · Der zusätzliche Kartenumriss überdeckt keine Platte dieses Gebäudeteils.",s.name));
                    }
                }
            }
            if self
                .waende
                .iter()
                .any(|w| w.staffel == s.name && !k.contains(&w.ebene))
            {
                return Err(format!(
                    "{} · Eine zugeordnete Wand hat keinen Geschossbezug in diesem Gebäudeteil.",
                    s.name
                ));
            }
        }
        for n in self.staffel_namen() {
            if !n.is_empty() && !namen.contains(n) {
                return Err(format!("Gebäudeteil {n} fehlt."));
            }
        }
        for d in self.ausbau.iter().flat_map(|a| &a.details) {
            if d.kopien_staffeln.keys().any(|&i| i > d.versatz.len()) {
                return Err(format!("{} · Zugeordnete Wiederholung fehlt.", d.name));
            }
        }
        for k in ebenen {
            let platten = self.platten(k)?;
            anbau::pruefe_platten(self, k)?;
            for t in self
                .treppen
                .iter()
                .filter(|t| t.ebene + 1 == k || t.ebene == k)
            {
                let (a, b) = if t.ebene + 1 == k {
                    t.loch()
                } else {
                    rahmen(t.linie.iter())
                };
                if !platten.iter().any(|p| {
                    p.staffel == t.staffel && rechteck(a, b).iter().all(|&e| enthaelt(&p.ring, e))
                }) {
                    return Err(format!("{} · Treppe und Ausschnitt müssen auf derselben Teilplatte liegen. Übergänge zwischen Teilgeschossen gesondert prüfen.",self.ebenen[k].name));
                }
            }
        }
        Ok(())
    }
}

fn binden(slot: &mut String, n: &str) -> Result<(), String> {
    if !slot.is_empty() {
        return Err(format!(
            "Zuordnung mehrfach oder bereits in „{slot}“ gebunden."
        ));
    }
    *slot = n.to_owned();
    Ok(())
}
impl Auswahl {
    pub fn lesen(m: &Modell, s: &Stufe) -> Self {
        let aktiv = |n: &str| n == s.name;
        let mut aus = Self {
            stufe: s.clone(),
            waende: Some(
                m.waende
                    .iter()
                    .filter(|w| aktiv(&w.staffel))
                    .map(|w| w.id.clone())
                    .collect(),
            ),
            ..Default::default()
        };
        for (i, t) in m.treppen.iter().enumerate() {
            if aktiv(&t.staffel) {
                aus.treppen.push(i)
            }
        }
        for (i, d) in m.daecher.iter().enumerate() {
            if aktiv(&d.staffel) {
                aus.daecher.push(i)
            }
        }
        for (i, f) in m.flaechen.iter().enumerate() {
            if aktiv(&f.staffel) {
                aus.flaechen.push(i)
            }
        }
        for b in &m.bildbezuege {
            if b.fassade.as_ref().is_some_and(|f| aktiv(&f.staffel)) {
                aus.bilder.push(b.bild)
            }
        }
        for (i, d) in m.ausbau.iter().flat_map(|a| &a.details).enumerate() {
            if aktiv(&d.staffel) {
                aus.details.push(i)
            }
            for (&j, n) in &d.kopien_staffeln {
                if aktiv(n) {
                    aus.kopien.entry(i).or_default().push(j)
                }
            }
        }
        aus
    }
    pub fn loesen(m: &mut Modell, name: &str) -> Result<(), String> {
        if name.is_empty() || !m.staffeln.iter().any(|s| s.name == name) {
            return Err("Höhenbezug nicht gefunden.".into());
        }
        let frei = |s: &mut String| {
            if s == name {
                s.clear()
            }
        };
        for w in &mut m.waende {
            if w.staffel == name && w.fixiert {
                return Err(format!("{} ist fixiert.", w.id));
            }
            frei(&mut w.staffel);
        }
        for d in &mut m.daecher {
            frei(&mut d.staffel)
        }
        for t in &mut m.treppen {
            frei(&mut t.staffel)
        }
        for f in &mut m.flaechen {
            frei(&mut f.staffel)
        }
        for b in &mut m.bildbezuege {
            if let Some(f) = &mut b.fassade {
                frei(&mut f.staffel)
            }
        }
        for d in m.ausbau.iter_mut().flat_map(|a| &mut a.details) {
            frei(&mut d.staffel);
            d.kopien_staffeln.retain(|_, s| s != name);
        }
        m.staffeln.retain(|s| s.name != name);
        Ok(())
    }
    pub fn waende_in_platten(&self, m: &Modell) -> Result<Vec<String>, String> {
        let mut aus = vec![];
        for p in &self.stufe.platten {
            let e = m
                .ebenen
                .get(p.ebene)
                .ok_or("Ebene der Teilplatte nicht gefunden.")?;
            let (ring, _) = p.teile(m, &e.kontur, &e.kontur)?;
            for w in m.waende.iter().filter(|w| w.ebene == p.ebene) {
                let mitte = enthaelt(&ring, mix(w.a, w.b, 0.5));
                if [0.01, 0.99]
                    .iter()
                    .any(|&t| enthaelt(&ring, mix(w.a, w.b, t)) != mitte)
                {
                    return Err(format!("{} · Die Trennung schneidet die Wand. Die Teilung an einer Wandkante ansetzen oder die Wände ausdrücklich zuordnen.",w.id));
                }
                if mitte {
                    aus.push(w.id.clone())
                }
            }
        }
        Ok(aus)
    }
    /// Auf einer Kopie aufrufen. Erst eine vollständig gültige Zuordnung
    /// darf die Vorschau ersetzen.
    pub fn binden(&self, m: &mut Modell) -> Result<(), String> {
        let n = self.stufe.name.as_str();
        if n.trim().is_empty() || m.staffeln.iter().any(|s| s.name == n) {
            return Err("Neuen eindeutigen Namen für den Gebäudeteil wählen.".into());
        }
        if !self.stufe.gebaeude.is_empty() && !self.stufe.eigenstaendig() && m.lage.is_none() {
            return Err(
                "Für den zusätzlichen Kartenumriss zuerst die Lage des Gebäudes zuordnen.".into(),
            );
        }
        let waende = if let Some(werte) = &self.waende {
            werte.clone()
        } else {
            self.waende_in_platten(m)?
        };
        if waende.is_empty() {
            return Err(format!("{n} · Keine Wände im Teilgeschoss ausgewählt."));
        }
        let mut ids = waende.iter().map(|s| s.as_str()).collect::<BTreeSet<_>>();
        if ids.len() != waende.len() {
            return Err("Wand mehrfach im Gebäudeteil.".into());
        }
        for w in &mut m.waende {
            if ids.remove(w.id.as_str()) {
                if w.fixiert {
                    return Err(format!("{} ist fixiert.", w.id));
                }
                binden(&mut w.staffel, n)?;
            }
        }
        if let Some(id) = ids.first() {
            return Err(format!("Unbekannte Wand {id}."));
        }
        for &i in &self.daecher {
            binden(
                &mut m
                    .daecher
                    .get_mut(i)
                    .ok_or_else(|| format!("Dach {i} fehlt."))?
                    .staffel,
                n,
            )?
        }
        for &i in &self.treppen {
            let t = m.treppen.get_mut(i).ok_or("Treppe fehlt.")?;
            if ![t.ebene, t.ebene + 1]
                .iter()
                .all(|&k| self.stufe.platten.iter().any(|p| p.ebene == k))
            {
                return Err("Antritt und Austritt der Treppe gemeinsam zuordnen.".into());
            }
            binden(&mut t.staffel, n)?
        }
        for &i in &self.flaechen {
            binden(
                &mut m
                    .flaechen
                    .get_mut(i)
                    .ok_or_else(|| format!("Platte {i} fehlt."))?
                    .staffel,
                n,
            )?
        }
        for &i in &self.bilder {
            let mut treffer = m
                .bildbezuege
                .iter_mut()
                .filter(|b| b.bild == i)
                .filter_map(|b| b.fassade.as_mut());
            let f = treffer
                .next()
                .ok_or_else(|| format!("Keine registrierte Fassade zu Bild #{i}."))?;
            if treffer.next().is_some() {
                return Err(format!("Bild #{i} · Fassade nicht eindeutig."));
            }
            binden(&mut f.staffel, n)?;
        }
        for &i in &self.details {
            binden(
                &mut m
                    .ausbau
                    .as_mut()
                    .and_then(|a| a.details.get_mut(i))
                    .ok_or_else(|| format!("Detail {i} fehlt."))?
                    .staffel,
                n,
            )?;
        }
        for (&i, js) in &self.kopien {
            let d = m
                .ausbau
                .as_mut()
                .and_then(|a| a.details.get_mut(i))
                .ok_or_else(|| format!("Detail {i} fehlt."))?;
            if !d.staffel.is_empty() || js.is_empty() {
                return Err(
                    "Entweder die komplette Detailgruppe oder einzelne Kopien wählen.".into(),
                );
            }
            for &j in js {
                if j > d.versatz.len() {
                    return Err(format!("{} · Kopie {j} fehlt.", d.name));
                }
                binden(d.kopien_staffeln.entry(j).or_default(), n)?;
            }
        }
        m.staffeln.push(self.stufe.clone());
        m.staffeln_pruefen()
    }
    pub fn vorschau(&self, m: &Modell, alt: Option<&str>) -> Result<Modell, String> {
        let mut neu = m.clone();
        let index = alt.and_then(|n| m.staffeln.iter().position(|s| s.name == n));
        if let Some(n) = alt {
            Self::loesen(&mut neu, n)?;
        }
        self.binden(&mut neu)?;
        if let Some(i) = index {
            // Bei mehreren Flügeln müssen Reihenfolge, Farben und
            // bereits gespeicherte Zuordnungen stabil bleiben.
            neu.staffeln[i..].rotate_right(1);
        }
        neu.pruefen()?;
        Ok(neu)
    }
}

pub fn bericht(m: &Modell) -> Value {
    Value::Array(m.staffeln.iter().map(|s|{
        let aus=Auswahl::lesen(m,s);
        let dz=s.delta(m).ok();
        let werte=s.platten.iter().filter_map(|t|{
            let e=m.ebenen.get(t.ebene)?;
            let z=e.z?+dz?;
            let ring=m.platten(t.ebene).ok()?.into_iter().find(|p|p.staffel==s.name)?.ring;
            let ids=m.waende.iter().filter(|w|w.ebene==t.ebene && w.staffel==s.name).collect::<Vec<_>>();
            let karte=m.lage.as_ref().and_then(|l|l.ringvergleich(m,&s.gebaeude,&ring)).map(|(r,h,n)|json!({"rmsM":r,"maxM":h,"punkte":n}));
            let anschluss=anbau::abstand(if t.teilgeschoss.is_some(){&ring}else{&t.anbau},&e.kontur);
            Some(json!({"ebene":t.ebene,"name":e.name,"teilgeschoss":t.teilgeschoss,"zBasis":e.z,"zTeil":z,"okLicht":e.hoehe.map(|h|z+h),"kartenvergleich":karte,"abstandZurBezugskontur":anschluss,
                "flaeche":flaeche(&ring).abs(),"kontur":ring,"waende":ids.len(),"oeffnungen":ids.iter().map(|w|w.oeffnungen.len()).sum::<usize>()}))
        }).collect::<Vec<_>>();
        json!({"name":s.name,"versatz":dz,"bezug":s.bezug,"anteil":s.anteil,"grund":s.grund,"zuordnung":aus,"platten":werte,
            "gebaeude":s.gebaeude,"eigenerUmriss":s.eigenstaendig()})
    }).collect())
}
