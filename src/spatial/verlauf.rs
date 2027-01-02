//! Bedienung der PLAN-Rückgabe. Messkontrollen bleiben am Original.
//! Ein lokaler Rückzug hat keinerlei Wirkung auf eine bereits ausgegebene Datei.
use super::*;
use protokoll::{Ausgabe, Ausschnitt, Eintrag, Pruefung, Wand};
use rueckgabe::Achse;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Zurueckgestellt {
    wand: String,
    stand: String,
    pub grund: String,
}

fn stand(i: &Item, o: &Hole) -> String {
    sha(&(
        &i.id,
        &i.level,
        &i.target,
        &i.run,
        i.geom,
        i.proof.reversed,
        o,
    ))
}

fn belege(i: &Item) -> String {
    let mut quelle = json!(i.source);
    quelle["geom"][6] = Value::Null;
    let mut zusatz = json!(i.supplements);
    if let Some(map) = zusatz.as_object_mut() {
        for e in map.values_mut() {
            e["geom"][6] = Value::Null;
        }
    }
    sha(&(&i.run, quelle, zusatz))
}

impl Survey {
    pub(super) fn plan_teil(&self, i: &Item) -> Resultat<Item> {
        let mut teil = i.clone();
        for (id, z) in self.zurueckgestellt.iter().filter(|(_, z)| z.wand == i.id) {
            let o =
                i.holes.iter().find(|o| o.id == *id).ok_or_else(|| {
                    format!("{id} · Zurückgestellte Öffnung fehlt. Auswahl prüfen.")
                })?;
            if z.stand != stand(i, o) || z.grund.trim().is_empty() {
                return Err(format!("{id} · Wand oder Öffnung geändert. Zurückstellung aufheben und neu entscheiden."));
            }
        }
        teil.holes.retain(|o| {
            !self
                .zurueckgestellt
                .get(&o.id)
                .is_some_and(|z| z.wand == i.id)
        });
        Ok(teil)
    }

    fn umschalten(&mut self, ix: usize, id: &str, grund: Option<String>) -> Resultat<()> {
        let i = self.items.get_mut(ix).ok_or("Wand fehlt.")?;
        if let Some(grund) = grund {
            let o = i
                .holes
                .iter()
                .find(|o| o.id == id)
                .ok_or("Öffnung fehlt.")?;
            if self.zurueckgestellt.contains_key(id) || grund.trim().is_empty() {
                return Err("Diese Öffnung ist schon zurückgestellt oder der Grund fehlt.".into());
            }
            self.zurueckgestellt.insert(
                id.into(),
                Zurueckgestellt {
                    wand: i.id.clone(),
                    stand: stand(i, o),
                    grund,
                },
            );
        } else {
            if self.zurueckgestellt.get(id).is_none_or(|z| z.wand != i.id) {
                return Err("Zurückstellung gehört zu einer anderen Wand.".into());
            }
            self.zurueckgestellt.remove(id);
        }
        // Die gemeinsame Auswahl für IFC bleibt erhalten. Der neue Umfang
        // macht den PLAN-Prüfschritt über vorschau_stand ungültig.
        self.proposal = Value::Null;
        Ok(())
    }

