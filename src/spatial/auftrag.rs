//! Offline-Nachmessung. Der Auftrag enthält keine Geometrie, Pfade oder Sollwerte.
//! Seine Kennung stellt nur den fachlichen Bezug her. Sie ersetzt keinen Messbeleg.
mod blick;
pub(super) use blick::Blick;
mod messbuch;
mod planfenster;
use super::feld::Pair;
use super::*;
use crate::aufnahme::{Measure, Role};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Auftrag {
    #[serde(skip)]
    hinweis: Option<(Blick, String)>,
    #[serde(skip)]
    quelle: Option<(PathBuf, crate::plan::Bezug)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    locator: Option<Position>,
    #[serde(skip_serializing_if = "Option::is_none")]
    viewpoint: Option<Standpunkt>,
    schema_version: &'static str,
    project_id: String,
    area_id: String,
    source_revision: u64,
    task_id: String,
    object_id: String,
    property: &'static str,
}

/// Vorschlag relativ zum Blick auf die Öffnung. Bleibt getrennt von
/// Wandrichtung, Messkoordinaten, Belegen und der Auftragskennung.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Serialize)]
enum Standpunkt {
    #[serde(rename = "left")]
    Links,
    #[serde(rename = "right")]
    Rechts,
    #[serde(rename = "both")]
    Beide,
}
impl Standpunkt {
    fn kurz(self) -> &'static str {
        match self {
            Self::Links => "Von links",
            Self::Rechts => "Von rechts",
            Self::Beide => "Von beiden Seiten",
        }
    }
    fn text(self) -> &'static str {
        match self{
            Self::Links=>"Das Fenster von links fotografieren. Brüstung und Fertigfußboden zusammen zeigen.",
            Self::Rechts=>"Das Fenster von rechts fotografieren. Brüstung und Fertigfußboden zusammen zeigen.",
            Self::Beide=>"Das Fenster von links und von rechts fotografieren. Brüstung und Fertigfußboden zusammen zeigen.",
        }
    }
}

