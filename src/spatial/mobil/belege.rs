//! Auf das Maß bezogene Originale nur beim Prüfen, Übernehmen und Ausgeben
//! vollständig lesen. Eine fremde Datei oder ein fehlender Beleg bleibt offen.
use super::*;
use crate::aufnahme::{Capture as Datei, Measure};
use std::path::Path;
struct Original<'a> {
    datei: &'a Datei,
    sha: &'a str,
    depot: &'a Path,
}
impl Mobil {
    fn original(&self, c: &Measure) -> Resultat<Option<Original<'_>>> {
        let Some(id) = &c.image else { return Ok(None) };
        let stand = self
            .mass_stand(&c.id)
            .filter(|s| s.data.controls.contains(c))
            .ok_or("Mobilbeleg veraltet oder nicht eindeutig.")?;
        let datei = stand
            .data
            .captures
            .iter()
            .find(|f| f.id == *id && f.area == c.area)
            .ok_or("Beleg und Messort prüfen.")?;
        let sha = stand.hashes.get(id).ok_or("Prüfwert fehlt.")?;
        let depot = self.locations.get(sha).ok_or("Depot fehlt.")?;
        Ok(Some(Original { datei, sha, depot }))
    }
    pub(super) fn mass_stand(&self, id: &str) -> Option<&Study> {
        // Eine Kennung darf sich mit der Revision, nie mit dem Projekt ändern.
        let mut projekt = None;
        for s in self
            .library
            .entries()
            .iter()
            .filter(|s| s.data.controls.iter().any(|m| m.id == id))
        {
            if projekt.is_some_and(|p| p != &s.data.id) {
                return None;
            }
            projekt = Some(&s.data.id);
        }
        self.latest(projekt?)
    }
    pub(in crate::spatial) fn pruefe_beleg(&self, c: &Measure) -> Resultat<()> {
        if let Some(o) = self.original(c)? {
            depot::verify(o.depot, o.datei, o.sha, &Progress::default()).map_err(|_| {
                format!(
                    "{} · Belegdatei „{}“ fehlt oder ist verändert. Original im Depot prüfen.",
                    c.evidence, o.datei.name
                )
            })?;
        }
        Ok(())
    }
    pub(in crate::spatial) fn pruefe_paar(&self, p: &feld::Pair) -> Resultat<()> {
        for r in [&p.value, &p.control] {
            if let Some(c) = &r.mobile {
                self.pruefe_beleg(c)?;
            }
        }
        Ok(())
    }
    pub(in crate::spatial) fn pruefe_strecken(&self, registrierung: &[Value]) -> Resultat<()> {
        let mut geprueft = BTreeSet::new();
        for r in registrierung {
            for d in r["distances"].as_array().into_iter().flatten() {
                let Some(v) = d.get("mobile") else { continue };
                let c: Measure =
                    serde_json::from_value(v.clone()).map_err(|_| "Kontrollstrecke unlesbar.")?;
                if c.image.is_some() && geprueft.insert(c.id.clone()) {
                    self.pruefe_beleg(&c)?;
                }
            }
        }
        Ok(())
    }
    pub(in crate::spatial) fn pruefwert(&self, c: &Measure) -> Resultat<Option<&str>> {
        Ok(self.original(c)?.map(|o| o.sha))
    }
    pub(in crate::spatial) fn dateiname(&self, c: &Measure) -> Resultat<Option<String>> {
        Ok(self
            .original(c)?
            .map(|o| format!("{} · SHA-256 {}", o.datei.name, o.sha)))
    }
}
