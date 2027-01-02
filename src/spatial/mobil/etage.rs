//! Ein messbarer Abschnitt pro mobilem Ort. Aus der Hierarchie folgen weder
//! Abstände noch Kameralagen. Der Raumwechsel behält die eigenen Passpunkte.
mod liste;
use super::*;
use crate::{
    aufnahme::Kind,
    design::WARNUNG,
    sprache::{meldung, satz, t},
};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Eingabe {
    projekt: String,
    ort: String,
    ebene: String,
    einheit: String,
    bestand: String,
}
impl Eingabe {
    fn id(&self) -> String {
        format!("{}/{}", self.projekt, self.ort)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Notizen {
    bezug: String,
    abschnitt: String,
    herkunft: String,
    zeuge: String,
    passpunkte: Vec<RefPoint>,
    strecken: Vec<messung::Distance>,
    grenze: f64,
    aufloesung: f64,
    ausschnitt: Option<[[f64; 3]; 2]>,
    ergebnis: Fit,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Inhalt {
    eingabe: Eingabe,
    aufnahme: Capture,
    fehler: Option<String>,
    notizen: Option<Notizen>,
}
#[derive(Clone, Debug, PartialEq)]
pub(in crate::spatial) struct Abschnitt(Arc<Inhalt>);
impl Serialize for Abschnitt {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}
impl<'de> Deserialize<'de> for Abschnitt {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Inhalt::deserialize(d).map(|v| Self(Arc::new(v)))
    }
}

#[derive(Default)]
pub(super) struct Auswahl {
    // Die Zustimmung ist auf genau diese Auswahl im aktuellen Dialog beschränkt.
    pub(super) zeigen: bool,
    pub(super) pause: Option<Arc<AtomicBool>>,
    pub(super) kontext: String,
    ebene: String,
    einheit: String,
    bestaetigt: String,
}
#[derive(Clone)]
pub(super) struct Ort {
    eingabe: Eingabe,
    name: String,
    anzahl: usize,
    einheit_noetig: bool,
}
impl Ort {
    fn stand<'a>(&self, s: &'a Survey) -> Option<&'a Inhalt> {
        s.etagen
            .get(&self.eingabe.id())
            .map(|r| &*r.0)
            .filter(|r| r.eingabe == self.eingabe)
    }
    fn offen(&self, s: &Survey) -> bool {
        self.anzahl > 0 && self.stand(s).is_none_or(|r| r.fehler.is_some())
    }
    fn rechnen(&self, m: &Mobil, pr: &Progress) -> Resultat<Capture> {
        pr.check()?;
        let mut ort = m.clone();
        ort.room = self.eingabe.ort.clone();
        let paths = ort.paths()?;
        if paths.len() != self.anzahl || paths.is_empty() || ort.project != self.eingabe.projekt {
            return Err("Aufnahmeauswahl geändert. Übernahme erneut starten.".into());
        }
        // Ein Scan mit offener Einheit wird nie als Meter interpretiert.
        if self.einheit_noetig && !matches!(self.eingabe.einheit.as_str(), "m" | "mm") {
            return Err("Einheit der Scans wählen.".into());
        }
        let job = json!({"action":"capture","paths":paths,"unit":self.eingabe.einheit,"planes":false,"window":[0.,0.]});
        let mut c: Capture = serde_json::from_value(worker(job)?).map_err(|e| e.to_string())?;
        pr.check()?;
        ort.attach(&mut c.files, &paths)?;
        if c.files.len() != self.anzahl
            || !c
                .files
                .iter()
                .all(|f| f["mobile"]["project"] == ort.project && f["mobile"]["room"] == ort.room)
        {
            return Err("Mobile Quelle verändert. Original erneut einlesen.".into());
        }
        Ok(c)
    }
    fn hinweis(&self, s: &Survey, p: &Plan) -> String {
        if self.anzahl == 0 {
            return t("Aufnahme fehlt. Raum und Ecken erfassen.").into();
        }
        let Some(r) = self.stand(s) else {
            return if s.etagen.contains_key(&self.eingabe.id()) {
                t("Quellen oder Zuordnung geändert. Neu berechnen.").into()
            } else {
                t("Noch nicht berechnet").into()
            };
        };
        if let Some(e) = &r.fehler {
            return meldung(e);
        }
        let aktiv = raum_aktiv(s, r);
        let fit = if aktiv {
            Some(&s.fit)
        } else {
            r.notizen
                .as_ref()
                .filter(|n| n.bezug == p.bezug.digest)
                .map(|n| &n.ergebnis)
        };
        let belegt = fit.filter(|f| {
            f.passed
                && !f.registration.is_empty()
                && s.mobil
                    .check_lines(
                        &f.registration,
                        if aktiv {
                            s.limit
                        } else {
                            r.notizen.as_ref().map_or(0., |n| n.grenze)
                        },
                    )
                    .is_ok()
        });
        let n = r.aufnahme.groups.len();
        let mut status = if n == 0 {
            t("Keine räumliche Lösung. Bildhinweise prüfen und neu aufnehmen.").into()
        } else if let Some(f) = belegt {
            let angelegt = self.elemente(s).collect::<Vec<_>>();
            let luecken = angelegt
                .iter()
                .map(|(i, _)| i.proof.unresolved.len())
                .sum::<usize>()
                + f.items
                    .iter()
                    .flat_map(|i| i.quality["unresolved"].as_array().into_iter().flatten())
                    .count();
            satz!(
                "{} Vorschläge · {} Bauteile · {} offene Kantenbereiche",
                f.items.len(),
                angelegt.len(),
                luecken
            )
        } else if fit.is_some_and(|f| !f.registration.is_empty()) {
            t("Kontrollen und Einpassung prüfen.").into()
        } else {
            satz!("{n} Gruppen · Passpunkte und unabhängige Kontrollen fehlen noch")
        };
        if let Some(b) = bildhinweis::liste(&r.aufnahme.files).next() {
            status.push_str(" · ");
            status.push_str(&b.text(crate::sprache::aktiv()));
        }
        status
    }
}
fn raum_aktiv(s: &Survey, r: &Inhalt) -> bool {
    s.level == r.eingabe.ebene
        && s.consent
        && s.follow.is_empty()
        && !s.planes
        && !s.same_lens
        && s.kamera.is_none()
        && s.window == [0., 0.]
        && s.unit == r.eingabe.einheit
        && !s.capture.files.is_empty()
        && room(&s.capture.files) == Some((r.eingabe.projekt.as_str(), r.eingabe.ort.as_str()))
        && s.capture == r.aufnahme
}