    pub(super) fn teilmenge(&mut self, ui: &mut Ui, index: usize) {
        let i = &self.items[index];
        if i.kind != "Wand" {
            return;
        }
        let mut wechsel = None;
        if let Some(alt) = self.fruehere_ziele.get(&i.id) {
            ui.label(crate::sprache::satz!(
                "Früherer PLAN-Bezug · {alt} · Ziel im geöffneten Stand erneut wählen."
            ));
        }
        let liste = self
            .zurueckgestellt
            .iter()
            .filter(|(_, z)| z.wand == i.id)
            .collect::<Vec<_>>();
        if !liste.is_empty() {
            ui.colored_label(crate::design::WARNUNG,crate::sprache::satz!("{} Öffnungen für PLAN zurückgestellt. Vorhandene Öffnungen bleiben an ihrer Station.",liste.len()));
        }
        if i.holes.is_empty() && liste.is_empty() {
            return;
        }
        ui.push_id(("teilmenge",&i.id),|ui|{
            ui.collapsing(crate::sprache::t("Öffnungen für PLAN auswählen"),|ui|{
                ui.label(crate::sprache::t("Zurückgestellte Öffnungen bleiben bis zur erneuten Auswahl aus der PLAN-Rückgabe ausgenommen. Aufmaß und IFC bleiben vollständig."));
                for (id,z) in liste {
                    ui.push_id(id,|ui|{
                        ui.label(format!("{id} · {}",crate::sprache::t(&z.grund)));
                        if ui.button(crate::sprache::t("Zurückstellung aufheben")).clicked() { wechsel=Some((id.clone(),None)); }
                    });
                }
                for o in &i.holes {
                    if let Some(alt) = self.fruehere_ziele.get(&o.id) {
                        ui.label(crate::sprache::satz!("{} · früheres PLAN-Ziel {alt}",o.id));
                    }
                    if self.zurueckgestellt.contains_key(&o.id) { continue; }
                    ui.push_id(&o.id,|ui|{
                        ui.label(format!("{} {} · {}",crate::sprache::t(&o.kind),o.id,rueckgabe::masse_fuer(o.rect,crate::sprache::aktiv())));
                        if ui.button(crate::sprache::t("Nur für PLAN zurückstellen")).clicked() {
                            wechsel=Some((o.id.clone(),Some("Teilmenge manuell gewählt".into())));
                        }
                    });
                }
            });
        });
        if let Some((id, grund)) = wechsel {
            if let Err(e) = self.umschalten(index, &id, grund) {
                ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(e));
            } else {
                ui.label(crate::sprache::t(
                    "Teilmenge geändert. Rückgabe vor dem Speichern erneut prüfen.",
                ));
            }
        }
    }

    pub(super) fn revision(&mut self, alt: crate::plan::Bezug, quelle: Survey) -> Resultat<String> {
        if !self.items.is_empty()
            || !self.parts.is_empty()
            || !self.mobil.empty()
            || !self.empfang.is_empty()
        {
            return Err("Aktueller Entwurf enthält bereits Aufnahmen, Bauteile oder Belege. Für die Neuzuordnung einen leeren Entwurf verwenden.".into());
        }
        if quelle.items.is_empty() && quelle.parts.is_empty() && quelle.mobil.empty() {
            return Err("Entwurf enthält keine räumlichen Bauteile.".into());
        }
        let mut ids = BTreeSet::new();
        for i in &quelle.items {
            for id in std::iter::once(&i.id).chain(i.holes.iter().map(|o| &o.id)) {
                if id.trim().is_empty() || !ids.insert(id.as_str()) {
                    return Err(
                        "Früherer Entwurf enthält leere oder doppelte Objektkennungen.".into(),
                    );
                }
            }
        }
        self.parts = quelle.parts;
        for b in &mut self.parts {
            b.revision();
        }
        self.empfang = quelle.empfang;
        self.mobil = quelle.mobil;
        self.migration = Some(json!(alt));
        self.items = quelle.items;
        self.seq = self.seq.max(quelle.seq);
        self.fruehere_ziele = quelle.fruehere_ziele;
        self.zurueckgestellt.clear();
        self.request = None;
        self.follow.clear();
        self.proposal = Value::Null;
        for i in &mut self.items {
            i.old_base = Some(json!(alt));
            i.correcting = false;
            i.pending.clear();
            i.supplements.clear();
            if !i.target.is_empty() {
                self.fruehere_ziele
                    .insert(i.id.clone(), std::mem::take(&mut i.target));
            }
            i.proof = Default::default();
            i.witness.clear();
            i.changed();
            for o in &mut i.holes {
                if !o.target.is_empty() {
                    self.fruehere_ziele
                        .insert(o.id.clone(), std::mem::take(&mut o.target));
                }
                o.confirmed = false;
                o.evidence.clear();
                o.control = Default::default();
            }
        }
        Ok("Korrekturen und Sperren übernommen. Frühere Ziele dienen als Hinweis. Jede Fläche neu einpassen, zuordnen und kontrollieren.".into())
    }

    fn lokal(
        &mut self,
        a: &Ausgabe,
        w: &Wand,
        o: Option<&Ausschnitt>,
        wiederherstellen: bool,
        p: &Plan,
    ) -> Resultat<String> {
        if a.bezug != p.bezug
            || p.bezug.beispiel
            || !a.waende.contains(w)
            || self
                .request
                .as_ref()
                .is_some_and(|r| r["modelId"] != a.modell())
        {
            return Err("Modell oder Revision abweichend. Nur Vergleich möglich.".into());
        }
        let mut treffer = self.items.iter().enumerate().filter(|(_, i)| i.id == w.id);
        let (ix, i) = treffer.next().ok_or("Lokale Wand fehlt.")?;
        if treffer.next().is_some() || !passt(i, w) || belege(i) != w.belege {
            return Err("Zuordnung, Achsrichtung oder Messgrundlage geändert. Aktuelle Bearbeitung bleibt erhalten.".into());
        }
        if let Some(o) = o {
            if !w.holes.contains(o) || o.host != w.id || i.geom != w.geom {
                return Err("Wandstand der Öffnung weicht ab.".into());
            }
            let mut ids = i.holes.iter().enumerate().filter(|(_, h)| h.id == o.id);
            let (n, h) = ids.next().ok_or("Lokale Öffnung fehlt.")?;
            if ids.next().is_some() || h.target != o.target || h.kind != o.kind {
                return Err("Öffnung neu zugeordnet. Änderung bleibt erhalten.".into());
            }
            if wiederherstellen {
                if i.locked
                    || h.locked
                    || h.rect == o.rect
                    || self.zurueckgestellt.contains_key(&o.id)
                {
                    return Err("Öffnung unverändert, fixiert oder zurückgestellt.".into());
                }
                if i.holes
                    .iter()
                    .enumerate()
                    .any(|(j, andere)| j != n && rueckgabe::schnitt(andere.rect, o.rect))
                {
                    return Err("Diese Laibung würde eine später bearbeitete Öffnung überdecken. Maße zuerst klären.".into());
                }
                let mut neu = i.clone();
                neu.holes[n].rect = o.rect;
                neu.holes[n].confirmed = false;
                neu.changed();
                self.items[ix] = neu;
            } else {
                if h.rect != o.rect {
                    return Err(
                        "Öffnung nachträglich geändert. Die aktuelle Fassung bleibt erhalten."
                            .into(),
                    );
                }
                self.umschalten(
                    ix,
                    &o.id,
                    Some(format!("Lokal zurückgenommen aus Vorgang {}", a.op())),
                )?;
            }
        } else if wiederherstellen {
            if i.locked
                || i.geom == w.geom
                || i.holes.iter().any(|o| o.locked)
                || i.proof.opposite.is_some()
                || self.zurueckgestellt.values().any(|z| z.wand == i.id)
            {
                return Err("Wand unverändert, fixiert oder mit abhängigen Maßen. Gegenfläche und Teilmenge zuerst prüfen.".into());
            }
            if !gleiche_oeffnungen(i, w)
                || i.holes.iter().any(|o| {
                    o.rect[0] + o.rect[2] > w.geom[4] + 1e-8
                        || o.rect[1] + o.rect[3] > w.geom[5] + 1e-8
                })
            {
                return Err("Öffnungen wurden weiterbearbeitet. Wandmaße getrennt prüfen.".into());
            }
            let mut neu = i.clone();
            neu.geom = w.geom;
            neu.proof.alignment.clear();
            for h in &mut neu.holes {
                h.confirmed = false;
            }
            neu.changed();
            self.items[ix] = neu;
        } else {
            if i.geom != w.geom || !i.accepted || !gleich(&self.plan_teil(i)?, w) {
                return Err("Die aktuelle Wand oder ihre Öffnungen wurden weiterbearbeitet. Auswahl bleibt erhalten.".into());
            }
            self.items[ix].accepted = false;
        }
        self.selected = ix;
        self.proposal = Value::Null;
        Ok(if wiederherstellen {
            "Nur die gewählten Maße wurden lokal zurückgesetzt. Belege blieben erhalten. Lage, Maße und Auswahl neu prüfen."
        } else {
            "Lokale Auswahl zurückgenommen. Die ausgegebene Datei und PLAN bleiben unverändert."
        }.into())
    }
}

