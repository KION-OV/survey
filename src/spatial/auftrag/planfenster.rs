//! Vom markierten Bestandsfenster direkt zum Telefon. Die PLAN-Zeile
//! identifiziert nur das Ziel, sie liefert weder Messwert noch Kontrolle.
use super::*;
use crate::plan::Bauteil;
use std::path::Path;

impl Auftrag {
    pub(in crate::spatial) fn planfenster<'a>(
        m: &mobil::Mobil,
        p: &'a Plan,
        id: &str,
    ) -> Resultat<(Self, &'a Bauteil)> {
        let path = p
            .path
            .as_ref()
            .filter(|_| !p.bezug.beispiel)
            .ok_or("Für die Nachmessung das gespeicherte PLAN-Modell öffnen.")?;
        let unique = |token: &str| -> Resultat<&'a Bauteil> {
            let mut found = p.teile.iter().filter(|t| t.token == token);
            found
                .next()
                .filter(|_| found.next().is_none())
                .ok_or_else(|| "Keine eindeutige PLAN-Kennung.".into())
        };
        let o = unique(id)?;
        let w = unique(o.bezug.as_deref().ok_or("Wandbezug prüfen.")?)?;
        if o.art != "Fenster"
            || w.art != "Wand"
            || w.geschoss != o.geschoss
            || !w.laenge().is_finite()
            || w.laenge() <= 0.
            || !o.laenge().is_finite()
            || o.laenge() <= 0.
            || p.ebenen.get(w.geschoss).is_none()
        {
            return Err(
                "Für die Nachmessung ein einzelnes PLAN-Fenster an seiner Wand auswählen.".into(),
            );
        }
        let identity = sha(&(
            "plan-fenster/1",
            &p.bezug,
            &p.raumkennung,
            &w.token,
            &o.token,
        ));
        let mut job = Auftrag::new(m, id, &identity, "sill")?;
        job.quelle = Some((path.clone(), p.bezug.clone()));
        let length = w.laenge();
        let along = |a: crate::plan::Pt| {
            ((a.x - w.a.x) * (w.b.x - w.a.x) + (a.y - w.a.y) * (w.b.y - w.a.y)) / length
        };
        job.fensterfolge(
            &w.token,
            length,
            p.teile
                .iter()
                .filter(|t| t.art == "Fenster" && t.bezug.as_deref() == Some(&w.token))
                .map(|t| {
                    let a = along(t.a);
                    let b = along(t.b);
                    if t.geschoss != w.geschoss
                        || !a.is_finite()
                        || !b.is_finite()
                        || ((b - a).abs() - t.laenge()).abs() > 1e-6
                    {
                        return (t.token.as_str(), 0., 0.);
                    }
                    (t.token.as_str(), a.min(b), a.max(b))
                }),
        );
        Ok((job, w))
    }
    pub(in crate::spatial) fn schreiben(&self, path: &Path, lauf: Option<&Run>) -> Resultat<()> {
        // Nur beim Speichern die Originale lesen. Die Vorschau bindet den
        // Blick an den gespeicherten Befund, die Datei enthält keine Pfade.
        if self.hinweis.is_some() {
            lauf.ok_or("Messlauf unvollständig")?.verify()?;
        }
        if let Some((source, bezug)) = &self.quelle {
            let stand = Plan::oeffnen(source, &false.into())?;
            if stand.bezug != *bezug {
                return Err("PLAN geändert. Stand neu öffnen und einpassen.".into());
            }
        }
        protokoll::neu(
            path,
            &serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?,
        )
    }
}

impl Survey {
    // Die Suche darf nur den Blick zum Fenster lenken, nie eine Zuordnung
    // erzeugen. Bei mehreren Treffern muss der Benutzer den Konflikt klären.
    pub(in crate::spatial) fn nachmessziel(&self, p: &Plan, id: &str) -> Option<(usize, usize)> {
        let (job, wand) = Auftrag::planfenster(&self.mobil, p, id).ok()?;
        let mut treffer = self.items.iter().enumerate().flat_map(|(i, w)| {
            w.holes
                .iter()
                .enumerate()
                .filter_map(move |(j, h)| (h.target == id).then_some((i, j)))
        });
        let (i, j) = treffer.next()?;
        let w = &self.items[i];
        if treffer.next().is_some()
            || w.target != wand.token
            || w.locked
            || w.holes[j].locked
            || bruecke::zeichnungsbeleg(w)
            || w.mobile_sill(j, &self.mobil, self.runs.get(&w.run), p)
                .ok()?
                .task_id
                != job.task_id
        {
            return None;
        }
        Some((i, j))
    }
    pub(crate) fn plan_nachmessung(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        id: &str,
        mobil: &mut Aufnahme,
    ) -> bool {
        if p.path.is_none() || p.bezug.beispiel {
            return false;
        }
        let mut open = false;
        let mut ziel = None;
        ui.push_id(("plan-nachmessung",id),|ui|{
            ui.collapsing(crate::sprache::t("Brüstung vor Ort nachmessen"),|ui|{
                ui.label(crate::sprache::t("Ab Fertigfußboden messen und unabhängig kontrollieren. Die PLAN-Maße dienen nur zur Zuordnung."));
                match Auftrag::planfenster(&self.mobil,p,id) {
                    Err(e)=>{
                        ui.label(crate::sprache::meldung(e));
                        open=ui.button(crate::sprache::t("Aufnahmeort wählen")).clicked();
                    }
                    Ok((job,_))=>{
                        ui.label(self.mobil.location());
                        let job=self.planblick(job,p,id);
                        job.save(ui,self);
                        match job.pair(&self.mobil) {
                            Err(e)=>{ui.colored_label(crate::design::WARNUNG,crate::sprache::meldung(e));}
                            Ok(Some(pair))=>{
                                if let (Some(a),Some(b))=(pair.value.mm,pair.control.mm){
                                    ui.label(crate::sprache::satz!("Messung {a} mm · Kontrolle {b} mm"));
                                }
                                ziel=self.nachmessziel(p,id);
                                if let Some((i,j))=ziel{
                                    ui.label(crate::sprache::satz!("Wand {} · Fenster {}",self.items[i].id,self.items[i].holes[j].id));
                                }else{
                                    ui.label(crate::sprache::t("Im räumlichen Aufmaß Wand und Fenster zuordnen. Beide Belege am selben Fenster prüfen."));
                                }
                                open=ui.button(crate::sprache::t("Zur Prüfung im Aufmaß")).clicked();
                            }
                            Ok(None)=>{}
                        }
                    }
                }
            });
        });
        if open {
            self.detail = false;
            if let Some((i, j)) = ziel {
                self.selected = i;
                let key = super::sprung(p, &self.items[i], &self.items[i].holes[j].id);
                ui.data_mut(|d| d.insert_temp(key, true));
            } else {
                mobil.offen = true;
            }
        }
        open
    }
}
