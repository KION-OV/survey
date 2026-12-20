//! Höhenkorrektur von Fassadenöffnungen über Geschossgrenzen. Die aktive
//! Kennung zieht mit. Eine zuvor doppelt gezeichnete Hypothese bleibt mit
//! altem Bezug und Beleg im Projekt und im Bericht nachvollziehbar.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Nachweis {
    pub von: String,
    pub nach: String,
    pub vorher: Oeffnung,
    pub vorher_z: Option<f64>,
    pub nachher: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub weiter_in: String,
    pub nachher_z: Option<f64>,
    pub einheit: String,
    pub beleg: String,
    pub zusammengefasst: bool,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Wechsel {
    pub id: String,
    pub von: String,
    pub nach: String,
    pub bruestung: Option<f64>,
    pub hoehe: Option<f64>,
    /// Wand im direkt darüberliegenden Geschoss. Leere Kennung löst
    /// einen vorhandenen Anschluss mit passenden neuen Maßen.
    pub weiter_in: Option<String>,
    pub doppelt_mit: Option<String>,
    pub beleg: String,
}
pub fn gleich(a: &Wand, b: &Wand) -> bool {
    a.ebene != b.ebene
        && a.staffel == b.staffel
        && !a.fixiert
        && !b.fixiert
        && ((dist(a.a, b.a) < 1e-5 && dist(a.b, b.b) < 1e-5)
            || (dist(a.a, b.b) < 1e-5 && dist(a.b, b.a) < 1e-5))
}
pub(crate) fn umsetzen(m: &mut Modell, liste: Vec<Wechsel>) -> Result<(), String> {
    let mut neu = m.clone();
    vorbereiten(&mut neu, liste)?;
    neu.pruefen()?;
    neu.schutz_oben(m)?;
    *m = neu;
    Ok(())
}
pub(super) fn vorbereiten(m: &mut Modell, liste: Vec<Wechsel>) -> Result<(), String> {
    if liste.is_empty() {
        return Ok(());
    }
    if liste.len() > 512 {
        return Err("Zu viele geänderte Öffnungsbezüge.".into());
    }
    let mut ids = BTreeSet::new();
    for x in &liste {
        if !ids.insert(x.id.clone()) || x.beleg.trim().is_empty() || x.beleg.len() > 4000 {
            return Err("Öffnungsbezug doppelt oder Begründung fehlt.".into());
        }
    }
    let mut zusammen = BTreeSet::new();
    for x in liste {
        let v = m
            .waende
            .iter()
            .position(|w| w.id == x.von)
            .ok_or("Bisherige Wand fehlt.")?;
        let n = m
            .waende
            .iter()
            .position(|w| w.id == x.nach)
            .ok_or("Neue Wand fehlt.")?;
        let a = &m.waende[v];
        let b = &m.waende[n];
        let selbe = v == n;
        if selbe && (x.weiter_in.is_none() || x.doppelt_mit.is_some() || a.fixiert) {
            return Err(
                "Für einen Durchgang die obere Wand und gemeinsam zu prüfende Maße eingeben."
                    .into(),
            );
        }
        if !selbe && !gleich(a, b) {
            return Err(format!("{} · Für den Geschosswechsel müssen die Wandachsen deckungsgleich, demselben Teil zugeordnet und frei bearbeitbar sein.",x.id));
        }
        let i = a
            .oeffnungen
            .iter()
            .position(|o| o.id == x.id)
            .ok_or_else(|| {
                format!(
                    "{} · Die Öffnung liegt nicht an der angegebenen Wand.",
                    x.id
                )
            })?;
        let vorher = a.oeffnungen[i].clone();
        let vorher_z = m.wandfuss(a).zip(vorher.bruestung).map(|(z, h)| z + h);
        let ziel_z = m.wandfuss(b).ok_or("Fußpunkt der Zielwand fehlt.")?;
        let mut neu = vorher.clone();
        if (x.doppelt_mit.is_some() && (x.weiter_in.is_some() || !neu.weiter_in.is_empty()))
            || (!neu.weiter_in.is_empty() && x.weiter_in.is_none())
            || (selbe && neu.weiter_in.is_empty() && x.weiter_in.as_deref() == Some(""))
        {
            return Err(format!(
                "{} · Die geschossübergreifende Zuordnung ausdrücklich prüfen und angeben.",
                x.id
            ));
        }
        if let Some(id) = x.weiter_in {
            neu.weiter_in = id;
        }
        if dist(a.a, b.b) < 1e-5 {
            neu.ab = (b.laenge() - neu.ab - neu.breite).max(0.);
            if let Some(anschlag) = &mut neu.anschlag {
                anschlag.band_b = !anschlag.band_b;
                anschlag.umgekehrt = !anschlag.umgekehrt;
            }
        }
        let mut nachweis = Nachweis {
            von: x.von,
            nach: x.nach,
            vorher,
            vorher_z,
            nachher: neu.id.clone(),
            weiter_in: neu.weiter_in.clone(),
            nachher_z: None,
            einheit: m.einheit.clone(),
            beleg: x.beleg.clone(),
            zusammengefasst: false,
        };
        let vermerk = if !neu.weiter_in.is_empty() {
            format!(
                "Annahme · {} in {} und {}. Deckenanschluss im Bereich der Laibung prüfen. {}",
                x.id, nachweis.nach, neu.weiter_in, x.beleg
            )
        } else {
            format!(
                "Annahme · {} von {} nach {} · {}",
                x.id, nachweis.von, nachweis.nach, x.beleg
            )
        };
        if let Some(id) = x.doppelt_mit {
            if x.bruestung.is_some()
                || x.hoehe.is_some()
                || ids.contains(&id)
                || !zusammen.insert(id.clone())
                || neu.plan_als_tuer
                || neu.anschlag.is_some()
            {
                return Err("Für eine Doppelzuordnung den unveränderten Zielbezug ohne Maßänderung verwenden. Manuelle Anschläge und Torzuordnungen sind geschützt.".into());
            }
            let ziel = m.waende[n]
                .oeffnungen
                .iter_mut()
                .find(|o| o.id == id)
                .ok_or("Ziel der zusammengehörigen Öffnungen fehlt.")?;
            if ziel.art != neu.art
                || ziel.ab >= neu.ab + neu.breite
                || neu.ab >= ziel.ab + ziel.breite
            {
                return Err(format!("{} und {id} · Art und horizontale Überdeckung des gemeinsamen Öffnungsfelds prüfen.",x.id));
            }
            ziel.offen.push(vermerk);
            nachweis.nachher = id;
            nachweis.zusammengefasst = true;
            nachweis.nachher_z = ziel.bruestung.map(|v| ziel_z + v);
            if let Some(a) = &mut m.ausbau {
                for g in &mut a.gruppen {
                    g.ids.retain(|v| *v != x.id)
                }
                a.gruppen.retain(|g| !g.ids.is_empty());
            }
        } else {
            neu.bruestung = Some(
                x.bruestung
                    .ok_or("Neue Brüstung oder Schwelle ab Zielgeschoss fehlt.")?,
            );
            if let Some(h) = x.hoehe {
                neu.hoehe = Some(h)
            }
            neu.offen.push(vermerk);
            nachweis.nachher_z = neu.bruestung.map(|v| ziel_z + v);
            if selbe {
                m.waende[n].oeffnungen[i] = neu;
            } else {
                m.waende[n].oeffnungen.push(neu);
            }
        }
        if !selbe {
            m.waende[v].oeffnungen.remove(i);
        }
        m.zuordnungen.push(nachweis);
    }
    // Änderungen weiterer Öffnungsmaße im selben Schritt sind möglich.
    // Der Aufrufer prüft die komplette Kopie vor jeder Übernahme.
    Ok(())
}