fn passt(i: &Item, w: &Wand) -> bool {
    i.id == w.id
        && i.target == w.target
        && i.kind == "Wand"
        && i.level == w.level
        && i.run == w.run
        && i.proof.reversed == w.reversed
        && i.old_base.is_none()
        && !i.correcting
        && i.pending.is_empty()
}

fn gleich(i: &Item, w: &Wand) -> bool {
    passt(i, w) && i.geom == w.geom && gleiche_oeffnungen(i, w)
}

fn gleiche_oeffnungen(i: &Item, w: &Wand) -> bool {
    i.holes.len() == w.holes.len()
        && w.holes.iter().all(|o| {
            i.holes.iter().any(|h| {
                h.id == o.id && h.kind == o.kind && h.target == o.target && h.rect == o.rect
            })
        })
}

impl Zurueckgestellt {
    pub fn gehoert_zu(&self, id: &str) -> bool {
        self.wand == id
    }
}

pub(super) fn sitzung(p: &Plan) -> Id {
    Id::new((
        "survey-rueckgabe",
        &p.bezug.projekt_id,
        &p.bezug.digest,
        &p.path,
    ))
}

#[derive(Clone, Default)]
struct Verlauf {
    liste: Option<Resultat<Arc<Vec<Eintrag>>>>,
    datei: Option<(Arc<Ausgabe>, PathBuf)>,
    meldung: Option<Resultat<String>>,
    #[cfg(not(windows))]
    pfad: String,
}

#[derive(Clone, Default)]
struct Vorschau {
    stand: String,
    pruefung: Option<Pruefung>,
    meldung: Option<Resultat<String>>,
    #[cfg(not(windows))]
    pfad: String,
}

fn meldung(ui: &mut Ui, res: &Option<Resultat<String>>) {
    match res {
        Some(Ok(s)) => {
            ui.label(s.as_str());
        }
        Some(Err(e)) => {
            ui.colored_label(crate::design::WARNUNG, e.as_str());
        }
        None => (),
    }
}

fn ziel(s: &str) -> &str {
    if s.is_empty() {
        crate::sprache::t("neu")
    } else {
        s
    }
}