fn geschoss<'a>(s: &'a Study, id: &str) -> Option<&'a crate::aufnahme::Place> {
    let mut a = s.data.areas.iter().find(|a| a.id == id)?;
    for _ in 0..=12 {
        if a.kind == Kind::Level {
            return Some(a);
        }
        let parent = a.parent.as_ref()?;
        a = s.data.areas.iter().find(|p| &p.id == parent)?;
    }
    None
}
impl Mobil {
    fn orte(&self, ebene: &str, einheit: &str) -> Vec<Ort> {
        let Some(s) = self.active() else {
            return vec![];
        };
        let Some(g) = geschoss(s, &self.room) else {
            return vec![];
        };
        let mut fotos: BTreeMap<&str, Vec<_>> = BTreeMap::new();
        for f in s.data.captures.iter().filter(|f| supported(&f.ext)) {
            fotos.entry(f.area.as_str()).or_default().push(f);
        }
        let mut liste = Vec::new();
        for a in &s.data.areas {
            if geschoss(s, &a.id).is_none_or(|v| v.id != g.id) {
                continue;
            }
            let mut dateien = fotos.remove(a.id.as_str()).unwrap_or_default();
            if dateien.is_empty() && a.kind != Kind::Room {
                continue;
            }
            dateien.sort_by_key(|f| &f.id);
            let name = s.data.place(&a.id);
            let einheit_noetig = dateien
                .iter()
                .any(|f| matches!(f.ext.as_str(), "xyz" | "las" | "laz" | "ply"));
            let daten = dateien
                .iter()
                .map(|f| (&f.id, &f.ext, f.side, s.hashes.get(&f.id)))
                .collect::<Vec<_>>();
            let bestand = sha(&("etage/1", &g.id, &name, daten));
            let eingabe = Eingabe {
                projekt: self.project.clone(),
                ort: a.id.clone(),
                ebene: ebene.into(),
                einheit: if einheit_noetig {
                    einheit.into()
                } else {
                    String::new()
                },
                bestand,
            };
            liste.push(Ort {
                eingabe,
                name,
                anzahl: dateien.len(),
                einheit_noetig,
            });
        }
        liste
    }
}

