//! Die Datei wird nur auf Wunsch geöffnet. Schlüssel und laufende Aufträge
//! bleiben außerhalb des Fachentwurfs und seines Rückgängig-Verlaufs.
use super::*;
mod belege;
mod etage;
pub(super) use etage::Abschnitt;
#[cfg(test)]
mod planrunde;
use crate::{
    aufnahme::{
        depot::{self, Progress},
        transfer, Library, Role, Side, Study,
    },
    fach::Fach,
};
use zeroize::Zeroizing;

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Mobil {
    library: Library,
    locations: BTreeMap<String, PathBuf>,
    project: String,
    pub(super) room: String,
}
pub(super) fn room(files: &[Value]) -> Option<(&str, &str)> {
    let v = files.iter().find_map(|f| f.get("mobile"))?;
    Some((v["project"].as_str()?, v["room"].as_str()?))
}
pub(super) fn same_area(a: &Run, b: &Run) -> bool {
    match (room(&a.files), room(&b.files)) {
        (None, None) => a.area.trim() == b.area.trim(),
        (left, right) => left == right,
    }
}
pub(super) fn conflicting_room(a: &Run, files: &[Value]) -> bool {
    matches!((room(&a.files),room(files)),(Some(left),Some(right)) if left!=right)
}
fn supported(ext: &str) -> bool {
    matches!(
        ext,
        "jpg"
            | "jpeg"
            | "png"
            | "heic"
            | "heif"
            | "mp4"
            | "mov"
            | "webm"
            | "xyz"
            | "las"
            | "laz"
            | "ply"
            | "e57"
    )
}
impl Mobil {
    pub fn empty(&self) -> bool {
        self.library.is_empty()
    }
    pub fn validate(&self) -> Resultat<()> {
        self.library.validate()?;
        if !self.empty() && self.active().is_none() {
            return Err("Mobilen Ort und Aufnahmeprojekt prüfen.".into());
        }
        Ok(())
    }
    fn latest(&self, id: &str) -> Option<&Study> {
        self.library
            .entries()
            .iter()
            .filter(|s| s.data.id == id)
            .max_by_key(|s| s.data.revision)
            .map(Arc::as_ref)
    }
    pub(super) fn context(&self, c: &crate::aufnahme::Measure) -> Resultat<Self> {
        let mut ids = self
            .library
            .entries()
            .iter()
            .filter(|s| s.data.controls.contains(c))
            .map(|s| &s.data.id)
            .collect::<BTreeSet<_>>();
        if ids.len() != 1 || self.point(&c.id) != Some(c) {
            return Err("Mobilbeleg veraltet oder nicht eindeutig.".into());
        }
        let mut state = self.clone();
        state.project = ids.pop_first().unwrap().clone();
        state.room = c.area.clone();
        Ok(state)
    }
    pub(super) fn location(&self) -> String {
        self.active().map_or_else(String::new, |s| {
            format!("{} · {}", s.data.name, s.data.place(&self.room))
        })
    }
    pub(super) fn active(&self) -> Option<&Study> {
        self.latest(&self.project)
            .filter(|s| s.data.areas.iter().any(|a| a.id == self.room))
    }
    pub fn measures(&self) -> impl Iterator<Item = &crate::aufnahme::Measure> {
        self.active()
            .into_iter()
            .flat_map(|s| s.data.controls.iter())
            .filter(|c| c.area == self.room)
    }
    pub(super) fn check_place(&self, files: &[Value], pairs: &[&feld::Pair]) -> Resultat<()> {
        let mut place = room(files);
        for pair in pairs {
            pair.current(self)?;
            for reading in [&pair.value, &pair.control] {
                let Some(c) = &reading.mobile else { continue };
                let study = self
                    .mass_stand(&c.id)
                    .ok_or("Mobilbeleg veraltet oder nicht eindeutig.")?;
                let here = (study.data.id.as_str(), c.area.as_str());
                if place.is_some_and(|p| p != here) {
                    return Err("Die mobilen Maße und die Messfläche müssen zum selben Projekt und Ort gehören.".into());
                }
                place = Some(here);
            }
        }
        Ok(())
    }
    pub fn point(&self, id: &str) -> Option<&crate::aufnahme::Measure> {
        self.mass_stand(id)?
            .data
            .controls
            .iter()
            .find(|m| m.id == id)
    }
    fn paths(&self) -> Resultat<Vec<PathBuf>> {
        let s = self.active().ok_or("Ort fehlt.")?;
        let mut files = vec![];
        for f in s.data.captures.iter().filter(|f| f.area == self.room) {
            if !supported(&f.ext) {
                continue;
            }
            let hash = s.hashes.get(&f.id).ok_or("Prüfwert fehlt.")?;
            let base = self.locations.get(hash).ok_or("Depot fehlt.")?;
            files.push(depot::path(base, hash, &f.ext)?);
        }
        if files.len() > 4096 {
            return Err("Mehr als 4096 Quellen. Ort aufteilen.".into());
        }
        Ok(files)
    }
    pub fn advice(&self) -> Vec<String> {
        let mut todo = vec![];
        let Some(s) = self.active() else {
            return vec!["Zuerst ein Aufnahmeprojekt und den Ort wählen.".into()];
        };
        let files = s
            .data
            .captures
            .iter()
            .filter(|f| f.area == self.room)
            .collect::<Vec<_>>();
        for side in [Side::N, Side::E, Side::S, Side::W, Side::Up, Side::Down] {
            if !files.iter().any(|f| f.side == side) {
                todo.push(crate::sprache::satz!(
                    "{} · Seite aus versetzten Positionen aufnehmen.",
                    crate::sprache::t(side.label())
                ));
            }
        }
        for f in files {
            if f.sharpness.is_some_and(|x| x < 45.) {
                todo.push(crate::sprache::satz!(
                    "{} · {} hat wenig Kontur. Schärfe prüfen.",
                    crate::sprache::t(f.side.label()),
                    f.name
                ))
            }
            if !f.motion.iter().any(|m| m[1..4].iter().all(Option::is_some)) {
                todo.push(crate::sprache::satz!(
                    "{} · Orientierung offen. Bezugspunkt mit aufnehmen.",
                    f.name
                ))
            }
        }
        if !self
            .measures()
            .any(|m| m.role == Role::Control && !auftrag::marked(m))
        {
            todo.push("Unabhängige Kontrollstrecke messen.".into())
        }
        todo
    }
}
enum Step {
    Geschoss(Vec<Abschnitt>),
    Weiter(etage::Ort),
    Preview(transfer::Preview),
    Ready(transfer::Receipt, PathBuf),
}
type Job = Arc<Mutex<Option<Resultat<Step>>>>;
#[derive(Default)]
pub(crate) struct Panel {
    auswahl: etage::Auswahl,
    pub offen: bool,
    file: Option<PathBuf>,
    pass: Zeroizing<String>,
    preview: Option<transfer::Preview>,
    pending: Option<Job>,
    progress: Progress,
    status: String,
    base: String,
}
impl Drop for Panel {
    fn drop(&mut self) {
        self.progress.stop()
    }
}
impl Panel {
    pub fn vorbereiten(&mut self, datei: PathBuf) -> Resultat<()> {
        self.offen = true;
        if self.pending.is_some() || self.preview.is_some() || self.file.is_some() {
            return Err("Die offene Aufnahme zuerst prüfen oder abbrechen.".into());
        }
        self.status.clear();
        self.file = Some(datei);
        Ok(())
    }
    pub fn beschaeftigt(&self) -> bool {
        self.pending.is_some()
    }
    pub fn datei_gewaehlt(&self) -> bool {
        self.file.is_some() || self.preview.is_some() || self.beschaeftigt()
    }
    pub fn abbrechen(&mut self) -> bool {
        if !self.offen {
            return false;
        }
        if self.pending.is_some() {
            self.progress.stop();
        } else if self.datei_gewaehlt() {
            self.file = None;
            self.pass = Default::default();
            self.preview = None;
            self.status = "Aufnahme verworfen. Die Projektbelege bleiben erhalten.".into();
        } else {
            self.offen = false;
        }
        true
    }
    fn run(
        &mut self,
        ctx: Context,
        job: impl FnOnce(&Progress) -> Resultat<Step> + Send + 'static,
    ) {
        self.progress = Progress::default();
        self.status.clear();
        let p = self.progress.clone();
        let result: Job = Default::default();
        self.pending = Some(result.clone());
        std::thread::spawn(move || {
            let value = job(&p);
            *result.lock().unwrap() = Some(value);
            ctx.request_repaint();
        });
    }
    fn ui(&mut self, ui: &mut Ui, f: &mut Fach, p: &Plan) {
        if let Some(task) = self.pending.clone() {
            let output = task.lock().unwrap().take();
            if let Some(result) = output {
                self.pending = None;
                let result =
                    self.progress
                        .check()
                        .and_then(|_| result)
                        .and_then(|step| match step {
                            Step::Preview(view) => {
                                self.preview = Some(view);
                                Ok(String::new())
                            }
                            Step::Ready(receipt, base) => {
                                if self.base != sha(&f.survey.mobil) {
                                    return Err(
                                        "Aufnahmeauswahl geändert. Übernahme erneut starten."
                                            .into(),
                                    );
                                }
                                f.survey.accept_mobile(receipt, base)
                            }
                            auftrag => self.fertig(f, p, auftrag),
                        });
                self.auswahl.pause = None;
                self.status = result.unwrap_or_else(|e| e);
            } else {
                let (done, total) = self.progress.counts();
                ui.spinner();
                if let Some(pause) = &self.auswahl.pause {
                    ui.label(crate::sprache::satz!(
                        "Geschoss auswerten · {done} von {total} Orten bearbeitet"
                    ));
                    if pause.load(std::sync::atomic::Ordering::Relaxed) {
                        ui.label(crate::sprache::t("Hält nach dem aktuellen Ort an."));
                    } else if ui
                        .button(crate::sprache::t("Nach diesem Ort pausieren"))
                        .clicked()
                    {
                        pause.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                } else {
                    ui.label(crate::sprache::satz!(
                        "Aufnahme prüfen · {done} / {total} Byte"
                    ));
                }
                if ui.button(crate::sprache::t("Abbrechen")).clicked() {
                    self.progress.stop()
                }
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(200));
                return;
            }
        }
        if !self.status.is_empty() {
            ui.label(crate::sprache::meldung(&self.status));
        }
        if let Some(v) = &self.preview {
            let m = &v.data;
            ui.strong(format!("{} · R{} → {}", m.name, m.revision, p.name));
            for a in &m.areas {
                ui.label(crate::sprache::satz!(
                    "{} · {} Dateien",
                    m.place(&a.id),
                    m.captures.iter().filter(|c| c.area == a.id).count()
                ));
            }
            for c in &m.controls {
                ui.label(format!(
                    "{} · {} – {} · {} ± {} mm",
                    m.place(&c.area),
                    c.a,
                    c.b,
                    c.mm,
                    c.sigma
                ));
            }
            ui.label(crate::sprache::t("Die Originale werden lesbar im gewählten lokalen Ordner abgelegt. Rückgängig löst den Projektbezug und erhält die Belege."));
            if f.survey.mobil.library.matching(m).is_some() {
                ui.label(crate::sprache::t("Gleicher Aufnahmestand. Im bisherigen Depot fehlende Originale ergänzen oder die Mobilbelege im neu gewählten Depot verknüpfen."));
            }
            if ui
                .button(crate::sprache::t("Depot wählen und lokal übernehmen …"))
                .clicked()
            {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    let base = dir.join(format!("SURVEY-{}", sha(&p.bezug.projekt_id)));
                    let v = self.preview.take().unwrap();
                    self.base = sha(&f.survey.mobil);
                    self.run(ui.ctx().clone(), move |pr| {
                        v.stage(&base, pr).map(|r| Step::Ready(r, base))
                    });
                }
            } else if ui.button(crate::sprache::t("Vorschau verwerfen")).clicked() {
                self.preview = None;
            }
        } else if let Some(file) = self.file.clone() {
            ui.label(crate::design::bold(
                file.file_name().unwrap_or_default().to_string_lossy(),
                14.,
            ))
            .on_hover_text(file.display().to_string());
            ui.label(crate::design::txt("Passphrase eingeben, dann den Inhalt lokal prüfen. Erst die bestätigte Vorschau übernimmt Belege."));
            let eingabe = ui.add(
                TextEdit::singleline(&mut *self.pass)
                    .password(true)
                    .hint_text(crate::sprache::t("Passphrase der Aufnahme")),
            );
            if ui.button(crate::sprache::t("Inhalt prüfen")).clicked()
                || (eingabe.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                let pass = std::mem::take(&mut self.pass);
                self.file = None;
                self.run(ui.ctx().clone(), move |pr| {
                    transfer::preview(&file, pass, pr).map(Step::Preview)
                });
            } else if ui.button(crate::sprache::t("Abbrechen")).clicked()
                || (eingabe.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)))
            {
                self.pass = Default::default();
                self.file = None;
            }
        } else if ui
            .button(crate::sprache::t("Mobile Aufnahme öffnen …"))
            .clicked()
        {
            self.file = rfd::FileDialog::new()
                .add_filter(crate::sprache::t("Aufnahmeprojekt"), &["kaufnahme"])
                .pick_file();
        }
    }
}
impl Survey {
    fn accept_mobile(&mut self, r: transfer::Receipt, base: PathBuf) -> Resultat<String> {
        let mut next = self.mobil.clone();
        let data = &r.entry.data;
        if next
            .latest(&data.id)
            .is_some_and(|s| s.data.revision > data.revision)
        {
            return Err("Ältere Aufnahme. Der neuere Stand bleibt erhalten.".into());
        }
        let (lib, _) = next.library.with(r.entry.clone())?;
        if lib == next.library {
            // Der verschlüsselte Stand wurde erneut auf Inhalt geprüft. Nur
            // fehlende Originale im bestätigten Depot ergänzen, nie ersetzen.
            let mut verlegt = false;
            for hash in r.entry.hashes.values() {
                if next.locations.get(hash) != Some(&base) {
                    next.locations.insert(hash.clone(), base.clone());
                    verlegt = true;
                }
            }
            next.validate()?;
            let count = r.stage.publish()?;
            if verlegt {
                self.mobil = next;
                return Ok("Mobilbelege im gewählten Depot neu verknüpft. Frühere Messläufe behalten ihre ursprünglichen Dateipfade.".into());
            }
            if count != 0 {
                return Ok(format!(
                    "{count} fehlende Originale im Depot ergänzt. Messungen unverändert."
                ));
            }
            return Ok("Aufnahme bereits vorhanden.".into());
        }
        if next.library.entries().iter().any(|s| {
            s.data.id != data.id
                && s.data
                    .controls
                    .iter()
                    .any(|c| data.controls.iter().any(|m| m.id == c.id))
        }) {
            return Err("Messkennung gehört bereits zu einem anderen Projekt.".into());
        }
        if next.project != data.id || !data.areas.iter().any(|a| a.id == next.room) {
            next.room = data.areas[0].id.clone();
        }
        next.project = data.id.clone();
        next.library = lib;
        for hash in r.entry.hashes.values() {
            next.locations.insert(hash.clone(), base.clone());
        }
        next.validate()?;
        let count = r.stage.publish()?;
        self.mobil = next;
        self.refresh_sources();
        Ok(format!(
            "{count} neue Dateien im Depot. Ort und Messlauf wählen. Fachentwurf speichern."
        ))
    }
    fn additions(&self) -> Resultat<Vec<PathBuf>> {
        let i = self
            .items
            .iter()
            .find(|i| i.id == self.follow)
            .ok_or("Zuerst ein Aufnahmeziel wählen.")?;
        let source = self.runs.get(&i.run).ok_or("Der vorige Messlauf fehlt.")?;
        if i.old_base.is_some() || !i.pending.is_empty() || i.correcting || i.level != self.level {
            return Err("Zuerst Geschoss, Revision und offenen Vergleich klären.".into());
        }
        let m = &self.mobil;
        if room(&source.files) != Some((&m.project, &m.room)) {
            return Err("Das Aufnahmeziel gehört nicht zu diesem mobilen Ort.".into());
        }
        let mut hashes = BTreeSet::new();
        for key in std::iter::once(&i.run).chain(i.supplements.keys()) {
            let run = self.runs.get(key).ok_or("Vorige Messung fehlt.")?;
            m.verify_files(&run.files)?;
            hashes.extend(run.files.iter().filter_map(|v| v["sha"].as_str()));
        }
        let paths = m
            .paths()?
            .into_iter()
            .filter(|p| {
                p.file_stem()
                    .and_then(|v| v.to_str())
                    .is_some_and(|v| !hashes.contains(v))
            })
            .collect::<Vec<_>>();
        if paths.is_empty() {
            return Err(
                "Für dieses Bauteil liegt keine weitere Aufnahme am gewählten Ort vor.".into(),
            );
        }
        Ok(paths)
    }
    fn room_report(&self, ui: &mut Ui) {
        let m = &self.mobil;
        let Some(s) = m.active() else { return };
        ui.strong(format!(
            "{} · R{} · {}",
            s.data.name,
            s.data.revision,
            s.data.place(&m.room)
        ));
        let list = s
            .data
            .captures
            .iter()
            .filter(|f| f.area == m.room)
            .collect::<Vec<_>>();
        ui.horizontal_wrapped(|ui| {
            for side in [Side::N, Side::E, Side::S, Side::W, Side::Up, Side::Down] {
                let n = list.iter().filter(|f| f.side == side).count();
                ui.colored_label(
                    if n == 0 {
                        crate::design::WARNUNG
                    } else {
                        crate::design::TEAL
                    },
                    format!("{} · {n}", crate::sprache::t(side.label())),
                );
            }
        });
        ui.label(crate::sprache::t("Richtungen sind Aufnahmehinweise. Ecken und Überdeckung in der mobilen Bildfolge und nach der Einpassung prüfen."));
        let skipped = list.iter().filter(|f| !supported(&f.ext)).count();
        if skipped > 0 {
            ui.colored_label(
                crate::design::WARNUNG,
                crate::sprache::satz!(
                    "{skipped} Dateien nur im Depot. Das Format vor dem Messlauf prüfen."
                ),
            );
        }
        room_map(ui, &self.capture, &self.fit, &m.project, &m.room);
        let todo = m.advice();
        if let Some(action) = todo.first() {
            let action = crate::sprache::meldung(action);
            ui.strong(crate::sprache::satz!("Als Nächstes · {action}"));
        }
        ui.collapsing(crate::sprache::t("Quellen und offene Belege"), |ui| {
            for msg in todo {
                ui.label(crate::sprache::meldung(msg));
            }
            for f in list {
                ui.label(format!(
                    "{} · {} · {}",
                    crate::sprache::t(f.side.label()),
                    f.name,
                    f.ext
                ));
                if let Some(rec) = self
                    .capture
                    .files
                    .iter()
                    .find(|r| r["sha"] == s.hashes[&f.id])
                {
                    for bild in bildhinweis::liste(std::slice::from_ref(rec)).take(12) {
                        ui.label(bild.text(crate::sprache::aktiv()));
                    }
                }
            }
        });
        for c in m.measures() {
            ui.label(format!(
                "{} · {} – {} · {} ± {} mm · {}",
                crate::sprache::t(c.role.label()),
                c.a,
                c.b,
                c.mm,
                c.sigma,
                c.evidence
            ));
        }
    }
    pub(crate) fn mobile(ui: &mut Ui, p: &Plan, f: &mut Fach, panel: &mut Panel) {
        if !panel.offen && !panel.beschaeftigt() {
            return;
        }
        Frame::new().fill(crate::design::PAPER).inner_margin(10).corner_radius(8).show(ui,|ui|{ui.set_width(ui.available_width());
            ui.horizontal(|ui|{
                ui.label(crate::design::bold("Mobiles Aufmaß",15.));
                ui.label(crate::design::txt("Räume und Belege · .kaufnahme"));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if !panel.beschaeftigt()&&ui.small_button("×").on_hover_text(crate::sprache::t("Aufnahmebereich einklappen")).clicked(){panel.offen=false;}
                });
            });
            panel.ui(ui,f,p);
            if panel.beschaeftigt(){return;}
            let m=&mut f.survey.mobil;
            if m.empty(){return}
            let mut choice=None;
            ComboBox::from_id_salt("Ortswahl")
                .selected_text(m.active().map_or(String::new(), |s| s.data.place(&m.room)))
                .show_ui(ui, |ui| {
                    for s in m.library.entries(){
                        if !m.latest(&s.data.id).is_some_and(|last|last.data.revision==s.data.revision){continue}
                        for a in &s.data.areas{
                            let selected=m.project==s.data.id && m.room==a.id;
                            let label=format!("{} · {}",s.data.name,s.data.place(&a.id));
                            if ui.selectable_label(selected,label).clicked(){
                                choice=Some((s.data.id.clone(),a.id.clone()));
                            }
                        }
                    }
                });
            if let Some((project,room))=choice{
                m.project=project;
                m.room=room;
            }
            if !panel.datei_gewaehlt(){
                panel.geschoss_ui(ui,f,p);
                if panel.beschaeftigt(){return;}
            }
            f.survey.room_report(ui);
            let help=crate::sprache::t("Ersetzt die aktuelle Auswahl und offene Passpunkte. Übernommene Bauteile bleiben erhalten.");
            let full=ui.button(crate::sprache::t("Ortsauswahl als Messlauf vorbereiten")).on_hover_text(help).clicked();
            let delta=if !f.survey.follow.is_empty(){
                let id=&f.survey.follow;
                ui.label(crate::sprache::satz!("{id} · Noch nicht verwendete Aufnahmen separat einpassen. Für den Wandvergleich bleiben die bisherigen Messpunkte erhalten."));
                ui.button(crate::sprache::t("Nur zusätzliche Quellen vorbereiten")).on_hover_text(help).clicked()
            }else{false};
            if full||delta{
                match if delta{f.survey.additions()}else{f.survey.mobil.paths()}{
                    Ok(paths) if paths.is_empty()=>panel.status="Keine Aufnahmen an diesem Ort.".into(),
                    Ok(paths)=>{
                        let m=&f.survey.mobil;
                        let s=m.active().unwrap();
                        let area=s.data.place(&m.room);
                        let origin=format!("Mobil {} · Ort {} · R{}",m.project,m.room,s.data.revision);
                        f.sichten(paths.iter().map(PathBuf::as_path));
                        f.survey.detail=false;
                        f.survey.area=area;
                        f.survey.origin=origin;
                        panel.status=format!("{} Quellen vorbereitet. Einwilligung prüfen und Kontrollpunkte zuordnen.",paths.len());
                    },
                    Err(e)=>panel.status=e
                }
            }
        });
    }
    pub(crate) fn validate_mobile(&self) -> Resultat<()> {
        self.mobil.validate()
    }
}