/// Nur ein Hinweis aus dem geöffneten Stand. Eine geometrische Übereinstimmung
/// ist weder ein Empfangsbeleg noch die Erlaubnis zur automatischen Zuordnung.
fn planstand(ui: &mut Ui, w: &Wand, p: &Plan) {
    let ebene = if let Some(key) = &w.storey {
        p.hoehen
            .geschosse
            .iter()
            .position(|g| g.storey.as_ref() == Some(key))
    } else {
        p.ebene(&w.level)
            .and_then(|_| p.ebenen.iter().position(|n| n == &w.level))
    };
    let Some(ix) = ebene else {
        ui.colored_label(
            crate::design::WARNUNG,
            crate::sprache::t("Bisheriges Geschoss nicht eindeutig im aktuellen Stand."),
        );
        return;
    };
    ui.label(crate::sprache::satz!(
        "Geöffneter PLAN-Stand · {}",
        p.ebenentext(ix)
    ));
    let a = Achse::aufmass(w.geom);
    let matches = p
        .teile
        .iter()
        .filter(|t| {
            t.art == "Wand"
                && t.geschoss == ix
                && if w.target.is_empty() {
                    a.gleich(Achse::plan(t))
                } else {
                    t.token == w.target
                }
        })
        .collect::<Vec<_>>();
    let [wand] = matches.as_slice() else {
        ui.label(match matches.len() {
            0 if w.target.is_empty() => {
                crate::sprache::t("Kein eindeutiger Achstreffer. Übernahme in PLAN offen.")
            }
            0 => crate::sprache::t("Früheres Ziel fehlt im Geschoss."),
            _ => crate::sprache::t("Mehrere passende Wände. Zuordnung offen."),
        });
        return;
    };
    if p.formen.contains_key(&wand.token) {
        ui.label(crate::sprache::satz!(
            "{} · Profilwand separat vergleichen.",
            wand.token
        ));
        return;
    }
    let b = Achse::plan(wand);
    let gegen = (b.b[0] - b.a[0]) * (a.b[0] - a.a[0]) + (b.b[1] - b.a[1]) * (a.b[1] - a.a[1]) <= 0.;
    let da = (b.a[0] - a.a[0]).hypot(b.a[1] - a.a[1]);
    let db = (b.b[0] - a.b[0]).hypot(b.b[1] - a.b[1]);
    ui.label(crate::sprache::satz!("{} {} · PLAN minus Ausgabe · Weg A {:.2} · B {:.2} · Δ Länge {:+.2} · Höhe {:+.2} · Dicke {:+.2} mm",
        crate::sprache::t(if w.target.is_empty() {"Achstreffer, Bezug offen"} else {"PLAN-Ziel"}),
        wand.token,da*1000.,db*1000.,(wand.laenge()-w.geom[4])*1000.,
        (wand.hoehe-w.geom[5])*1000.,(wand.dicke-w.geom[6])*1000.));
    if gegen {
        ui.colored_label(
            crate::design::WARNUNG,
            crate::sprache::t(
                "Achsrichtung geändert. Stationen erst nach manuellem Abgleich vergleichen.",
            ),
        );
        return;
    }
    for o in &w.holes {
        let angebote = review::children(p, &wand.token)
            .filter(|t| t.art == o.kind)
            .filter_map(|t| {
                let r = rueckgabe::bestand(wand, t, p).ok()?;
                let passt = if o.target.is_empty() {
                    (0..4).all(|n| (o.rect[n] - r[n]).abs() < 0.001)
                } else {
                    t.token == o.target
                };
                passt.then_some((t, r))
            })
            .collect::<Vec<_>>();
        if let [(t, r)] = angebote.as_slice() {
            ui.label(format!(
                "{} · {} {} · {}",
                o.id,
                crate::sprache::t(if o.target.is_empty() {
                    "Maßtreffer, Bezug offen"
                } else {
                    "Ziel"
                }),
                t.token,
                rueckgabe::differenz_fuer(o.rect, *r, crate::sprache::aktiv())
            ));
        } else {
            ui.label(crate::sprache::satz!(
                "{} · Ziel fehlt, ist mehrdeutig oder Maße sind offen.",
                o.id
            ));
        }
    }
}