fn auswerten(
    m: Mobil,
    orte: Vec<Ort>,
    pause: Arc<AtomicBool>,
    pr: &Progress,
) -> Resultat<Vec<Abschnitt>> {
    pr.start(orte.len() as u64);
    let mut result = Vec::new();
    for ort in orte {
        pr.check()?;
        let (aufnahme, fehler) = match ort.rechnen(&m, pr) {
            Ok(aufnahme) => (aufnahme, None),
            Err(e) => (Capture::default(), Some(e)),
        };
        pr.check()?;
        result.push(Abschnitt(Arc::new(Inhalt {
            eingabe: ort.eingabe,
            aufnahme,
            fehler,
            notizen: None,
        })));
        pr.add(1);
        if pause.load(Ordering::Relaxed) {
            break;
        }
    }
    Ok(result)
}
impl Survey {
    fn parkplatz(&mut self, p: &Plan) {
        let Some((project, room)) = room(&self.capture.files) else {
            return;
        };
        let key = format!("{project}/{room}");
        let Some(r) = self.etagen.get(&key) else {
            return;
        };
        if !raum_aktiv(self, &r.0) {
            return;
        }
        let notiz = Notizen {
            bezug: p.bezug.digest.clone(),
            abschnitt: self.area.clone(),
            herkunft: self.origin.clone(),
            zeuge: self.witness.clone(),
            passpunkte: self.refs.clone(),
            strecken: self.distances.clone(),
            grenze: self.limit,
            aufloesung: self.resolution,
            ausschnitt: self.crop.then_some(self.bounds),
            ergebnis: self.fit.clone(),
        };
        if let Some(teil) = self.etagen.get_mut(&key) {
            Arc::make_mut(&mut teil.0).notizen = Some(notiz);
        }
    }

    fn fortsetzen(f: &mut Fach, p: &Plan, ort: &Ort) -> Resultat<String> {
        let mut mobil = f.survey.mobil.clone();
        let data = ort.stand(&f.survey).ok_or("Abschnitt zuerst berechnen.")?;
        if let Some(e) = &data.fehler {
            return Err(e.clone());
        }
        if raum_aktiv(&f.survey, data) {
            return Ok("Dieser Abschnitt ist bereits geöffnet.".into());
        }
        if !f.survey.follow.is_empty() || f.survey.items.iter().any(|i| i.correcting) {
            return Err("Laufende Nachaufnahme zuerst abschließen oder abbrechen.".into());
        }
        let eingabe = data.eingabe.clone();
        if !p.ebenen.contains(&eingabe.ebene) || mobil.project != eingabe.projekt {
            return Err("Geschossbezug prüfen.".into());
        }
        mobil.room = eingabe.ort.clone();
        let study = mobil.active().ok_or("Ort fehlt.")?;
        let revision = study.data.revision;
        if !mobil
            .orte(&eingabe.ebene, &eingabe.einheit)
            .iter()
            .any(|v| v.eingabe == eingabe)
        {
            return Err("Quellen oder Zuordnung geändert. Neu berechnen.".into());
        }
        let mut paths = mobil.paths()?;
        paths.sort();
        paths.dedup();
        let daten = f.survey.etagen[&eingabe.id()].0.clone();
        mobil.verify_files(&daten.aufnahme.files)?;
        if paths.len() != daten.aufnahme.files.len()
            || !daten.aufnahme.files.iter().all(|v| {
                v["mobile"]["project"] == mobil.project && v["mobile"]["room"] == mobil.room
            })
        {
            return Err("Quellen oder Zuordnung geändert. Neu berechnen.".into());
        }
        f.survey.parkplatz(p);
        f.sichten(paths.iter().map(PathBuf::as_path));
        let s = &mut f.survey;
        s.origin = format!(
            "Mobil {} · Ort {} · R{}",
            mobil.project, mobil.room, revision
        );
        s.mobil = mobil;
        s.area = ort.name.clone();
        s.paths = paths;
        s.capture = daten.aufnahme.clone();
        s.consent = true;
        s.detail = false;
        s.window = [0., 0.];
        s.planes = false;
        s.same_lens = false;
        s.kamera = None;
        s.level = eingabe.ebene;
        s.unit = eingabe.einheit;
        s.crop = false;
        s.limit = 0.;
        s.resolution = 0.;
        s.witness.clear();
        s.bounds = Default::default();
        s.form = Default::default();
        if let Some(n) = daten.notizen.as_ref().filter(|n| n.bezug == p.bezug.digest) {
            s.area = n.abschnitt.clone();
            s.origin = n.herkunft.clone();
            s.witness = n.zeuge.clone();
            s.refs = n.passpunkte.clone();
            s.distances = n.strecken.clone();
            s.limit = n.grenze;
            s.resolution = n.aufloesung;
            if let Some(b) = n.ausschnitt {
                s.crop = true;
                s.bounds = b;
            }
            if s.mobil
                .check_lines(&n.ergebnis.registration, s.limit)
                .is_ok()
                && s.distances
                    .iter()
                    .filter_map(|d| d.mobile.as_ref())
                    .all(|c| s.mobil.point(&c.id) == Some(c))
            {
                s.fit = n.ergebnis.clone();
            } else {
                return Ok(
                    "Kontrollmaß geändert. Passpunkte behalten, Kontrollstrecke neu zuordnen."
                        .into(),
                );
            }
        }
        Ok(ort.hinweis(s, p))
    }
    pub(in crate::spatial) fn geschoss_offen(&self, p: &Plan) -> Vec<String> {
        let Some(_) = self
            .mobil
            .active()
            .and_then(|s| geschoss(s, &self.mobil.room))
        else {
            return vec![];
        };
        let mut ausgabe = vec![];
        for a in self.mobil.orte(&self.level, &self.unit) {
            let mut k = a.clone();
            if let Some(r) = self.etagen.get(&k.eingabe.id()) {
                k.eingabe.ebene = r.0.eingabe.ebene.clone();
                k.eingabe.einheit = r.0.eingabe.einheit.clone();
            }
            let mut bericht = k.hinweis(self, p);
            if let Some(study) = self.mobil.active() {
                let schritte = k.liste(self, p, &study.data);
                if let Some(h) = schritte.first() {
                    bericht.push_str(" · ");
                    bericht.push_str(&satz!("{} Hinweise", schritte.len()));
                    bericht.push_str(" · ");
                    bericht.push_str(&h.text(&study.data));
                }
            }
            ausgabe.push(format!("{} · {}", k.name, bericht));
        }
        ausgabe
    }

