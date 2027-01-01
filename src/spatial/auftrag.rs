//! Offline-Nachmessung. Der Auftrag enthält keine Geometrie, Pfade oder Sollwerte.
//! Seine Kennung stellt nur den fachlichen Bezug her. Sie ersetzt keinen Messbeleg.
mod messbuch;
use super::feld::Pair;
use super::*;
use crate::aufnahme::{Measure, Role};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Auftrag {
    schema_version: &'static str,
    project_id: String,
    area_id: String,
    source_revision: u64,
    task_id: String,
    object_id: String,
    property: &'static str,
}

const PREFIX: &str = "SURVEY/";
pub(super) fn marked(m: &Measure) -> bool {
    m.a.starts_with(PREFIX) || m.b.starts_with(PREFIX)
}
impl Auftrag {
    pub(super) fn new(
        m: &mobil::Mobil,
        object: &str,
        binding: &str,
        property: &'static str,
    ) -> Resultat<Self> {
        let s = m
            .active()
            .ok_or("Zuerst das mobile Projekt und den Messort auswählen.")?;
        let project_id = s.data.id.clone();
        let area_id = m.room.clone();
        if object.trim() != object
            || object.is_empty()
            || object.chars().count() > 100
            || object.chars().any(char::is_control)
        {
            return Err("Eindeutige Bauteilkennung wählen.".into());
        }
        let task_id = sha(&(
            "survey-retake/1",
            &project_id,
            &area_id,
            object,
            binding,
            property,
        ))[..32]
            .to_owned();
        Ok(Self {
            schema_version: "kionov.survey-retake/1",
            project_id,
            area_id,
            source_revision: s.data.revision,
            task_id,
            object_id: object.into(),
            property,
        })
    }
    fn endpoints(&self, control: bool) -> [String; 2] {
        let observation = if control { "K" } else { "M" };
        ["A", "B"].map(|p| format!("{PREFIX}{}/{observation}/{p}", self.task_id))
    }
    pub(super) fn matches(&self, other: &Measure) -> bool {
        [other.a.as_str(), other.b.as_str()] == self.endpoints(other.role == Role::Control)
            && matches!(other.role, Role::Control | Role::Detail)
    }
    pub(super) fn pair(&self, m: &mobil::Mobil) -> Resultat<Option<Pair>> {
        let mut a = None;
        let mut b = None;
        for v in m.measures().filter(|v| self.matches(v)) {
            let dest = if v.role == Role::Detail {
                &mut a
            } else {
                &mut b
            };
            if dest.replace(v).is_some() {
                return Err("Mehrere Messungen für denselben Auftrag.".into());
            }
        }
        match (a, b) {
            (None, None) => Ok(None),
            (Some(a), Some(b)) => {
                let pair = Pair {
                    value: feld::Reading::from(a),
                    control: feld::Reading::from(b),
                };
                pair.current(m)?;
                Ok(Some(pair))
            }
            _ => Err(
                "Für diesen Auftrag fehlt noch die Messung oder die unabhängige Kontrolle.".into(),
            ),
        }
    }
    pub(crate) fn save(&self, ui: &mut Ui) {
        let key = ui.id().with(("retake", &self.task_id));
        ui.label(format!(
            "{} · Mobil R{} · {}",
            self.object_id,
            self.source_revision,
            &self.task_id[..8]
        ));
        if ui.button("Nachmessauftrag fürs Telefon speichern …")
            .on_hover_text("Lokale JSON-Datei mit Auftrags-, Orts- und Bauteilkennung. Ohne Fotos, Maße oder Passphrase. Vertraulich übertragen.").clicked(){
            let status=rfd::FileDialog::new().pick_folder().ok_or_else(||"Abgebrochen.".to_string()).and_then(|dir|{
                let path=dir.join("survey.retake.json");
                protokoll::neu(&path,&serde_json::to_vec_pretty(&self).map_err(|e|e.to_string())?)?;
                Ok("Auf dem Telefon im selben Aufnahmeprojekt „Nachmessauftrag öffnen“ wählen.".to_string())
            }).unwrap_or_else(|e|e);
            ui.data_mut(|d|d.insert_temp(key,status))
        }
        if let Some(text) = ui.data(|d| d.get_temp::<String>(key)) {
            ui.label(text);
        }
    }
}
impl Item {
    pub(super) fn mobile_sill(
        &self,
        n: usize,
        m: &mobil::Mobil,
        run: Option<&Run>,
    ) -> Resultat<Auftrag> {
        let o = self.holes.get(n).ok_or("Fenster fehlt.")?;
        let active = m.active().ok_or("Aufnahmeprojekt und Ort wählen.")?;
        if o.kind != "Fenster"
            || self.old_base.is_some()
            || self.correcting
            || !self.pending.is_empty()
        {
            return Err("Vor der Nachmessung Fenster und aktuellen Messstand bestimmen.".into());
        }
        if let Some(r) = run {
            m.verify_files(&r.files)?;
            if mobil::room(&r.files)
                .is_some_and(|p| p != (active.data.id.as_str(), m.room.as_str()))
            {
                return Err("Der aktive Aufnahmeort gehört nicht zu diesem Bauteil.".into());
            }
        }
        let target = if o.target.is_empty() {
            &o.id
        } else {
            &o.target
        };
        let identity = sha(&(
            &self.run,
            &self.id,
            &self.target,
            &self.level,
            &self.geom,
            &o.id,
            &o.target,
            o.rect[0],
            o.rect[2],
            o.rect[3],
        ));
        Auftrag::new(m, target, &identity, "sill")
    }
    pub(super) fn retake(
        &self,
        n: usize,
        ui: &mut Ui,
        m: &mobil::Mobil,
        run: Option<&Run>,
    ) -> Option<Pair> {
        if m.empty() {
            return None;
        }
        match self.mobile_sill(n, m, run) {
            Err(e) => {
                ui.colored_label(crate::design::WARNUNG, e);
            }
            Ok(job) => {
                ui.label(m.location());
                job.save(ui);
                match job.pair(m) {
                    Err(e) => {
                        ui.colored_label(crate::design::WARNUNG, e);
                    }
                    Ok(Some(pair)) if self.holes[n].sill.as_ref() != Some(&pair) => {
                        let text = format!(
                            "Messung {} mm · Kontrolle {} mm · {} und {}",
                            pair.value.mm?,
                            pair.control.mm?,
                            pair.value.source,
                            pair.control.source
                        );
                        ui.label(text);
                        if ui.button("Beide Mobilbelege zur Prüfung laden").clicked() {
                            return Some(pair);
                        }
                    }
                    _ => {}
                }
            }
        }
        None
    }
}

impl Item {
    pub(super) fn check_sill_target(
        &self,
        n: usize,
        m: &mobil::Mobil,
        run: Option<&Run>,
        pair: &Pair,
    ) -> Resultat<()> {
        if [&pair.value, &pair.control]
            .iter()
            .any(|r| r.mobile.as_ref().is_some_and(marked))
        {
            let source = pair.value.mobile.as_ref().ok_or("Das Mobilmaß fehlt.")?;
            let context = m.context(source)?;
            let job = self.mobile_sill(n, &context, run)?;
            if job.pair(&context)?.as_ref() != Some(pair) {
                return Err(
                    "Diese Mobilbelege gehören zu einem anderen Fenster oder Aufnahmestand.".into(),
                );
            }
        }
        Ok(())
    }
}