impl Mobil {
    pub(super) fn check_lines(&self, registration: &[Value], limit: f64) -> Resultat<()> {
        for r in registration {
            for d in r["distances"].as_array().into_iter().flatten() {
                let Some(v) = d.get("mobile") else { continue };
                let c: crate::aufnahme::Measure =
                    serde_json::from_value(v.clone()).map_err(|_| "Kontrollstrecke unlesbar.")?;
                if c.role != Role::Control
                    || auftrag::marked(&c)
                    || self.point(&c.id) != Some(&c)
                    || d["label"] != c.id
                    || d["measured"].as_f64() != Some(c.mm / 1000.)
                    || c.sigma > limit * 1000.
                {
                    return Err(format!("{} – {} · Kontrollmaß geändert, Unsicherheit zu groß oder Zuordnung offen.",c.a,c.b));
                }
            }
        }
        Ok(())
    }
    // Der Depotname ist nur ein Hinweis. Der Worker liefert den Hash des gelesenen Originals.
    pub(super) fn attach(&self, files: &mut [Value], paths: &[PathBuf]) -> Resultat<()> {
        for file in files {
            let Some(name) = file["file"].as_str() else {
                continue;
            };
            let Some(path) = paths
                .iter()
                .find(|p| p.file_name().is_some_and(|s| s == name))
            else {
                continue;
            };
            let Some(hash) = path.file_stem().and_then(|v| v.to_str()) else {
                continue;
            };
            if !self.locations.contains_key(hash) {
                continue;
            }
            if file["sha"] != hash {
                return Err("Mobile Quelle verändert. Original erneut einlesen.".into());
            }
            let s = self.active().ok_or("Mobilen Ort erneut auswählen.")?;
            let f = s
                .data
                .captures
                .iter()
                .find(|f| f.area == self.room && s.hashes.get(&f.id).is_some_and(|h| h == hash))
                .ok_or(
                    "Dateiauswahl gehört zu einem anderen Aufnahmestand. Ort erneut vorbereiten.",
                )?;
            file["mobile"] = json!({"project":s.data.id,"revision":s.data.revision,"room":f.area,"capture":f.id,"side":f.side});
        }
        Ok(())
    }
    pub(super) fn verify_files(&self, files: &[Value]) -> Resultat<()> {
        for file in files {
            if let Some(meta) = file.get("mobile") {
                let s = self
                    .latest(meta["project"].as_str().unwrap_or_default())
                    .ok_or("Aufnahmeprojekt fehlt.")?;
                if !s.data.captures.iter().any(|f| {
                    meta["capture"] == f.id
                        && meta["room"] == f.area
                        && meta["side"] == json!(f.side)
                        && s.hashes.get(&f.id).is_some_and(|h| file["sha"] == *h)
                }) {
                    return Err(format!("{} · Quelle entfernt, ersetzt oder neu zugeordnet. Betroffenen Abschnitt neu einpassen.",file["file"]));
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gleichartige_raeume_bleiben_getrennt() {
        let mut a = Run {
            area: "Büro".into(),
            ..Default::default()
        };
        let mut b = a.clone();
        assert!(same_area(&a, &b));
        a.files
            .push(json!({"mobile":{"project":"A","room":"1","revision":1}}));
        assert!(!same_area(&a, &b));
        b.files
            .push(json!({"mobile":{"project":"A","room":"1","revision":2}}));
        assert!(same_area(&a, &b));
        b.files[0]["mobile"]["room"] = json!("2");
        assert!(!same_area(&a, &b));
        assert!(conflicting_room(&a, &b.files));
    }
    #[test]
    fn browser_depot_und_fachentwurf() {
        // Entsteht ausschließlich beim separaten Offline-Browserlauf.
        let Some(path) = std::env::var_os("SURVEY_MOBIL_PROBE").map(PathBuf::from) else {
            return;
        };
        let root = std::env::temp_dir().join(format!("synthetisch-mobil-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let progress = Progress::default();
        let v = transfer::preview(
            &path,
            Zeroizing::new("Nur für die lokale Probe · 3941".into()),
            &progress,
        )
        .unwrap();
        let room = v.data.controls[0].area.clone();
        let mut s = Survey::default();
        s.accept_mobile(
            v.stage(&root.join("Probe"), &progress).unwrap(),
            root.join("Probe"),
        )
        .unwrap();
        s.mobil.room = room;
        let files = s.mobil.paths().unwrap();
        assert_eq!(files.len(), 1);
        let mut rec = vec![
            json!({"file":files[0].file_name().unwrap().to_str(),"sha":depot::digest(&std::fs::read(&files[0]).unwrap())}),
        ];
        s.mobil.attach(&mut rec, &files).unwrap();
        assert!(rec[0].get("mobile").is_some());
        let saved: Survey = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(saved, s);
        saved.mobil.verify_files(&rec).unwrap();
        saved.messbuch_mobil_probe();
        dialog::ort::fensterprobe(&saved);
        rec[0]["sha"] = json!("falsch");
        assert!(saved.mobil.verify_files(&rec).is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }
}

fn anschluesse(capture: &Capture, project: &str, room: &str) -> ([usize; 4], [u64; 4]) {
    let sides = ["n", "e", "s", "w"];
    let mut views = BTreeMap::new();
    for file in &capture.files {
        if file["mobile"]["project"] != project || file["mobile"]["room"] != room {
            continue;
        }
        let Some(side) = sides.iter().position(|v| file["mobile"]["side"] == *v) else {
            continue;
        };
        for obs in file["observations"].as_array().into_iter().flatten() {
            if let Some(view) = obs["view"].as_str() {
                views.insert(view, side);
            }
        }
    }
    let mut registered = [0usize; 4];
    let mut shared = [0u64; 4];
    for g in &capture.groups {
        for camera in g
            .info
            .get("cameras")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|x| x.values())
        {
            let Some(&i) = camera["view"].as_str().and_then(|v| views.get(v)) else {
                continue;
            };
            registered[i] += 1;
            for connection in camera["connections"].as_array().into_iter().flatten() {
                let Some(&j) = connection["view"].as_str().and_then(|v| views.get(v)) else {
                    continue;
                };
                if j == (i + 1) % 4 {
                    shared[i] = shared[i].max(connection["shared"].as_u64().unwrap_or_default());
                }
            }
        }
    }
    (registered, shared)
}
fn room_map(ui: &mut Ui, capture: &Capture, fit: &Fit, project: &str, room: &str) {
    let (registered, shared) = anschluesse(capture, project, room);
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width().min(360.), 188.), Sense::hover());
    let painter = ui.painter();
    let center = rect.center();
    let font = FontId::proportional(13.);
    let origin = [
        vec2(-61., -55.),
        vec2(61., -55.),
        vec2(61., 55.),
        vec2(-61., 55.),
    ];
    let (seiten, ecken) = match crate::sprache::aktiv() {
        crate::sprache::Sprache::De => (["N", "O", "S", "W"], ["NO", "SO", "SW", "NW"]),
        crate::sprache::Sprache::It => (["N", "E", "S", "O"], ["NE", "SE", "SO", "NO"]),
        crate::sprache::Sprache::En => (["N", "E", "S", "W"], ["NE", "SE", "SW", "NW"]),
    };
    for i in 0..4 {
        let a = origin[i];
        let b = origin[(i + 1) % 4];
        let color = if registered[i] == 0 {
            crate::design::WARNUNG
        } else {
            crate::design::TEAL
        };
        painter.line_segment([center + a, center + b], Stroke::new(3_f32, color));
        painter.text(
            center + (a + b) * 0.31,
            Align2::CENTER_CENTER,
            format!("{} {}", seiten[i], registered[i]),
            font.clone(),
            color,
        );
        let ok = shared[i] >= 12;
        painter.text(
            center + b * 1.28,
            Align2::CENTER_CENTER,
            format!("{} {}", ecken[i], shared[i]),
            font.clone(),
            if ok {
                crate::design::TEAL
            } else {
                crate::design::WARNUNG
            },
        );
    }
    ui.small(crate::sprache::t("Schema · registrierte Ansichten pro Seite. An jeder Ecke steht die höchste Zahl gemeinsamer 3D-Punkte eines benachbarten Bildpaars. Kein Nachweis der Ecke."));
    if let Some(k) = shared.iter().position(|n| *n < 12) {
        ui.label(crate::sprache::satz!("{} · weniger als 12 gemeinsame Punkte oder ohne Bildbezug. Beide Wände mit versetzten Zwischenbildern verbinden.",crate::sprache::t(["Nordost","Südost","Südwest","Nordwest"][k])));
    }
    if capture
        .files
        .iter()
        .any(|f| f["mobile"]["project"] == project && f["mobile"]["room"] == room)
    {
        for (i, r) in fit.registration.iter().enumerate() {
            if let Some(overlap) = r["overlap"].as_f64() {
                ui.label(crate::sprache::satz!(
                    "Gruppe {} · räumliche Überdeckung {:.1} %",
                    i + 1,
                    overlap * 100.
                ));
            }
        }
    }
}