impl Survey {
    fn vergleichen(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        a: &Ausgabe,
        pfad: Option<&std::path::Path>,
    ) -> Option<Resultat<String>> {
        let gelesen = pfad.is_some();
        let mut aktion = None;
        ui.label(crate::sprache::satz!(
            "Modell {} · {} · Vorgang {}",
            a.modell(),
            a.bezug.revision,
            a.op()
        ));
        ui.add(Label::new(crate::sprache::satz!("Prüfwert {}", a.inhalt)).wrap());
        let selber_stand = a.bezug == p.bezug
            && self
                .request
                .as_ref()
                .is_none_or(|q| q["modelId"] == a.modell());
        if !selber_stand {
            ui.colored_label(crate::design::WARNUNG,crate::sprache::t("Anderer Modell- oder Revisionsstand. Nur Vergleich. Vor einer Korrektur neu einpassen und ausdrücklich zuordnen."));
        } else if !gelesen {
            ui.label(crate::sprache::t(
                "Für eine lokale Rücknahme die ausgegebene Datei erneut lesen.",
            ));
        }
        for w in &a.waende {
            ui.push_id(&w.id,|ui|{
                ui.strong(format!("{} · {} → {}",w.level,w.id,ziel(&w.target)));
                ui.label(rueckgabe::wandtext_fuer(w.geom,crate::sprache::aktiv()));
                planstand(ui,w,p);
                let lokal = self.items.iter().position(|i| i.id == w.id);
                let i = lokal.map(|ix| &self.items[ix]);
                let darf = gelesen && selber_stand && i.is_some_and(|i| passt(i,w) && belege(i)==w.belege);
                if let Some(i) = i {
                    if i.geom != w.geom || i.target != w.target || w.level != i.level {
                        ui.label(crate::sprache::satz!("Lokal · {} → {} · {}",i.level,ziel(&i.target),rueckgabe::wandtext_fuer(i.geom,crate::sprache::aktiv())));
                    }
                    if !passt(i,w) || gelesen && selber_stand && !darf {
                        ui.label(crate::sprache::t("Messlauf, Bezug oder offene Nacharbeit weichen ab. Aktuelle Bearbeitung bleibt erhalten."));
                    }
                    if ui.button(crate::sprache::t("Im Aufmaß anzeigen")).clicked() { self.selected=lokal.unwrap(); }
                    if darf && i.geom != w.geom && ui.button(crate::sprache::t("Nur Wandmaße lokal zurücksetzen")).clicked() {
                        aktion=Some((w,None,true));
                    }
                    if darf && i.accepted && i.geom == w.geom && ui.button(crate::sprache::t("Wand aus der lokalen Auswahl nehmen")).clicked() {
                        aktion=Some((w,None,false));
                    }
                } else { ui.label(crate::sprache::t("Wand nicht im geöffneten Aufmaß.")); }
                for o in &w.holes {
                    ui.push_id(&o.id,|ui|{
                        ui.label(format!("{} {} → {} · {}",crate::sprache::t(&o.kind),o.id,ziel(&o.target),rueckgabe::masse_fuer(o.rect,crate::sprache::aktiv())));
                        let Some(h) = i.and_then(|i|i.holes.iter().find(|h|h.id==o.id)) else {
                            ui.label(crate::sprache::t("Lokal nicht vorhanden. Keine automatische Wiederanlage."));
                            return;
                        };
                        if h.rect != o.rect || h.target != o.target || h.kind != o.kind {
                            ui.label(crate::sprache::satz!("Lokal · {} → {} · {}",crate::sprache::t(&h.kind),ziel(&h.target),rueckgabe::differenz_fuer(o.rect,h.rect,crate::sprache::aktiv())));
                        }
                        if !darf || i.is_none_or(|i|i.geom!=w.geom) || h.target != o.target || h.kind != o.kind {return;}
                        if self.zurueckgestellt.contains_key(&h.id) {
                            ui.label(crate::sprache::t("Für PLAN zurückgestellt. Am Bauteil wieder einbeziehen."));
                        } else if h.rect != o.rect {
                            if ui.button(crate::sprache::t("Nur diese Laibung lokal zurücksetzen")).clicked() { aktion=Some((w,Some(o),true)); }
                        } else if ui.button(crate::sprache::t("Nur diese Öffnung lokal zurücknehmen")).clicked() {
                            aktion=Some((w,Some(o),false));
                        }
                    });
                }
                if let Some(i)=i {
                    for h in &i.holes {
                        if !w.holes.iter().any(|o|o.id==h.id) {
                            ui.label(crate::sprache::satz!("Lokal zusätzlich · {} {} · {}",crate::sprache::t(&h.kind),h.id,rueckgabe::masse_fuer(h.rect,crate::sprache::aktiv())));
                        }
                    }
                }
            });
        }
        aktion.map(|(w, o, reset)| {
            current(p)?;
            let (erneut, _) = protokoll::erneut_lesen(
                &protokoll::ort()?,
                &p.bezug.projekt_id,
                pfad.ok_or("Datei erneut wählen.")?,
            )?;
            if erneut != *a {
                return Err("Die Ausgabedatei wurde geändert. Erneut öffnen.".into());
            }
            self.lokal(a, w, o, reset, p)
        })
    }