    fn sammeln(f: &mut Fach, teile: Vec<Abschnitt>) -> Resultat<String> {
        let mut neu = f.survey.etagen.clone();
        let mut ok = 0usize;
        let mut offen = 0usize;
        for r in teile {
            let record = &r.0;
            let key = record.eingabe.id();
            if record.fehler.is_some() || record.aufnahme.groups.is_empty() {
                offen += 1;
            } else {
                ok += 1;
            }
            if let Some(alt) = neu.get(&key) {
                if alt.0.eingabe == record.eingabe
                    && alt.0.aufnahme == record.aufnahme
                    && alt.0.fehler.is_none()
                {
                    continue;
                }
            }
            neu.insert(key, r);
        }
        // Die aktuelle Auswahl und die geprüften Bauteile bleiben unangetastet.
        let mut probe = f.clone();
        probe.survey.etagen = neu;
        if serde_json::to_vec_pretty(&probe)
            .map_err(|e| e.to_string())?
            .len()
            > 31 * 1024 * 1024
        {
            return Err("Zu viele Zwischenergebnisse im Fachentwurf. Bearbeitete Abschnitte aus der Liste entfernen.".into());
        }
        f.survey.etagen = probe.survey.etagen;
        Ok(format!("{ok} Abschnitte mit Punktgruppen · {offen} ohne räumliche Lösung. Passpunkte und Kontrollen je Ort prüfen."))
    }
}
impl Panel {
    pub(crate) fn geschoss_zeigen(&mut self, f: &mut Fach, id: &str) -> Resultat<()> {
        if self.pending.is_some() || self.preview.is_some() || self.file.is_some() {
            return Err("Die offene Aufnahme zuerst prüfen oder abbrechen.".into());
        }
        let s = &mut f.survey;
        if !s.follow.is_empty() || s.items.iter().any(|i| i.correcting) {
            return Err("Laufende Nachaufnahme zuerst abschließen oder abbrechen.".into());
        }
        if !s.mobil.active().is_some_and(|study| {
            study
                .data
                .areas
                .iter()
                .any(|a| a.kind == Kind::Level && a.id == id)
        }) {
            return Err("Geschossbezug prüfen.".into());
        }
        s.mobil.room = id.into();
        self.offen = true;
        self.auswahl.zeigen = true;
        Ok(())
    }

