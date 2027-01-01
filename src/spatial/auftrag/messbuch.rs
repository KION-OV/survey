//! Rückweg aus dem Aufnahmeprojekt in die einzelne Zeile der Zeichnung.
//! Die Herkunft bleibt nach dem Speichern über zwei unveränderte Beobachtungen prüfbar.
use super::*;
use crate::atelier::{
    messbuch::{Beleg, Methode, Mobilbezug, Reihe, Werte, Ziel},
    Modell,
};

fn bezug(m: &Modell, z: &Ziel, mobil: &mobil::Mobil) -> Resultat<Auftrag> {
    let Ziel::Oeffnung(wid, id) = z else {
        return Err("Fenster wählen.".into());
    };
    let w = m
        .waende
        .iter()
        .find(|w| w.id == *wid)
        .ok_or("Wand fehlt.")?;
    let o = w
        .oeffnungen
        .iter()
        .find(|o| o.id == *id && o.art == "Fenster")
        .ok_or("Fenster fehlt.")?;
    let ebene = m.ebenen.get(w.ebene).ok_or("Geschoss fehlt.")?;
    // Die Brüstung selbst ist das Ziel und darf sich ändern. Die übrigen
    // Bezugswerte bilden die Identität des Auftrags, einschließlich Richtung.
    let key = sha(&(
        "zeichnung",
        &m.id,
        &w.id,
        w.ebene,
        ebene.z,
        w.a,
        w.b,
        w.dicke,
        w.hoehe,
        &o.id,
        o.ab,
        o.breite,
        o.hoehe,
        &o.weiter_in,
    ));
    Auftrag::new(mobil, id, &key, "sill")
}
fn to_pair(a: &Measure, b: &Measure) -> Resultat<(Beleg, Werte)> {
    if a.role != Role::Detail
        || b.role != Role::Control
        || a.id == b.id
        || a.area != b.area
        || a.image.is_some() && a.image == b.image
        || a.evidence.trim().to_lowercase() == b.evidence.trim().to_lowercase()
    {
        return Err("Beide Beobachtungen am selben Ort mit getrennten Belegen erfassen.".into());
    }
    let beleg = Beleg {
        methode: Methode::Feld,
        quelle: a.evidence.clone(),
        kontrolle: b.evidence.clone(),
        genauigkeit_mm: Some(a.sigma),
        kontrollgenauigkeit_mm: Some(b.sigma),
        ..Default::default()
    };
    Ok((
        beleg,
        Werte {
            messung: Some(a.mm / 1000.),
            kontrolle: Some(b.mm / 1000.),
        },
    ))
}
impl Survey {
    pub(crate) fn auftrag_zeichnung(&self, m: &Modell, z: &Ziel) -> Resultat<Auftrag> {
        bezug(m, z, &self.mobil)
    }
    pub(crate) fn mobilwerte(&self, job: &Auftrag) -> Resultat<Option<(Beleg, Werte, Mobilbezug)>> {
        let Some(pair) = job.pair(&self.mobil)? else {
            return Ok(None);
        };
        let (Some(a), Some(b)) = (pair.value.mobile, pair.control.mobile) else {
            return Err("Beide Beobachtungen fehlen.".into());
        };
        let (mut beleg, werte) = to_pair(&a, &b)?;
        let spur = Mobilbezug {
            auftrag: job.task_id.clone(),
            messung: a.id.clone(),
            kontrolle: b.id.clone(),
            digest: sha(&(&a, &b)),
            veraltet: false,
        };
        beleg.notiz = format!(
            "{} · {} · {} · {}",
            self.mobil.location(),
            job.task_id,
            a.id,
            b.id
        );
        Ok(Some((beleg, werte, spur)))
    }
    pub(crate) fn mobilort(&self) -> String {
        self.mobil.location()
    }
    fn spur_gueltig(&self, r: &Reihe, modell: Option<&Modell>) -> Resultat<()> {
        let Some(t) = &r.mobil else { return Ok(()) };
        let a = self
            .mobil
            .point(&t.messung)
            .ok_or("Mobile Messung fehlt.")?;
        let b = self
            .mobil
            .point(&t.kontrolle)
            .ok_or("Mobile Kontrolle fehlt.")?;
        let ctx = self.mobil.context(a)?;
        if let Some(m) = modell {
            let job = bezug(m, &r.ziel, &ctx)?;
            if job.task_id != t.auftrag || !job.matches(a) || !job.matches(b) {
                return Err(
                    "Das Fenster oder sein Bezug hat sich geändert. Neu nachmessen.".into(),
                );
            }
        }
        let (beleg, werte) = to_pair(a, b)?;
        let u = r.fuer(1);
        let token = |k: &str, p: &str| format!("{PREFIX}{}/{k}/{p}", t.auftrag);
        if !matches!(r.ziel, Ziel::Oeffnung(..))
            || a.a != token("M", "A")
            || a.b != token("M", "B")
            || b.a != token("K", "A")
            || b.b != token("K", "B")
            || !ctx.measures().any(|v| v == b)
            || sha(&(a, b)) != t.digest
            || r.werte.get(1) != Some(&werte)
            || u.methode != beleg.methode
            || u.quelle != beleg.quelle
            || u.kontrolle != beleg.kontrolle
            || u.genauigkeit_mm != beleg.genauigkeit_mm
            || u.kontrollgenauigkeit_mm != beleg.kontrollgenauigkeit_mm
        {
            return Err("Mobilbelege stimmen nicht mehr mit den Messwerten überein.".into());
        }
        Ok(())
    }
    pub(crate) fn mobilvorschau(&self, m: &Modell) -> Resultat<()> {
        let r = m.messbuch.reihen.last().ok_or("Messung fehlt.")?;
        self.spur_gueltig(r, Some(m))
    }
    pub(crate) fn aktualisiere_mobilmasse(&self, m: &mut Modell) {
        for r in &mut m.messbuch.reihen {
            if r.mobil.is_none() {
                continue;
            }
            let veraltet = self.spur_gueltig(r, None).is_err();
            if let Some(t) = &mut r.mobil {
                t.veraltet = veraltet;
            }
        }
    }
    pub(crate) fn pruefe_mobilmasse(&self, m: &Modell) -> Resultat<()> {
        for r in &m.messbuch.reihen {
            if let Some(t) = &r.mobil {
                if !t.veraltet {
                    self.spur_gueltig(r, None)?;
                }
            }
        }
        Ok(())
    }
}