    pub(crate) fn plan_verlauf(&mut self, ui: &mut Ui, p: &Plan) {
        let key = sitzung(p).with("verlauf");
        let ausgewählt = ui
            .data_mut(|d| d.get_temp::<Verlauf>(key))
            .and_then(|v| v.datei.map(|(_, path)| path));
        self.beleg_dialog(ui, p, key.with("beleg"), ausgewählt.as_deref());
        ui.collapsing(crate::sprache::t("PLAN · Exportverlauf und lokale Rücknahme"),|ui|{
            ui.label(crate::sprache::t("Belege zeigen den gemeldeten Stand. Eine Freigabe ist damit nicht verbunden. Eine Änderung in PLAN lässt sich nur dort über den Journalvorgang zurücknehmen."));
            let mut state = ui.data_mut(|d| d.get_temp::<Verlauf>(key)).unwrap_or_default();
            let projekt = &p.bezug.projekt_id;
            if ui.button(crate::sprache::t("Verlauf und Quellstand neu lesen")).clicked() || state.liste.is_none() {
                state.datei = None;
                state.meldung = None;
                state.liste = Some(current(p).and_then(|_|protokoll::laden(&protokoll::ort()?,projekt)).map(Arc::new));
            }
            if let Some(Err(e)) = &state.liste { ui.colored_label(crate::design::WARNUNG,e.as_str()); }
            #[cfg(not(windows))]
            field(ui,crate::sprache::t("Pfad zur Rückgabe (optional)"),&mut state.pfad);
            if ui.button(crate::sprache::t("PLAN-Entwurf erneut lesen …")).clicked() {
                #[cfg(windows)]
                let datei = rfd::FileDialog::new().add_filter(crate::sprache::t("PLAN-Entwurf"),&["json"]).pick_file();
                #[cfg(not(windows))]
                let datei = if state.pfad.trim().is_empty() {
                    rfd::FileDialog::new().add_filter(crate::sprache::t("PLAN-Entwurf"), &["json"]).pick_file()
                } else {Some(PathBuf::from(state.pfad.trim()))};
                if let Some(path)=datei {
                    state.datei=None;
                    state.meldung=Some(current(p).and_then(|_|{
                        let (a,mit_bericht) = protokoll::erneut_lesen(&protokoll::ort()?,projekt,&path)?;
                        let aktiv = self.request.as_ref()==Some(&a.auftrag) && bind(p).is_ok_and(|v|v==a.auftrag);
                        state.datei=Some((Arc::new(a),path));
                        Ok(format!("{} · {}",if mit_bericht {"Datei und Bericht stimmen mit dem lokalen Verlauf überein"} else {"Lokaler Vorgangsprüfwert stimmt. Bericht ohne historischen Prüfwert"},
                            if aktiv {"Auftrag aktuell und verknüpft."} else {"Auftrag aktuell nicht bestätigt. Nur lokaler Vergleich."}))
                    }));
                }
            }
            if let Some((a,path)) = &state.datei {
                self.empfang_ui(ui,p,a);
                ui.label(crate::sprache::t("Lokales Zurücksetzen übernimmt nur die angezeigten Maße. Prüfungen danach erneuern. Mit Strg+Z lässt sich der lokale Schritt rückgängig machen."));
                if let Some(res) = ui.push_id(("gelesen",&a.inhalt),|ui|self.vergleichen(ui,p,a,Some(path))).inner {
                    state.meldung=Some(res);
                }
            }
            meldung(ui,&state.meldung);
            if let Some(Ok(liste)) = &state.liste {
                if liste.is_empty() {ui.label(crate::sprache::t("Keine protokollierten Entwürfe zu diesem Projekt. Ältere Dateien einzeln öffnen."));}
                for e in liste.iter() {
                    let a = &e.ausgabe;
                    let anzahl=if a.waende.len()==1 {"1 Wand".into()} else {format!("{} Wände",a.waende.len())};
                    ui.collapsing(format!("{} · {} · {} · {anzahl}",e.zeitpunkt(),a.bezug.revision,a.op()),|ui|{
                        if !e.grund.is_empty() {
                            ui.label(crate::sprache::satz!("Erneute Ausgabe · {}\n{}",e.grund,e.vorgaenger.join("\n")));
                        }
                        self.empfang_ui(ui,p,a);
                        let _ = self.vergleichen(ui,p,a,None);
                    });
                }
            }
            ui.data_mut(|d|d.insert_temp(key,state));
        });
    }
}

impl Survey {
    fn vorschau_stand(&self) -> String {
        let auswahl = self.items.iter().filter(|i| i.accepted).collect::<Vec<_>>();
        sha(&(
            &self.request,
            &self.migration,
            &self.zurueckgestellt,
            &self.aufmassquellen,
            auswahl,
        ))
    }

    pub(super) fn vorbereiten(&self, p: &Plan) -> Resultat<Pruefung> {
        let data = self.package(p, false)?;
        let projekt = &p.bezug.projekt_id;
        let a = Ausgabe::aus_paket(&data, projekt)?;
        let root = protokoll::ort()?;
        protokoll::vorbereiten(&root, &a, &protokoll::laden(&root, projekt)?)
    }