    pub(super) fn merkmal(f: &Fach, p: &Plan) -> String {
        sha(&(&p.bezug, &f.survey.mobil, &f.survey.etagen))
    }
    pub(super) fn geschoss_ui(&mut self, ui: &mut Ui, f: &mut Fach, p: &Plan) {
        let s = &f.survey;
        let m = &s.mobil;
        let Some(study) = m.active() else { return };
        let Some(g) = geschoss(study, &m.room) else {
            if !study.data.areas.iter().any(|a| a.kind == Kind::Level) {
                ui.small(t("Für eine gemeinsame Auswertung die Räume im Aufnahmeprojekt einem Geschoss unterordnen."));
            }
            return;
        };
        let open = std::mem::take(&mut self.auswahl.zeigen);
        let id = sha(&(&p.bezug, &study.data.id, study.data.revision, &g.id));
        if id != self.auswahl.kontext {
            self.auswahl = Auswahl {
                kontext: id.clone(),
                ..Default::default()
            };
        }
        let title = satz!("Geschoss auswerten · {}", g.name);
        let mut start = None;
        let mut weiter = None;
        let mut entfernen = None;
        let header=CollapsingHeader::new(title).id_salt(("etage",&id)).open(open.then_some(true)).show(ui,|ui|{
            let a=&mut self.auswahl;
            ui.label(t("Jeder Ort erhält eigene Punktgruppen. Kontrollen und Bauteile anschließend je Raum prüfen."));
            ui.push_id("planebene",|ui|level(ui,p,&mut a.ebene));
            let orte=m.orte(&a.ebene,&a.einheit);
            if orte.is_empty(){
                ui.label(t("Noch keine Räume oder Aufnahmen in diesem Geschoss."));
                return;
            }
            let einheit=orte.iter().any(|ort|ort.einheit_noetig);
            if einheit{
                ui.horizontal_wrapped(|ui|{
                    ui.label(t("Gemeinsame Einheit aller XYZ-, LAS-, LAZ- und PLY-Dateien"));
                    for e in ["m","mm"]{ui.selectable_value(&mut a.einheit,e.to_owned(),e);}
                });
                ui.small(t("Unterschiedliche Einheiten oder lokale Ebenenbezüge einzeln im Messlauf auswerten."));
            }
            let passend=p.ebenen.contains(&a.ebene)&&(!einheit || matches!(a.einheit.as_str(),"m"|"mm"));
            let bereich=sha(&(&id,&a.ebene,&a.einheit));
            let mut frei=bereich==a.bestaetigt;
            ui.checkbox(&mut frei,t("Einwilligung für die lokale Verarbeitung aller angezeigten Orte liegt vor"));
            a.bestaetigt=if frei{bereich}else{String::new()};
            let erlaubt=passend&&frei;
            let mut offen=Vec::new();
            let bereit=orte.iter().filter(|o|o.stand(s).is_some_and(|r|!r.aufnahme.groups.is_empty())).count();
            ui.strong(satz!("{} Orte · {bereit} mit Punktgruppen",orte.len()));
            CollapsingHeader::new(t("Nachmessliste für dieses Geschoss")).id_salt("nachmessliste").open(open.then_some(true)).show(ui,|ui|{
                let zeilen=orte.iter().map(|o|(o.clone(),o.liste(s,p,&study.data))).collect::<Vec<_>>();
                liste::zeige(ui,study,&g.id,&zeilen,erlaubt);
            });
            ScrollArea::vertical().id_salt("rauminventar").max_height(280.).show(ui,|ui|{
                ui.set_width(ui.available_width());
                for o in orte{
                    let tag=o.eingabe.id();
                    ui.push_id(&tag,|ui|{
                        ui.separator();
                        ui.strong(satz!("{} · {} Quellen",o.name,o.anzahl));
                        let hinweis=o.hinweis(s,p);
                        let vorhanden=o.stand(s).is_some_and(|r|!r.aufnahme.files.is_empty());
                        if vorhanden{ui.label(hinweis);}else{ui.colored_label(WARNUNG,hinweis);}
                        ui.horizontal_wrapped(|ui|{
                            if vorhanden && ui.add_enabled(erlaubt && !raum_aktiv(s,o.stand(s).unwrap()),Button::new(t("Im Messlauf öffnen"))).on_hover_text(t("Ersetzt die aktive Auswahl. Passpunkte der Geschossauswertung bleiben je Ort erhalten.")).clicked(){
                                weiter=Some(o.clone());
                            }
                            if s.etagen.contains_key(&tag)&&ui.small_button(t("Zwischenstand entfernen")).on_hover_text(t("Entfernt nur den gespeicherten Arbeitsstand dieses Orts. Originale, aktiver Messlauf und Bauteile bleiben erhalten.")).clicked(){
                                entfernen=Some(tag.clone());
                            }
                        });
                    });
                    if o.offen(s){offen.push(o);}
                }
            });
            if ui.add_enabled(erlaubt&&!offen.is_empty(),Button::new(satz!("{} neue oder geänderte Abschnitte berechnen",offen.len()))).clicked(){
                start=Some(offen);
            }
            ui.small(t("Beim Wechsel zwischen diesen Orten bleiben Passpunkte erhalten. Ein nicht gespeicherter Einzelmesslauf wird ersetzt."));
        });
        if open {
            header.header_response.scroll_to_me(Some(Align::Min));
        }
        if let Some(tag) = entfernen {
            f.survey.etagen.remove(&tag);
            self.status = "Zwischenstand entfernt. Die Originale bleiben im Depot.".into();
        } else if let Some(orte) = start {
            let m = m.clone();
            let pause = Arc::new(AtomicBool::new(false));
            self.auswahl.pause = Some(pause.clone());
            self.base = Self::merkmal(f, p);
            self.run(ui.ctx().clone(), move |pr| {
                auswerten(m, orte, pause, pr).map(Step::Geschoss)
            });
        } else if let Some(ort) = weiter {
            let mut mobil = m.clone();
            let abschnitt = s.etagen[&ort.eingabe.id()].clone();
            self.base = sha(&(&p.bezug, f));
            self.run(ui.ctx().clone(), move |pr| {
                mobil.room = ort.eingabe.ort.clone();
                let study = mobil.active().ok_or("Ort fehlt.")?;
                let gesamt = study
                    .data
                    .captures
                    .iter()
                    .filter(|f| f.area == mobil.room && supported(&f.ext))
                    .map(|f| f.bytes)
                    .sum();
                pr.start(gesamt);
                for f in study
                    .data
                    .captures
                    .iter()
                    .filter(|f| f.area == mobil.room && supported(&f.ext))
                {
                    let sha = study.hashes.get(&f.id).ok_or("Prüfwert fehlt.")?;
                    let base = mobil.locations.get(sha).ok_or("Depot fehlt.")?;
                    depot::verify(base, f, sha, pr)?;
                }
                if let Some(n) = &abschnitt.0.notizen {
                    if mobil
                        .check_lines(&n.ergebnis.registration, n.grenze)
                        .is_ok()
                    {
                        mobil.pruefe_strecken(&n.ergebnis.registration)?;
                    }
                }
                Ok(Step::Weiter(ort))
            });
        }
    }
    pub(super) fn fertig(&mut self, f: &mut Fach, p: &Plan, step: Step) -> Resultat<String> {
        match step {
            Step::Geschoss(d) if self.base == Self::merkmal(f, p) => Survey::sammeln(f, d),
            Step::Weiter(ort) if self.base == sha(&(&p.bezug, &*f)) => {
                let mut neu = f.clone();
                let status = Survey::fortsetzen(&mut neu, p, &ort)?;
                if serde_json::to_vec_pretty(&neu)
                    .map_err(|e| e.to_string())?
                    .len()
                    > 31 * 1024 * 1024
                {
                    return Err("Zu viele Zwischenergebnisse im Fachentwurf. Bearbeitete Abschnitte aus der Liste entfernen.".into());
                }
                *f = neu;
                Ok(status)
            }
            _ => Err("Aufnahmeauswahl geändert. Übernahme erneut starten.".into()),
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "Mit lokalem Geometriewerkzeug und zwei synthetischen XYZ-Ausschnitten"]
fn geschoss_raeume_einzeln_fortsetzen() {
    use crate::aufnahme::{Manifest, Place, Source};
    use sha2::{Digest, Sha256};
    let (plan, mut stand) = crate::entwurf::atelierhaus().unwrap();
    let ebene = &plan.ebenen[0];
    let dir = std::env::temp_dir().join(format!("synthetisch-geschoss-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let datei = dir.join("Haus.survey.json");
    depot::ensure(&depot::folder(&datei), true).unwrap();
    let id = |k: usize| format!("{k:032x}");
    let mut m = Mobil {
        project: id(10),
        room: id(2),
        ..Default::default()
    };
    let mut data = Manifest {
        version: 1,
        id: m.project.clone(),
        name: "Testhaus".into(),
        revision: 1,
        changed: 1,
        areas: vec![],
        captures: vec![],
        controls: vec![],
    };
    for (i, name) in ["Erdgeschoss", "Büro", "Küche", "Flur"].iter().enumerate() {
        data.areas.push(Place {
            id: id(i + 1),
            name: (*name).into(),
            kind: if i == 0 { Kind::Level } else { Kind::Room },
            parent: (i > 0).then(|| id(1)),
            to: None,
        });
    }
    let mut hashes = BTreeMap::new();
    for i in [2, 3] {
        let mut bytes = String::new();
        for x in 0..50 {
            for z in 0..42 {
                bytes.push_str(&format!(
                    "{:.3} {} {:.3}\n",
                    (x as f64) * 0.05,
                    i,
                    (z as f64) * 0.06
                ));
            }
        }
        let hash = depot::digest(bytes.as_bytes());
        let meta = crate::aufnahme::Capture {
            id: id(i + 20),
            area: id(i),
            side: Side::N,
            name: format!("{i}.xyz"),
            ext: "xyz".into(),
            bytes: bytes.len() as u64,
            checksum: depot::digest(&Sha256::digest(bytes.as_bytes())),
            captured: 1,
            source: Source::File,
            width: 0,
            height: 0,
            sharpness: None,
            motion: vec![],
        };
        let path = depot::path(&datei, &hash, "xyz").unwrap();
        std::fs::write(&path, bytes).unwrap();
        depot::verify(&datei, &meta, &hash, &Progress::default()).unwrap();
        hashes.insert(meta.id.clone(), hash.clone());
        m.locations.insert(hash, datei.clone());
        data.captures.push(meta);
    }
    let mut study = Study { data, hashes };
    m.library = m.library.with(study.clone()).unwrap().0;
    let f = &mut stand.fach;
    f.survey.mobil = m.clone();
    let vorher = f.clone();
    dialog::ort::geschossprobe(f, &plan, &id(1));
    assert_eq!(*f, vorher);
    let mut panel = Panel::default();
    panel.geschoss_zeigen(f, &id(1)).unwrap();
    assert!(panel.offen && panel.auswahl.zeigen);
    // Echte aufklappbare Liste nach der bewussten Auswahl im Dialog.
    let ctx = Context::default();
    let mut texte = Vec::new();
    for frame in 0..3 {
        let ausgabe = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(720., 620.))),
                time: Some(frame as f64),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| panel.geschoss_ui(ui, f, &plan));
            },
        );
        texte = ausgabe
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
    }
    assert!(texte
        .iter()
        .any(|t| t == "Nachmessliste für dieses Geschoss"));
    assert!(texte.iter().any(|t| t == "Alle Orte"));
    assert!(texte
        .iter()
        .any(|t| t.contains("Büro") && t.contains("Hinweise")));
    assert!(panel.pending.is_none() && panel.auswahl.bestaetigt.is_empty());
    let a = m.orte(ebene, "m");
    assert_eq!(a.len(), 3);
    assert!(!a[2].offen(&f.survey));
    assert!(m.orte(ebene, "")[0]
        .rechnen(&m, &Progress::default())
        .is_err());
    let stop = Progress::default();
    stop.stop();
    let pause = Arc::new(AtomicBool::new(true));
    assert!(auswerten(m.clone(), a.clone(), pause.clone(), &stop).is_err());
    let teil = auswerten(
        m.clone(),
        a[..2].to_vec(),
        pause.clone(),
        &Progress::default(),
    )
    .unwrap();
    assert_eq!(teil.len(), 1);
    assert_eq!(teil[0].0.fehler, None);
    panel.base = Panel::merkmal(f, &plan);
    panel.fertig(f, &plan, Step::Geschoss(teil)).unwrap();
    assert!(!a[0].offen(&f.survey) && a[1].offen(&f.survey));
    let alt = f.survey.etagen[&a[0].eingabe.id()].clone();
    assert_eq!(alt.0.aufnahme.groups.len(), 1);
    // Ein bereits übernommener Entwurf bleibt im richtigen Raum auffindbar,
    // auch wenn keine Flächen mehr in der laufenden Auswahl liegen.
    let mut mit_wand = f.survey.clone();
    let lauf = Run {
        files: alt.0.aufnahme.files.clone(),
        level: ebene.to_owned(),
        ..Default::default()
    };
    let kennung = sha(&lauf);
    mit_wand.runs.insert(kennung.clone(), lauf);
    mit_wand.items.push(Item {
        run: kennung,
        kind: "Wand".into(),
        id: "W12".into(),
        level: ebene.to_owned(),
        geom: [0., 0., 0., 0., 4., 2.8, 0.2],
        proof: review::Proof {
            tolerance: 0.005,
            ..Default::default()
        },
        holes: vec![Hole {
            id: "F120".into(),
            kind: "Fenster".into(),
            rect: [1., 0.9, 1.3, 1.2],
            ..Default::default()
        }],
        ..Default::default()
    });
    let schritte = |s: &Survey, n: usize| a[n].liste(s, &plan, &study.data);
    let offen = |s: &Survey, n: usize| {
        schritte(s, n).iter().any(|e| {
            let v = serde_json::to_value(e).unwrap();
            v["code"] == "sill" && v["target"] == "F120"
        })
    };
    assert!(offen(&mit_wand, 0) && !offen(&mit_wand, 1));
    let bytes = liste::daten(&study, &id(1), &[(a[0].clone(), schritte(&mit_wand, 0))]).unwrap();
    let txt = std::str::from_utf8(&bytes).unwrap();
    assert!(txt.contains("F120") && !txt.contains("0.9") && !txt.contains(".xyz"));
    let fenster = mit_wand
        .items
        .last_mut()
        .unwrap()
        .holes
        .first_mut()
        .unwrap();
    fenster.control.measured[1] = Some(0.902);
    assert!(!offen(&mit_wand, 0));
    mit_wand.items.last_mut().unwrap().holes[0].control.measured[1] = Some(0.92);
    assert!(offen(&mit_wand, 0));
    pause.store(false, Ordering::Relaxed);
    let rest = a
        .iter()
        .filter(|o| o.offen(&f.survey))
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(rest.len(), 1);
    let teil = auswerten(m.clone(), rest, pause, &Progress::default()).unwrap();
    assert_eq!(teil[0].0.fehler, None);
    assert!(panel
        .fertig(f, &plan, Step::Geschoss(teil.clone()))
        .is_err());
    panel.base = Panel::merkmal(f, &plan);
    panel.fertig(f, &plan, Step::Geschoss(teil)).unwrap();
    assert!(Arc::ptr_eq(&alt.0, &f.survey.etagen[&a[0].eingabe.id()].0));
    Survey::fortsetzen(f, &plan, &a[0]).unwrap();
    assert_eq!(f.survey.mobil.room, id(2));
    f.survey.refs.push(RefPoint {
        label: "Boden A".into(),
        target: [Some(0.), Some(2.), None],
        ..Default::default()
    });
    f.survey.limit = 0.005;
    Survey::fortsetzen(f, &plan, &a[1]).unwrap();
    assert_eq!(f.survey.mobil.room, id(3));
    assert!(f.survey.refs.is_empty() && f.survey.limit == 0. && !f.survey.fit.passed);
    crate::entwurf::speichern(&datei, &plan, &stand).unwrap();
    let mut stand = crate::entwurf::lesen(&datei, &plan).unwrap();
    let f = &mut stand.fach;
    Survey::fortsetzen(f, &plan, &a[0]).unwrap();
    assert_eq!(f.survey.refs[0].label, "Boden A");
    assert_eq!(f.survey.limit, 0.005);
    assert!(!f.survey.fit.passed);
    study.data.revision += 1;
    study.data.captures[1].side = Side::E;
    f.survey.mobil.library = m.library.with(study.clone()).unwrap().0;
    let neu = f.survey.mobil.orte(ebene, "m");
    assert!(!neu[0].offen(&f.survey) && neu[1].offen(&f.survey) && !neu[2].offen(&f.survey));
    assert!(Survey::fortsetzen(f, &plan, &a[1]).is_err());
    assert!(f.survey.mobil.orte(ebene, "mm")[0].offen(&f.survey));
    study.data.revision += 1;
    study.data.areas.push(Place {
        id: id(80),
        name: "EG".into(),
        kind: Kind::Level,
        parent: None,
        to: None,
    });
    f.survey.mobil.library = f.survey.mobil.library.with(study).unwrap().0;
    assert!(dialog::ort::geschoss_mehrdeutig(&f.survey));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(test)]
pub(super) fn listenprobe(s: &Survey, p: &Plan, path: &std::path::Path) {
    let study = s.mobil.active().unwrap();
    let g = geschoss(study, &s.mobil.room).unwrap();
    let orte = s.mobil.orte(&p.ebenen[0], "m");
    let liste = orte
        .into_iter()
        .map(|o| {
            let v = o.liste(s, p, &study.data);
            (o, v)
        })
        .collect::<Vec<_>>();
    let b = liste::daten(study, &g.id, &liste).unwrap();
    protokoll::neu(path, &b).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), b);
    assert!(protokoll::neu(path, &b).is_err());
    let json: Value = serde_json::from_slice(&b).unwrap();
    assert_eq!(json["areas"][0]["areaId"], s.mobil.room);
    assert!(json["areas"][0]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["code"] == "side"));
    assert!(liste::daten(study, "falsch", &liste).is_err());
}