pub(super) fn sprung(p: &Plan, wand: &Item, id: &str) -> Id {
    Id::new(("survey-sill-focus", &p.bezug.digest, &wand.id, id))
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Position {
    wall_id: String,
    from_start: usize,
    count: usize,
}

pub(super) fn kennung(object: &str) -> bool {
    !(object.trim() != object
        || object.is_empty()
        || object.chars().count() > 100
        || object
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')))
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
        if !kennung(object) {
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
            quelle: None,
            hinweis: None,
            viewpoint: None,
            locator: None,
            schema_version: "kionov.survey-retake/1",
            project_id,
            area_id,
            source_revision: s.data.revision,
            task_id,
            object_id: object.into(),
            property,
        })
    }
    // Nur eine eindeutige Reihenfolge. Die Skizze gibt weder Wandmaße
    // noch die Lage von Öffnungen in einem fremden Koordinatensystem weiter.
    fn fensterfolge<'a>(
        &mut self,
        wall: &str,
        length: f64,
        windows: impl Iterator<Item = (&'a str, f64, f64)>,
    ) {
        if !kennung(wall) || !length.is_finite() || length <= 0. {
            return;
        }
        let mut reihe = windows.take(65).collect::<Vec<_>>();
        let mut ids = BTreeSet::new();
        if reihe.len() > 64
            || reihe.iter().any(|&(id, a, b)| {
                !ids.insert(id)
                    || !a.is_finite()
                    || !b.is_finite()
                    || a < -1e-6
                    || b > length + 1e-6
                    || b - a < 1e-6
            })
        {
            return;
        }
        reihe.sort_by(|a, b| a.1.total_cmp(&b.1));
        if reihe.windows(2).any(|p| p[1].1 < p[0].2 - 1e-6) {
            return;
        }
        let Some(n) = reihe.iter().position(|(id, _, _)| *id == self.object_id) else {
            return;
        };
        self.schema_version = "kionov.survey-retake/2";
        self.locator = Some(Position {
            wall_id: wall.into(),
            from_start: n + 1,
            count: reihe.len(),
        });
    }
    pub(in crate::spatial) fn ohne_folge(&self) -> Self {
        Self {
            schema_version: "kionov.survey-retake/1",
            locator: None,
            viewpoint: None,
            ..self.clone()
        }
    }

    fn mit_standpunkt(mut self, ort: Option<Standpunkt>) -> Self {
        self.viewpoint = ort;
        self.schema_version = if ort.is_some() {
            "kionov.survey-retake/3"
        } else if self.locator.is_some() {
            "kionov.survey-retake/2"
        } else {
            "kionov.survey-retake/1"
        };
        self
    }
    pub(super) fn vorschlag(&mut self, code: &str) -> Resultat<&'static str> {
        let p = match code {
            "left" => Standpunkt::Links,
            "right" => Standpunkt::Rechts,
            "both" => Standpunkt::Beide,
            _ => return Err("Von welcher Seite soll das Fenster fotografiert werden?".into()),
        };
        *self = self.clone().mit_standpunkt(Some(p));
        Ok(p.text())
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
    pub(crate) fn save(&self, ui: &mut Ui, s: &Survey) {
        self.speichern(
            ui,
            self.hinweis.as_ref().and_then(|(_, key)| s.runs.get(key)),
        );
    }
    fn speichern(&self, ui: &mut Ui, lauf: Option<&Run>) {
        let key = ui.id().with((
            "retake",
            &self.task_id,
            self.source_revision,
            self.viewpoint,
        ));
        ui.label(crate::sprache::satz!(
            "{} · Mobil R{} · {}",
            self.object_id,
            self.source_revision,
            &self.task_id[..8]
        ));
        let mut mit_folge = ui
            .data(|d| d.get_temp::<bool>(key.with("folge")))
            .unwrap_or(true);
        if let Some(position) = &self.locator {
            ui.label(crate::sprache::satz!(
                "Wand {} · Fenster {} von {} ab A",
                position.wall_id,
                position.from_start,
                position.count
            ));
            if ui
                .checkbox(
                    &mut mit_folge,
                    crate::sprache::t("Fensterfolge beilegen (Mobil ab 0.3)"),
                )
                .changed()
            {
                ui.data_mut(|d| d.insert_temp(key.with("folge"), mit_folge));
            }
        }
        if let Some((blick, _)) = &self.hinweis {
            ui.label(blick.grund());
        }
        let ort = key.with("blick");
        let mut blick = ui
            .data(|d| d.get_temp::<Option<Standpunkt>>(ort))
            .unwrap_or(self.viewpoint);
        let text =
            |x: Option<Standpunkt>| crate::sprache::t(x.map_or("Keine Vorgabe", Standpunkt::kurz));
        ui.label(crate::sprache::t("Standpunkt beim Blick auf das Fenster"));
        ComboBox::from_id_salt(ort)
            .selected_text(text(blick))
            .show_ui(ui, |ui| {
                for w in [
                    None,
                    Some(Standpunkt::Links),
                    Some(Standpunkt::Rechts),
                    Some(Standpunkt::Beide),
                ] {
                    ui.selectable_value(&mut blick, w, text(w));
                }
            });
        ui.data_mut(|d| d.insert_temp(ort, blick));
        if let Some(a) = blick {
            ui.label(crate::sprache::t(a.text()));
            ui.small(crate::sprache::t(
                "Aufnahmehinweis für Mobil ab 0.3. Wandrichtung und Maße bleiben gleich.",
            ));
        }
        if ui.button(crate::sprache::t("Nachmessauftrag fürs Telefon speichern …"))
            .on_hover_text(crate::sprache::t("Lokale JSON-Datei mit Auftrags-, Orts- und Bauteilkennung. Ohne Fotos, Maße oder Passphrase. Vertraulich übertragen.")).clicked(){
            let status=rfd::FileDialog::new().pick_folder().ok_or_else(||"Abgebrochen.".to_string()).and_then(|dir|{
                let path=dir.join("survey.retake.json");
                let job=if mit_folge {self.clone()}else{self.ohne_folge()};
                job.mit_standpunkt(blick).schreiben(&path,lauf)?;
                Ok("Auf dem Telefon im selben Aufnahmeprojekt „Nachmessauftrag öffnen“ wählen.".to_string())
            }).unwrap_or_else(|e|e);
            ui.data_mut(|d|d.insert_temp(key,status))
        }
        if let Some(text) = ui.data(|d| d.get_temp::<String>(key)) {
            ui.label(crate::sprache::meldung(text));
        }
    }
}
impl Item {
    pub(super) fn mobile_sill(
        &self,
        n: usize,
        m: &mobil::Mobil,
        run: Option<&Run>,
        p: &Plan,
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
        if !o.target.is_empty() {
            let (auftrag, wand) = Auftrag::planfenster(m, p, &o.target)?;
            if self.target != wand.token || p.ebenen.get(wand.geschoss) != Some(&self.level) {
                return Err(
                    "Auftrag und Wandbezug des PLAN-Fensters stimmen nicht überein.".into(),
                );
            }
            return Ok(auftrag.mit_befund(self, n, run));
        }
        let target = &o.id;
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
        Ok(Auftrag::new(m, target, &identity, "sill")?.mit_befund(self, n, run))
    }
    pub(super) fn retake(
        &self,
        n: usize,
        ui: &mut Ui,
        m: &mobil::Mobil,
        run: Option<&Run>,
        p: &Plan,
    ) -> Option<Pair> {
        if m.empty() {
            return None;
        }
        match self.mobile_sill(n, m, run, p) {
            Err(e) => {
                ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(e));
            }
            Ok(job) => {
                ui.label(m.location());
                job.speichern(ui, run);
                match job.pair(m) {
                    Err(e) => {
                        ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(e));
                    }
                    Ok(Some(pair)) if self.holes[n].sill.as_ref() != Some(&pair) => {
                        let text = crate::sprache::satz!(
                            "Messung {} mm · Kontrolle {} mm · {} und {}",
                            pair.value.mm?,
                            pair.control.mm?,
                            pair.value.source,
                            pair.control.source
                        );
                        ui.label(text);
                        if ui
                            .button(crate::sprache::t("Beide Mobilbelege zur Prüfung laden"))
                            .clicked()
                        {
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
        p: &Plan,
        pair: &Pair,
    ) -> Resultat<()> {
        if [&pair.value, &pair.control]
            .iter()
            .any(|r| r.mobile.as_ref().is_some_and(marked))
        {
            let source = pair.value.mobile.as_ref().ok_or("Das Mobilmaß fehlt.")?;
            let context = m.context(source)?;
            let job = self.mobile_sill(n, &context, run, p)?;
            if job.pair(&context)?.as_ref() != Some(pair) {
                return Err(
                    "Diese Mobilbelege gehören zu einem anderen Fenster oder Aufnahmestand.".into(),
                );
            }
        }
        Ok(())
    }
}