    pub(super) fn plan_speichern(
        &self,
        p: &Plan,
        verzeichnis: &std::path::Path,
        pruefung: &Pruefung,
    ) -> Resultat<String> {
        let data = self.package(p, false)?;
        let req = &data["request"];
        let aenderungen = self.plan_pruefung(p, req, &Focus::resolve(p, req)?)?;
        let mut teil = Survey::default();
        for i in self.items.iter().filter(|i| i.accepted) {
            for key in std::iter::once(&i.run).chain(i.supplements.keys()) {
                if !teil.runs.contains_key(key) {
                    teil.runs.insert(
                        key.clone(),
                        self.runs.get(key).ok_or("Messlauf fehlt.")?.clone(),
                    );
                }
            }
            teil.items.push(self.plan_teil(i)?);
        }
        let bericht = format!(
            "{}\nÄnderungen gegenüber PLAN · Entwurf minus Bestand\n{}",
            messung::text_mit_belegen(&teil, p, &self.mobil),
            aenderungen
        );
        protokoll::schreiben(
            &protokoll::ort()?,
            verzeichnis,
            &p.bezug.projekt_id,
            &data,
            pruefung,
            bericht,
            || {
                if bind(p)? != *req {
                    return Err("Aktiver Auftrag geändert. Erneut verknüpfen.".into());
                }
                for i in self.items.iter().filter(|i| i.accepted) {
                    bruecke::nachweis_pruefen(self, i)?;
                }
                Ok(())
            },
        )
    }

    pub(super) fn plan_ausgabe(&self, ui: &mut Ui, p: &Plan, focus: Option<&Focus>) {
        ui.separator();
        ui.strong(crate::sprache::t("Rückgabe an PLAN"));
        let key = sitzung(p).with("pruefung");
        let mut state = ui
            .data_mut(|d| d.get_temp::<Vorschau>(key))
            .unwrap_or_default();
        let zahl = self.items.iter().filter(|i| i.accepted).count();
        if focus.is_none() || zahl == 0 {
            ui.label(if focus.is_none() {
                crate::sprache::t("Für die Rückgabe einen aktuellen PLAN-Auftrag verknüpfen.")
            } else {
                crate::sprache::t("Geprüfte Wände für die Übergabe auswählen.")
            });
            ui.data_mut(|d| d.remove::<Vorschau>(key));
            return;
        }
        if !state.stand.is_empty() && self.vorschau_stand() != state.stand {
            state.stand.clear();
            state.pruefung = None;
            state.meldung = None;
        }
        if ui
            .button(crate::sprache::t(
                "Auswahl, Quellen und PLAN-Auftrag prüfen",
            ))
            .clicked()
        {
            state.stand = self.vorschau_stand();
            state.pruefung = None;
            state.meldung = Some(self.vorbereiten(p).map(|v| {
                let info = if v.bekannt {
                    "Vorgang bereits belegt. Nur identischer Inhalt ist möglich."
                } else {
                    "Auswahl geprüft. Die CAD- und Bindungsprüfung erfolgt in PLAN."
                };
                state.pruefung = Some(v);
                info.to_owned()
            }));
        }
        let mut ergebnis = None;
        if let Some(v) = &mut state.pruefung {
            let anzahl = if zahl == 1 {
                "1 Wand".into()
            } else {
                format!("{zahl} Wände")
            };
            ui.label(crate::sprache::satz!(
                "{} · {anzahl} · Entwurf, Übernahme offen",
                p.bezug.revision
            ));
            if let Some(req) = &self.request {
                ui.label(crate::sprache::satz!(
                    "Modell {} · Vorgang {}",
                    req["modelId"],
                    req["operationId"]
                ));
            }
            for i in self.items.iter().filter(|i| i.accepted) {
                if let Ok(teil) = self.plan_teil(i) {
                    rueckgabe::vergleich_anzeigen(ui, &teil, p);
                    for o in &i.holes {
                        if self.zurueckgestellt.contains_key(&o.id) {
                            ui.colored_label(
                                crate::design::WARNUNG,
                                crate::sprache::satz!(
                                    "{} · lokal zurückgestellt, nicht Teil der Rückgabe.",
                                    o.id
                                ),
                            );
                        }
                    }
                }
            }
            if !v.vorgaenger.is_empty() {
                ui.colored_label(crate::design::WARNUNG,crate::sprache::t("Frühere Entwürfe betreffen dieselben Objekte. Vor einer weiteren Ausgabe in PLAN prüfen, ob sie übernommen wurden. Bei Übernahme den gespeicherten Stand öffnen und die Ziele zuordnen."));
                for s in &v.vorgaenger {
                    ui.label(s.as_str());
                }
                ui.label(crate::sprache::t(
                    "Warum ist die erneute Ausgabe erforderlich?",
                ));
                ui.add(
                    TextEdit::singleline(&mut v.grund)
                        .char_limit(600)
                        .hint_text(crate::sprache::t("Abgleich und Korrekturgrund")),
                );
            }
            #[cfg(not(windows))]
            field(
                ui,
                crate::sprache::t("Ausgabeordner (optional)"),
                &mut state.pfad,
            );
            if ui
                .add_enabled(
                    v.bereit(),
                    Button::new(if v.bekannt {
                        crate::sprache::t("Identischen Entwurf erneut speichern …")
                    } else {
                        crate::sprache::t("PLAN-Entwurf speichern …")
                    }),
                )
                .clicked()
            {
                #[cfg(windows)]
                let dir = rfd::FileDialog::new().pick_folder();
                #[cfg(not(windows))]
                let dir = if state.pfad.trim().is_empty() {
                    rfd::FileDialog::new().pick_folder()
                } else {
                    Some(PathBuf::from(state.pfad.trim()))
                };
                if let Some(dir) = dir {
                    ergebnis = Some(self.plan_speichern(p, &dir, v));
                } else {
                    state.meldung = Some(Ok("Abgebrochen. Keine Ausgabe.".into()));
                }
            }
            if ui.button(crate::sprache::t("Vorschau schließen")).clicked()
                || ui.input(|i| i.key_pressed(Key::Escape))
            {
                state.pruefung = None;
                state.meldung = None;
            }
        }
        if let Some(res) = ergebnis {
            state.meldung = Some(res);
            state.pruefung = None;
            ui.data_mut(|d| d.remove::<Verlauf>(sitzung(p).with("verlauf")));
        }
        meldung(ui, &state.meldung);
        ui.data_mut(|d| d.insert_temp(key, state));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn einzelne_oeffnung_schuetzt_nacharbeit_und_revisionsbezug() {
        let mut p = Plan::beispiel();
        p.bezug.beispiel = false;
        p.bezug.projekt_id = "Synthetischer Vergleich".into();
        let mut i = Item {
            id: "W".into(),
            kind: "Wand".into(),
            level: "EG".into(),
            target: "plan-w".into(),
            run: "a".repeat(64),
            geom: [0., 0., 0., 0., 6., 3., 0.2],
            accepted: true,
            checked: true,
            ..Default::default()
        };
        for (id, x) in [("A", 1.), ("B", 4.)] {
            i.holes.push(Hole {
                id: id.into(),
                kind: "Fenster".into(),
                target: format!("plan-{id}"),
                rect: [x, 0.9, 1., 1.4],
                confirmed: true,
                evidence: format!("Beleg {id}"),
                ..Default::default()
            });
        }
        let w = Wand {
            id: i.id.clone(),
            level: i.level.clone(),
            target: i.target.clone(),
            geom: i.geom,
            run: i.run.clone(),
            storey: None,
            reversed: false,
            belege: belege(&i),
            holes: i
                .holes
                .iter()
                .map(|h| Ausschnitt {
                    id: h.id.clone(),
                    target: h.target.clone(),
                    host: i.id.clone(),
                    kind: h.kind.clone(),
                    rect: h.rect,
                    confirmed: true,
                })
                .collect(),
        };
        let a = Ausgabe {
            auftrag: json!({"operationId":"synthetisch","modelId":"M"}),
            bezug: p.bezug.clone(),
            waende: vec![w.clone()],
            inhalt: "Test".into(),
        };
        let mut s = Survey {
            items: vec![i],
            request: Some(a.auftrag.clone()),
            ..Default::default()
        };
        s.items[0].holes[1].rect[2] = 1.2;
        s.items[0].holes[1].locked = true;
        let nacharbeit = s.items[0].holes[1].clone();
        assert!(s.lokal(&a, &w, None, false, &p).is_err());
        let o = Some(&w.holes[0]);
        s.lokal(&a, &w, o, false, &p).unwrap();
        let mut s: Survey = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(
            s.plan_teil(&s.items[0]).unwrap().holes,
            vec![nacharbeit.clone()]
        );
        assert_eq!(s.items[0].holes.len(), 2);
        s.items[0].holes[0].rect[0] += 0.1;
        assert!(s.plan_teil(&s.items[0]).is_err());
        s.umschalten(0, "A", None).unwrap();
        s.items[0].holes[0].locked = true;
        assert!(s.lokal(&a, &w, o, true, &p).is_err());
        s.items[0].holes[0].locked = false;
        s.lokal(&a, &w, o, true, &p).unwrap();
        assert_eq!(s.items[0].holes[0].rect, w.holes[0].rect);
        assert_eq!(s.items[0].holes[1], nacharbeit);
        assert!(!s.items[0].holes[0].confirmed && !s.items[0].checked && !s.items[0].accepted);
        let mut neu = Survey::default();
        p.bezug.revision = "anderer Stand".into();
        assert!(s.lokal(&a, &w, o, false, &p).is_err());
        neu.revision(a.bezug, s).unwrap();
        assert_eq!(neu.fruehere_ziele["W"], "plan-w");
        assert_eq!(neu.fruehere_ziele["B"], "plan-B");
        assert!(neu.request.is_none() && neu.items[0].target.is_empty());
        assert!(neu.items[0].holes[1].locked && neu.items[0].holes[1].target.is_empty());
        assert!(neu.items[0].valid(&p, false).is_err());
    }
}
