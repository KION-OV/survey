//! Räumliches Aufmaß. Messläufe bleiben getrennt von bearbeitbaren Objekten.
mod bildhinweis;
mod bildpunkt;
pub(crate) mod bruecke;
pub(crate) mod dialog;
mod fusion;
mod messbild;
mod raum;
mod station;
pub(crate) use messbild::Messbilder;
mod auftrag;
mod bestand;
mod empfang;
mod feld;
mod kamera;
mod messung;
mod mobil;
pub(crate) use mobil::Panel as Aufnahme;
mod nachtrag;
mod profilvergleich;
mod protokoll;
mod pruefstellen;
mod review;
mod rueckgabe;
mod verlauf;
use crate::{
    pilot::{worker, Pilot},
    plan::Plan,
    planauftrag,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex},
};

type Resultat<T> = Result<T, String>;
type Task = Arc<Mutex<Option<Resultat<Value>>>>;
type Stop = Arc<std::sync::atomic::AtomicBool>;
fn cancel(ui: &mut Ui, root: Id) -> bool {
    if ui.button(crate::sprache::t("Ergebnis verwerfen")).clicked() {
        ui.data_mut(|d| {
            d.remove::<Task>(root);
            d.insert_temp(
                root.with("message"),
                String::from("Abgebrochen. Keine Änderung übernommen."),
            );
        });
        return true;
    }
    false
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
struct RefPoint {
    #[serde(default)]
    label: String,
    group: usize,
    index: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    marks: Vec<bildpunkt::Marke>,
    target: [Option<f64>; 3],
    check: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
struct Group {
    key: String,
    metric: bool,
    size: usize,
    sample: Vec<[f64; 4]>,
    #[serde(flatten)]
    info: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
struct Capture {
    groups: Vec<Group>,
    files: Vec<Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
struct Detection {
    #[serde(default)]
    quality: Value,
    kind: String,
    geom: [f64; 7],
    holes: Vec<[f64; 4]>,
    error: f64,
    evidence: Value,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
struct Fit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    auswahl: Option<BTreeSet<usize>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    slopes: Vec<bestand::Incline>,
    registration: Vec<Value>,
    passed: bool,
    preview: Vec<[f64; 4]>,
    items: Vec<Detection>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
struct Hole {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sill: Option<feld::Pair>,
    #[serde(default)]
    control: messung::Opening,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    target: String,
    #[serde(default)]
    locked: bool,
    #[serde(default)]
    evidence: String,
    id: String,
    kind: String,
    rect: [f64; 4],
    confirmed: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
struct Item {
    #[serde(default)]
    vergleich: profilvergleich::Vergleich,
    #[serde(default)]
    correcting: bool,
    #[serde(default)]
    proof: review::Proof,
    #[serde(default)]
    old_base: Option<Value>,
    id: String,
    level: String,
    kind: String,
    geom: [f64; 7],
    holes: Vec<Hole>,
    run: String,
    source: Detection,
    supplements: BTreeMap<String, Detection>,
    pending: BTreeMap<String, Detection>,
    locked: bool,
    edited: bool,
    accepted: bool,
    note: String,
    witness: String,
    target: String,
    checked: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
struct Run {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    field: Option<nachtrag::Form>,
    area: String,
    level: String,
    bounds: Option<[[f64; 3]; 2]>,
    origin: String,
    paths: Vec<PathBuf>,
    files: Vec<Value>,
    groups: Vec<Value>,
    registration: Vec<Value>,
    limit: f64,
    resolution: f64,
    witness: String,
    consent: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Survey {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    parts: Vec<bestand::Part>,
    #[serde(default)]
    part: usize,
    #[serde(default, skip_serializing_if = "mobil::Mobil::empty")]
    mobil: mobil::Mobil,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    etagen: BTreeMap<String, mobil::Abschnitt>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    empfang: Vec<empfang::Beleg>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    aufmassquellen: BTreeMap<String, PathBuf>,
    // Nur die PLAN-Teilmenge. Messobjekte und IFC-Auswahl bleiben vollständig.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    zurueckgestellt: BTreeMap<String, verlauf::Zurueckgestellt>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    fruehere_ziele: BTreeMap<String, String>,
    #[serde(default)]
    window: [f64; 2],
    #[serde(default)]
    follow: String,
    #[serde(default)]
    follow_face: usize,
    #[serde(default)]
    migration: Option<Value>,
    pub detail: bool,
    #[serde(default)]
    applied: BTreeMap<String, Vec<Item>>,
    crop: bool,
    bounds: [[f64; 3]; 2],
    previous: BTreeMap<String, Vec<Item>>,
    area: String,
    level: String,
    origin: String,
    consent: bool,
    unit: String,
    #[serde(default)]
    planes: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    same_lens: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kamera: Option<kamera::Eingabe>,
    paths: Vec<PathBuf>,
    capture: Capture,
    refs: Vec<RefPoint>,
    #[serde(default)]
    distances: Vec<messung::Distance>,
    limit: f64,
    resolution: f64,
    #[serde(default)]
    form: nachtrag::Form,
    fit: Fit,
    witness: String,
    runs: BTreeMap<String, Run>,
    items: Vec<Item>,
    seq: u64,
    selected: usize,
    request: Option<Value>,
    prompt: String,
    proposal: Value,
}
fn sha(v: &impl Serialize) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(v).unwrap()))
}
fn current(p: &Plan) -> Resultat<()> {
    if let Some(path) = &p.path {
        if Plan::oeffnen(path, &false.into())?.bezug != p.bezug {
            return Err("PLAN geändert. Stand neu öffnen und einpassen.".into());
        }
    } else if !p.bezug.beispiel {
        return Err("PLAN-Quelle fehlt.".into());
    }
    Ok(())
}
fn arbeitsmodell(p: &Plan) -> bool {
    p.path.is_none()
        && !p.bezug.beispiel
        && !p.bezug.projekt_id.is_empty()
        && p.bezug.digest == format!("survey/1/{}", p.bezug.projekt_id)
}
#[cfg(test)]
pub(crate) fn verify_binding(p: &Plan) {
    let request = bind(p).unwrap();
    assert_eq!(request["focus"][0], "item/1");
    let result = planauftrag::rueckgabe(
        &request,
        &p.bezug.digest,
        json!({"items":[{"target":"item/1"}]}),
    )
    .unwrap();
    assert_eq!(result["result"]["undoRef"], "test-01");
    assert_eq!(result["result"]["type"], "survey.candidates");
    let mut wrong = request.clone();
    wrong["operationId"] = json!("changed");
    assert!(planauftrag::rueckgabe(&wrong, &p.bezug.digest, json!({"items":[]})).is_err());
}
fn bind(p: &Plan) -> Resultat<Value> {
    current(p)?;
    if p.bezug.beispiel {
        return Err("Echten PLAN-Stand öffnen.".into());
    }
    let b = &p.bezug;
    let r = planauftrag::auftrag("survey", &b.projekt_id, &b.revision, &b.digest)?;
    Focus::resolve(p, &r)?;
    Ok(r)
}

// Store only the original request in the draft. Resolve it against the open
// snapshot for display and again after re-reading PLAN before export.
#[derive(Default)]
struct Focus {
    levels: BTreeSet<usize>,
    objects: BTreeMap<String, usize>,
}
impl Focus {
    fn resolve(p: &Plan, request: &Value) -> Resultat<Self> {
        let mut result = Self::default();
        for entry in request["focus"].as_array().ok_or("Auftragsfokus fehlt.")? {
            let key = entry
                .as_str()
                .filter(|v| !v.trim().is_empty())
                .ok_or("Leere Fokuskennung.")?;
            let mut candidates = p
                .teile
                .iter()
                .filter(|o| o.token == key)
                .map(|v| (v.geschoss, true))
                .chain(
                    p.ebenen
                        .iter()
                        .enumerate()
                        .filter(|(_, name)| name.as_str() == key)
                        .map(|(ix, _)| (ix, false)),
                )
                .chain(
                    p.hoehen
                        .geschosse
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| e.storey.as_deref() == Some(key))
                        .map(|(ix, _)| (ix, false)),
                );
            let (ix, object) = candidates
                .next()
                .ok_or_else(|| format!("Fokus {key} fehlt im PLAN-Stand."))?;
            let name = p.ebenen.get(ix).ok_or("Geschoss des Auftrags fehlt.")?;
            if candidates.next().is_some() || p.ebene(name).is_none() {
                return Err(format!(
                    "Fokus {key} oder zugehöriges Geschoss ist mehrdeutig."
                ));
            }
            if object {
                result.objects.insert(key.to_owned(), ix);
            } else {
                result.levels.insert(ix);
            }
        }
        Ok(result)
    }
    fn unrestricted(&self) -> bool {
        self.levels.is_empty() && self.objects.is_empty()
    }
    fn check(&self, p: &Plan, i: &Item) -> Resultat<()> {
        if p.ebene(&i.level).is_none() {
            return Err(format!("{} · Geschoss fehlt oder ist mehrdeutig.", i.id));
        }
        let same = |ix: &usize| p.ebenen.get(*ix) == Some(&i.level);
        if self.unrestricted()
            || self.levels.iter().any(same)
            || self.objects.get(&i.target).is_some_and(same)
        {
            Ok(())
        } else {
            Err(format!(
                "{} · {} liegt außerhalb des PLAN-Auftrags.",
                i.id, i.level
            ))
        }
    }
    // Ältere Aufträge können Geschossnamen enthalten. Der CAD-Empfänger
    // akzeptiert im Fokus ausschließlich echte Wand- und Geschosstoken.
    fn cad(&self, p: &Plan, i: &Item, request: &Value) -> Resultat<()> {
        self.check(p, i)?;
        let storey = p.ebene(&i.level).and_then(|e| e.storey.as_deref());
        if self.unrestricted()
            || request["focus"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .any(|id| (!i.target.is_empty() && id == i.target) || Some(id) == storey)
        {
            return Ok(());
        }
        Err(format!("{} · Für die CAD-Übernahme in PLAN einen Auftrag mit Wand- oder Geschosskennung wählen. Der Geschossname allein reicht nicht.", i.id))
    }
    fn show(&self, ui: &mut Ui, p: &Plan, level: &str) {
        if self.unrestricted() {
            ui.label(crate::sprache::t("Entwurfsauftrag für das gesamte Modell."));
            return;
        }
        for &ix in &self.levels {
            let mut text = format!("Geschoss · {}", p.ebenentext(ix));
            if let Some(key) = p.hoehen.geschosse.get(ix).and_then(|e| e.storey.as_ref()) {
                text.push_str(&format!(" · {key}"));
            }
            ui.label(crate::sprache::meldung(text));
        }
        for (key, ix) in &self.objects {
            if let Some(obj) = p.index(key) {
                ui.label(format!("{} · {}", p.teile[obj].label(), p.ebenentext(*ix)));
            }
        }
        if level.is_empty() {
            ui.label(crate::sprache::t("Aufnahmegeschoss auswählen."));
        } else if p.ebene(level).is_none()
            || !self
                .levels
                .iter()
                .chain(self.objects.values())
                .any(|ix| p.ebenen[*ix] == level)
        {
            ui.colored_label(
                crate::design::WARNUNG,
                crate::sprache::t(
                    "Das gewählte Aufnahmegeschoss gehört nicht eindeutig zum Auftrag.",
                ),
            );
        } else if !self.levels.iter().any(|ix| p.ebenen[*ix] == level) {
            ui.label(crate::sprache::t(
                "Für dieses Geschoss gilt der Auftrag nur für die genannten Zielobjekte.",
            ));
        } else {
            ui.label(crate::sprache::t(
                "Das gewählte Aufnahmegeschoss gehört zum Auftrag.",
            ));
        }
    }
}
impl Item {
    fn plan_shot(&mut self) {
        let [x, y, z, theta, w, h, _] = self.geom;
        let (s, c) = theta.to_radians().sin_cos();
        let (u, v) = self.holes.first().map_or((w / 2., h / 2.), |o| {
            (o.rect[0], o.rect[1] + o.rect[3] / 2.)
        });
        let offset = (w / 2.).clamp(1., 4.);
        self.proof.station = Some([x + u * c + s * offset, y + u * s - c * offset, z + v]);
    }
    fn plan_ready(&self, p: &Plan) -> Resultat<()> {
        if self
            .holes
            .iter()
            .any(|h| !matches!(h.kind.as_str(), "Fenster" | "Tür"))
        {
            return Err("Für PLAN jede Öffnung als Tür oder Fenster bestimmen.".into());
        }
        if self.kind != "Wand" || self.geom[6] <= 0. {
            return Err(format!(
                "{} · PLAN übernimmt nur Wände mit nachgewiesener Dicke. Decken separat prüfen.",
                self.id
            ));
        }
        review::check_height(self, p)
    }
    fn valid(&self, p: &Plan, ifc: bool) -> Resultat<()> {
        if self.old_base.is_some() {
            return Err("Frühere Revision. Erst neu einpassen und ausdrücklich zuordnen.".into());
        }
        let [x, y, z, angle, w, h, t] = self.geom;
        if ![x, y, z, angle, w, h, t]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 100000.)
            || w <= 0.
            || h <= 0.
            || t < 0.
            || !p.ebenen.contains(&self.level)
            || !matches!(self.kind.as_str(), "Wand" | "Decke")
        {
            return Err("Geometrie oder Geschoss prüfen.".into());
        }
        if !self.target.is_empty()
            && !p.teile.iter().any(|o| {
                o.token == self.target && o.art == self.kind && p.ebenen[o.geschoss] == self.level
            })
        {
            return Err("PLAN-Bezug passt nicht zum Geschoss oder Typ.".into());
        }
        if !self.checked || self.witness.trim().is_empty() {
            return Err("Umriss und Messbeleg prüfen.".into());
        }
        review::association(self, p)?;
        review::proof(self)?;
        messung::check(self)?;
        if let Some(id) = self.source.quality["manual"]["reference"].as_str() {
            if [&self.proof.reference, &self.proof.depth_control]
                .into_iter()
                .chain(self.holes.iter().map(|h| &h.control.reference))
                .any(|s| s.trim().to_lowercase() == id.trim().to_lowercase())
            {
                return Err(
                    "Feldaufmaß und unabhängige Kontrolle brauchen getrennte Kennungen.".into(),
                );
            }
        }
        if self.correcting {
            return Err("Korrektur der Einpassung noch offen.".into());
        }
        if ifc && t <= 0. {
            return Err("Dicke fehlt für IFC.".into());
        }
        for (i, hole) in self.holes.iter().enumerate() {
            let [u, v, a, b] = hole.rect;
            if self.kind != "Wand"
                || !hole.confirmed
                || !hole.rect.iter().all(|v| v.is_finite())
                || u < 0.
                || v < 0.
                || a <= 0.
                || b <= 0.
                || u + a > w + 1e-8
                || v + b > h + 1e-8
            {
                return Err("Öffnung belegen oder entfernen. Grenzen prüfen.".into());
            }
            for other in &self.holes[..i] {
                let [l, s, c, d] = other.rect;
                if u < l + c && l < u + a && v < s + d && s < v + b {
                    return Err("Öffnungen überlappen.".into());
                }
            }
        }
        Ok(())
    }
    fn set(&mut self, axis: usize, value: f64) -> Resultat<()> {
        if self.locked
            || axis > 6
            || !value.is_finite()
            || value.abs() > 100000.
            || (axis >= 4 && value <= 0.)
        {
            return Err("Korrektur gesperrt oder unzulässig".into());
        }
        self.geom[axis] = value;
        self.changed();
        Ok(())
    }
    fn changed(&mut self) {
        self.edited = true;
        self.checked = false;
        self.accepted = false;
    }
}
impl Run {
    fn passpunkte(&self) -> Resultat<()> {
        if self.registration.is_empty()
            || self.groups.len() != self.registration.len()
            || self.limit <= 0.
        {
            return Err("Messlauf unvollständig".into());
        }
        let mut roles = BTreeMap::new();
        for (r, group) in self.registration.iter().zip(&self.groups) {
            messung::verify(r, self.limit)?;
            kamera::pruefen(group, &self.files)?;
            bildpunkt::pruefen(r, group, &self.files)?;
            let errors = r["errors"].as_array().ok_or("Restfehler fehlen")?;
            let mut ids = BTreeSet::new();
            let mut fit = 0;
            let mut control = 0;
            for e in errors {
                if !e["check"].is_boolean()
                    || e["index"].as_u64().is_some_and(|i| {
                        !ids.insert(i) || group["size"].as_u64().is_some_and(|n| i >= n)
                    })
                    || e["residual"]
                        .as_f64()
                        .is_none_or(|v| v < 0. || v > self.limit)
                {
                    return Err("Kontrolle doppelt oder außerhalb der Grenze".into());
                }
                let label = e["label"].as_str().unwrap_or("").trim().to_lowercase();
                if label.is_empty()
                    || roles
                        .insert(label, e["check"] == true)
                        .is_some_and(|check| check != (e["check"] == true))
                {
                    return Err(
                        "Kennungen für Passpunkte und Kontrollen müssen getrennt sein.".into(),
                    );
                }
                if e["check"] == true {
                    control += 1
                } else {
                    fit += 1
                }
            }
            if fit < 3 || control < 1 {
                return Err("Unabhängige Kontrolle fehlt".into());
            }
        }
        Ok(())
    }
    fn verify(&self) -> Resultat<()> {
        if let Some(f) = &self.field {
            return f.verify(self);
        }
        if self.registration.is_empty()
            || self.groups.len() != self.registration.len()
            || self.limit <= 0.
            || self.files.is_empty()
            || !self.consent
            || self.witness.trim().is_empty()
        {
            return Err("Messlauf unvollständig".into());
        }
        self.passpunkte()?;
        let mut seen = BTreeSet::new();
        for path in &self.paths {
            let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
            let mut hash = Sha256::new();
            std::io::copy(&mut f, &mut hash).map_err(|e| e.to_string())?;
            let fingerprint = format!("{:x}", hash.finalize());
            if let Some(basis) = self
                .files
                .iter()
                .find(|f| f["sha"] == fingerprint)
                .and_then(|f| f.get("basis"))
            {
                let mut name = path.file_stem().ok_or("Dateiname fehlt")?.to_owned();
                name.push("_polygon_0.json");
                let sidecar = path.with_file_name(name);
                if std::fs::metadata(&sidecar)
                    .map_err(|e| e.to_string())?
                    .len()
                    > 65536
                {
                    return Err("Ebenenbeschreibung zu groß".into());
                }
                let bytes = std::fs::read(sidecar).map_err(|e| e.to_string())?;
                if basis["sha"] != format!("{:x}", Sha256::digest(bytes)) {
                    return Err("Ebenenbezug geändert. Neu einpassen.".into());
                }
            }
            seen.insert(fingerprint);
        }
        let wanted = self
            .files
            .iter()
            .filter_map(|f| f["sha"].as_str().map(str::to_owned))
            .collect::<BTreeSet<_>>();
        if seen != wanted || wanted.len() != self.files.len() {
            return Err("Aufnahmen fehlen oder wurden verändert.".into());
        }
        Ok(())
    }
}
impl Survey {
    pub fn reset_selection(&mut self) {
        self.capture = Default::default();
        self.paths.clear();
        self.refs.clear();
        self.distances.clear();
        self.fit = Default::default();
        self.consent = false;
        self.proposal = Value::Null;
    }
    fn focus(&self) -> Option<Value> {
        self.items
            .iter()
            .find(|i| {
                i.id == self.follow && i.kind == "Wand" && !i.correcting && i.old_base.is_none()
            })
            .map(|i| json!({"id":i.id,"geom":i.geom,"level":i.level,"run":i.run}))
    }
    fn focus_valid(&self) -> bool {
        let Some(stored) = self.fit.registration.first().and_then(|r| r.get("focus")) else {
            return true;
        };
        self.focus().is_some_and(|target| {
            ["id", "geom", "level", "run"]
                .iter()
                .all(|&key| stored[key] == target[key])
        })
    }
    pub fn ready(&self) -> bool {
        self.consent
            && self.focus_valid()
            && self.mobil.verify_files(&self.capture.files).is_ok()
            && self
                .mobil
                .check_lines(&self.fit.registration, self.limit)
                .is_ok()
            && self.fit.passed
            && !self.fit.registration.is_empty()
            && self.fit.registration.len() == self.capture.groups.len()
            && self.items.iter().filter(|i| i.correcting).all(|i| {
                i.id == self.follow
                    && i.pending.is_empty()
                    && self
                        .runs
                        .get(&i.run)
                        .is_some_and(|run| self.matches_capture(run))
            })
            && (self.follow.is_empty()
                || self.fit.items.get(self.follow_face).is_some_and(|d| {
                    self.items.iter().any(|i| {
                        i.id == self.follow
                            && i.kind == d.kind
                            && i.level == self.level
                            && !self
                                .runs
                                .get(&i.run)
                                .is_some_and(|r| mobil::conflicting_room(r, &self.capture.files))
                    })
                }))
            && !self.fit.items.is_empty()
            && self.auswahl_bereit()
            && !self.witness.trim().is_empty()
            && !self.area.trim().is_empty()
            && !self.level.is_empty()
    }
    pub fn advice(&self) -> String {
        if self
            .items
            .iter()
            .find(|i| i.id == self.follow)
            .and_then(|i| self.runs.get(&i.run))
            .is_some_and(|r| mobil::conflicting_room(r, &self.capture.files))
        {
            return "Die Nachmessung gehört zu einem anderen mobilen Ort. Ort oder Bauteil neu wählen.".into();
        }
        if self.follow.is_empty()
            && self.fit.passed
            && self.fit.auswahl.as_ref().is_some_and(|s| s.is_empty())
            && !self.fit.items.is_empty()
        {
            return "Im Modell oder in der Liste die gewünschten Flächen für den Entwurf auswählen.".into();
        }
        if self.ready() {
            return format!(
                "{} Flächen erkannt. Lücken sind ungeprüft. Geschützte Kanten bleiben erhalten.",
                if self.follow.is_empty() {
                    self.fit
                        .auswahl
                        .as_ref()
                        .map_or(self.fit.items.len(), BTreeSet::len)
                } else {
                    1
                }
            );
        }
        if !self.fit.registration.is_empty() && !self.fit.passed {
            return "Restfehler über der Grenze. Kontrollpunkte und Einheit prüfen.".into();
        }
        if let Some(i) = self.items.get(self.selected) {
            if i.geom[6] == 0. {
                return format!(
                    "{} · Dicke offen. Gegenfläche oder Laibung am markierten Bauteil messen.",
                    i.id
                );
            }
            if !i.checked {
                return format!(
                    "{} · Umriss und Öffnungen mit dem Original abgleichen.",
                    i.id
                );
            }
        }
        "Je Gruppe drei verteilte Passpunkte und eine unabhängige Kontrolle in PLAN-Metern zuordnen.".into()
    }
    pub fn counts(&self) -> (usize, usize) {
        (
            self.capture.groups.len(),
            self.items.iter().map(|i| 1 + i.holes.len()).sum(),
        )
    }
    pub fn apply(&mut self) {
        if !self.ready() {
            return;
        }
        let lauf = self.fit_run();
        if lauf.passpunkte().is_err() {
            self.fit.passed = false;
            return;
        }
        if self.follow.is_empty() && self.fit.auswahl.is_some() {
            self.teil_laden(lauf);
        } else {
            self.commit_run(lauf);
        }
    }
    fn fit_run(&self) -> Run {
        let mut groups = Vec::new();
        for group in &self.capture.groups {
            let mut g = serde_json::to_value(group).unwrap();
            g.as_object_mut().unwrap().remove("sample");
            groups.push(g)
        }
        Run {
            field: None,
            level: self.level.clone(),
            bounds: self.crop.then_some(self.bounds),
            area: self.area.clone(),
            paths: self.paths.clone(),
            files: self.capture.files.clone(),
            groups,
            origin: self.origin.clone(),
            registration: self.fit.registration.clone(),
            limit: self.limit,
            resolution: self.resolution,
            witness: self.witness.clone(),
            consent: self.consent,
        }
    }
    fn commit_run(&mut self, run: Run) {
        let key = sha(&run);
        if !self.follow.is_empty() {
            let index = self.items.iter().position(|i| i.id == self.follow).unwrap();
            let item = &mut self.items[index];
            if (item.run != key || item.old_base.is_some())
                && !item.supplements.contains_key(&key)
                && !item.pending.contains_key(&key)
            {
                self.previous
                    .entry(key.clone())
                    .or_default()
                    .push(item.clone());
                item.pending
                    .insert(key.clone(), self.fit.items[self.follow_face].clone());
                item.accepted = false;
                self.runs.insert(key, run);
                self.selected = index;
            }
            self.follow.clear();
            self.fit.items.clear();
            return;
        }
        if self.runs.contains_key(&key) {
            self.fit.items.clear();
            return;
        }
        let mut replaced = vec![];
        let mut matched = BTreeSet::new();
        self.proposal = Value::Null;
        for source in &self.fit.items {
            let old = self.items.iter().position(|i| {
                if source.quality.get("manual").is_some()
                    || run
                        .registration
                        .first()
                        .is_some_and(|r| r["selectedSurfaces"].is_array())
                {
                    return false;
                }
                let a = i.source.geom;
                let b = source.geom;
                !bruecke::zeichnungsbeleg(i)
                    && i.old_base.is_none()
                    && i.level == self.level
                    && self
                        .runs
                        .get(&i.run)
                        .is_some_and(|old| mobil::same_area(old, &run))
                    && i.kind == source.kind
                    && !matched.contains(&i.id)
                    && (0..3).all(|n| (a[n] - b[n]).abs() < 0.25)
                    && (a[3] - b[3]).abs() < 5.
                    && (a[4] - b[4]).abs() < 0.5
            });
            let id = if let Some(j) = old {
                let i = &mut self.items[j];
                matched.insert(i.id.clone());
                replaced.push(i.clone());
                i.pending.insert(key.clone(), source.clone());
                i.accepted = false;
                continue;
            } else {
                self.seq += 1;
                format!("S-{}-{}", &key[..10], self.seq)
            };
            let mut item = Item {
                id: id.clone(),
                level: self.level.clone(),
                kind: source.kind.clone(),
                geom: source.geom,
                proof: review::Proof {
                    unresolved: source.quality["unresolved"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default(),
                    ..Default::default()
                },
                source: source.clone(),
                run: key.clone(),
                ..Default::default()
            };
            for (j, rect) in source.holes.iter().enumerate() {
                item.holes.push(Hole {
                    id: format!("{id}/O{}", j + 1),
                    rect: *rect,
                    kind: "Öffnung".into(),
                    confirmed: false,
                    ..Default::default()
                });
            }
            matched.insert(id);
            if let Some(j) = old {
                self.items[j] = item;
            } else {
                self.items.push(item)
            }
        }
        self.previous.insert(key.clone(), replaced);
        self.runs.insert(key, run);
        self.fit.items.clear();
    }
    fn retract(&mut self, run: &str) {
        let mut replaced = self.previous.remove(run).unwrap_or_default();
        let applied = self.applied.remove(run).unwrap_or_default();
        for old in &replaced {
            if let Some(item) = self.items.iter_mut().find(|i| i.id == old.id) {
                if let Some(after) = applied.iter().find(|a| a.id == item.id) {
                    if item == after {
                        *item = old.clone();
                    } else {
                        for n in 0..7 {
                            if item.geom[n] == after.geom[n] {
                                item.geom[n] = old.geom[n]
                            }
                        }
                        if item.holes == after.holes {
                            item.holes = old.holes.clone();
                        }
                        if item.proof == after.proof {
                            item.proof = old.proof.clone();
                        }
                        if item.run == after.run {
                            item.run = old.run.clone();
                            item.source = old.source.clone();
                            item.old_base = old.old_base.clone();
                        }
                        item.supplements.remove(run);
                        item.changed();
                    }
                } else if item.pending.contains_key(run) {
                    let mut state = item.clone();
                    state.pending.remove(run);
                    state.accepted = old.accepted;
                    if state == *old {
                        *item = old.clone();
                    }
                }
            }
        }
        self.items
            .retain(|i| i.old_base.is_some() || i.run != run || i.edited || i.locked);
        replaced.retain(|old| !self.items.iter().any(|i| i.id == old.id));
        self.items.extend(replaced);
        for item in &mut self.items {
            item.pending.remove(run);
        }
        for older in self.previous.values_mut() {
            older.retain(|i| i.run != run);
        }
        if !self
            .items
            .iter()
            .any(|i| i.run == run || i.supplements.contains_key(run))
        {
            self.runs.remove(run);
            self.aufmassquellen.remove(run);
        }
        self.selected = 0;
        self.proposal = Value::Null;
    }
    fn package(&self, p: &Plan, ifc: bool) -> Resultat<Value> {
        let eigen = ifc && arbeitsmodell(p);
        if !eigen {
            current(p)?;
        }
        let selected = self.items.iter().filter(|i| i.accepted).collect::<Vec<_>>();
        if selected.is_empty() {
            return Err("Geprüfte Bauteile auswählen.".into());
        }
        let mut runs = BTreeMap::new();
        let mut ids = BTreeSet::new();
        let mut targets = BTreeSet::new();
        let mut elements = vec![];
        let mut opening_refs = BTreeSet::new();
        for (index, i) in selected.iter().enumerate() {
            if selected[..index].iter().any(|other| {
                review::duplicate(i, other, i.proof.tolerance.max(other.proof.tolerance))
            }) {
                return Err(format!(
                    "{} · Mehrfachkante mit ausgewählter Fläche prüfen.",
                    i.id
                ));
            }
        }
        for i in selected {
            for (n, h) in i.holes.iter().enumerate() {
                if let Some(pair) = &h.sill {
                    i.check_sill_target(n, &self.mobil, self.runs.get(&i.run), p, pair)?;
                    self.mobil.pruefe_paar(pair)?;
                    self.mobil.check_place(
                        self.runs.get(&i.run).map_or(&[], |r| r.files.as_slice()),
                        &[pair],
                    )?;
                }
            }
            bruecke::nachweis_pruefen(self, i)?;
            if !ifc {
                i.plan_ready(p).map_err(|e| format!("{} · {e}", i.id))?;
            }
            i.valid(p, ifc).map_err(|e| format!("{} · {e}", i.id))?;
            if !ids.insert(i.id.clone()) || (!i.target.is_empty() && !targets.insert(&i.target)) {
                return Err("Doppelter Objektbezug.".into());
            }
            for h in &i.holes {
                if !opening_refs.insert(h.control.reference.trim().to_lowercase()) {
                    return Err(format!(
                        "{} · Kontrollkennung bereits für eine andere Öffnung verwendet.",
                        h.id
                    ));
                }
                if !ids.insert(h.id.clone()) || (!h.target.is_empty() && !targets.insert(&h.target))
                {
                    return Err("Doppelte Öffnung".into());
                }
            }
            if !i.pending.is_empty() {
                return Err(format!("{} · Nachaufnahme zuerst abgleichen.", i.id));
            }
            for run_id in std::iter::once(&i.run).chain(i.supplements.keys()) {
                let active_run = self.runs.get(run_id).ok_or("Messlauf fehlt")?;
                review::evidence_check(i, active_run)?;
                if let Some(extra) = i.supplements.get(run_id).filter(|d| nachtrag::joint(d)) {
                    for entry in extra.evidence.as_array().into_iter().flatten() {
                        let link = entry["run"].as_str().ok_or("Messbezug fehlt")?;
                        if link != "new" && link != i.run && !i.supplements.contains_key(link) {
                            return Err("Früherer Messbezug geändert. Gemeinsame Auswertung zurücknehmen und neu prüfen.".into());
                        }
                    }
                }
                if run_id == &i.run {
                    if let Some(f) = &active_run.field {
                        f.check_item(i, active_run.limit)?;
                    }
                    if let Some(raw) = i.source.quality.get("manual") {
                        let f: nachtrag::Form = serde_json::from_value(raw.clone())
                            .map_err(|_| "Messgrundlage fehlt")?;
                        f.check_item(i, active_run.limit)?;
                    }
                }
                if runs.contains_key(run_id) {
                    continue;
                }
                let r = self.runs.get(run_id).ok_or("Messlauf fehlt")?;
                if sha(r) != *run_id {
                    return Err("Messlauf verändert".into());
                }
                self.mobil.verify_files(&r.files)?;
                self.mobil.check_lines(&r.registration, r.limit)?;
                self.mobil.pruefe_strecken(&r.registration)?;
                r.verify()?;
                let mut v = serde_json::to_value(r).unwrap();
                v.as_object_mut().unwrap().remove("paths");
                runs.insert(run_id.clone(), v);
            }
            // Erst alle Belege am vollständigen Objekt prüfen. Ausschließlich
            // die PLAN-Ausgabe darf geprüfte Öffnungen einzeln zurückstellen.
            let auswahl;
            let i = if ifc || self.zurueckgestellt.is_empty() {
                i
            } else {
                auswahl = self.plan_teil(i)?;
                &auswahl
            };
            let mut value = serde_json::to_value(i).unwrap();
            value.as_object_mut().unwrap().remove("vergleich");
            messung::annotate(i, &mut value);
            if !ifc {
                if let Some(e) = p.ebene(&i.level) {
                    value["levelReference"] = json!({"storey":e.storey,"slab":e.slab,"covering":e.covering,"finishedFloorM":e.z,"clearM":e.clear});
                    if i.kind == "Wand" {
                        value["levelReference"]["footResidualM"] =
                            json!(e.z.map(|z| i.geom[2] - z));
                        value["levelReference"]["measuredFootResidualM"] =
                            json!(e.z.map(|z| i.source.geom[2] - z));
                    }
                }
            }
            let t = i.geom[6];
            value["controlResidualsM"] = json!([
                i.geom[4] - i.proof.measured[0],
                i.geom[5] - i.proof.measured[1],
                (t > 0.).then_some(t - i.proof.measured[2])
            ]);
            value["thicknessM"] = json!((t > 0.).then_some(t));
            value["open"] = if t > 0. {
                json!([])
            } else {
                value["geom"][6] = Value::Null;
                json!(["thicknessM"])
            };
            value["source"]["geom"][6] = Value::Null;
            if t <= 0. {
                value["proof"]["measured"][2] = Value::Null;
            }
            if let Some(extra) = value["supplements"].as_object_mut() {
                for e in extra.values_mut() {
                    e["geom"][6] = Value::Null;
                }
            }
            for h in value["holes"].as_array_mut().unwrap() {
                h["host"] = json!(i.id)
            }
            elements.push(value);
        }
        let payload = json!({"previousBase":self.migration,"project":p.bezug.projekt_id,"base":p.bezug,"fixtureOnly":p.bezug.beispiel,"unit":"m","frame":if eigen{"SURVEY XYZ Z-up"}else{"PLAN XYZ Z-up"},"geometryFields":["x","y","z","angleDeg","width","heightOrSpan","thickness"],"items":elements,"runs":runs});
        if ifc {
            return Ok(payload);
        }
        let req = self.request.as_ref().ok_or("Bitte Auftrag verknüpfen.")?;
        if bind(p)? != *req {
            return Err("Auftrag veraltet".into());
        }
        let focus = Focus::resolve(p, req)?;
        self.plan_pruefung(p, req, &focus)?;
        planauftrag::rueckgabe(req, &p.bezug.digest, payload)
    }
    fn check_pair(&self, p: &Plan, dir: &std::path::Path) -> Resultat<String> {
        let source = dir.join("Quellen.json");
        let model = dir.join("Bestand.ifc");
        for (path, max) in [(&source, 32 << 20), (&model, 64 << 20)] {
            if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > max {
                return Err("Paket zu groß für den Vergleich.".into());
            }
        }
        let mut data: Value =
            serde_json::from_slice(&std::fs::read(source).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        let text = std::fs::read_to_string(model).map_err(|e| e.to_string())?;
        if data["ifcSha256"] != format!("{:x}", Sha256::digest(text.as_bytes())) {
            return Err("IFC und Manifest gehören nicht zusammen.".into());
        }
        let mut expected = self.package(p, true)?;
        expected["ifcSha256"] = data["ifcSha256"].clone();
        expected["ifcIds"] = data["ifcIds"].clone();
        if data != expected {
            return Err("Manifest weicht vom aktuellen Entwurf oder dessen Quellen ab.".into());
        }
        data["action"] = json!("check_model");
        data["text"] = json!(text);
        let checked = worker(data)?;
        Ok(format!(
            "{} IFC-Elemente gegen Entwurf, Quellen und Wandbezüge geprüft.",
            checked["count"]
        ))
    }
    fn save_ifc(&self, p: &Plan) -> Resultat<String> {
        let Some(dir) = rfd::FileDialog::new().pick_folder() else {
            return Ok("Abgebrochen".into());
        };
        let mut data = self.package(p, true)?;
        let mut files = vec![("Messbericht.txt", messung::text(self, p).into_bytes())];
        {
            let mut q = data.clone();
            q["action"] = json!("ifc");
            let result = worker(q)?;
            if self.package(p, true)? != data {
                return Err(
                    "Messlauf oder Modellbezug hat sich während der Ausgabe geändert.".into(),
                );
            }
            data["ifcIds"] = result["ids"].clone();
            data["ifcSha256"] = json!(format!(
                "{:x}",
                Sha256::digest(result["text"].as_str().ok_or("Keine IFC-Daten")?.as_bytes())
            ));
            files.push((
                "Bestand.ifc",
                result["text"]
                    .as_str()
                    .ok_or("Keine IFC-Daten")?
                    .as_bytes()
                    .to_vec(),
            ));
        }
        let bytes = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
        files.push(("Quellen.json", bytes));
        for (name, _) in &files {
            if dir.join(name).exists() {
                return Err(format!("{name} vorhanden. Freien Ordner wählen."));
            }
        }
        for (name, b) in files {
            let path = dir.join(name);
            std::fs::File::create_new(&path)
                .and_then(|mut f| f.write_all(&b))
                .map_err(|e| e.to_string())?;
            if std::fs::read(path).map_err(|e| e.to_string())? != b {
                return Err("Ausgabe unvollständig".into());
            }
        }
        Ok(format!("Entwurf gespeichert · {}", dir.display()))
    }
}

const LABELS: [&str; 7] = ["X", "Y", "Z", "Winkel", "Breite", "Höhe", "Dicke"];
fn field(ui: &mut Ui, name: &str, s: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(crate::sprache::t(name));
        ui.add(TextEdit::singleline(s).desired_width(200.));
    });
}
fn number(ui: &mut Ui, label: &str, v: &mut f64) {
    ui.label(crate::sprache::t(label));
    ui.add(DragValue::new(v).speed(0.001).max_decimals(5));
}
fn level(ui: &mut Ui, p: &Plan, value: &mut String) {
    ComboBox::from_label(crate::sprache::t("Geschoss"))
        .selected_text(
            p.ebenen
                .iter()
                .position(|name| name == value)
                .map(|ix| p.ebenentext(ix))
                .unwrap_or_else(|| {
                    if value.is_empty() {
                        crate::sprache::t("auswählen").to_string()
                    } else {
                        format!("{value} · Bezug fehlt")
                    }
                }),
        )
        .show_ui(ui, |ui| {
            for (ix, name) in p.ebenen.iter().enumerate() {
                ui.selectable_value(value, name.clone(), p.ebenentext(ix));
            }
        });
}
fn canvas(ui: &mut Ui, cloud: &[[f64; 4]], items: &[Item], selected: usize) -> Option<usize> {
    let key = ui.id().with("camera");
    let mut camera = ui
        .data_mut(|d| d.get_temp::<[f32; 3]>(key))
        .unwrap_or([25., 30., 1.]);
    let [mut yaw, mut pitch, mut zoom] = camera;
    ui.horizontal_wrapped(|ui| {
        if ui.button(crate::sprache::t("Grundriss")).clicked() {
            yaw = 0.;
            pitch = 90.;
        }
        if ui.button(crate::sprache::t("Ansicht")).clicked() {
            yaw = 0.;
            pitch = 0.;
        }
        ui.add(Slider::new(&mut yaw, -180.0..=180.).text(crate::sprache::t("Drehung")));
        ui.add(Slider::new(&mut pitch, -90.0..=90.).text(crate::sprache::t("Neigung")));
        ui.add(Slider::new(&mut zoom, 0.5..=10.).text(crate::sprache::t("Zoom")));
    });
    camera = [yaw, pitch, zoom];
    ui.data_mut(|d| d.insert_temp(key, camera));
    let (s, c) = yaw.to_radians().sin_cos();
    let (t, u) = pitch.to_radians().sin_cos();
    let proj = |[x, y, z]: [f64; 3]| {
        pos2(
            x as f32 * c - y as f32 * s,
            -(x as f32 * s + y as f32 * c) * t - z as f32 * u,
        )
    };
    let mut limits = Rect::NOTHING;
    for point in cloud {
        limits.extend_with(proj([point[1], point[2], point[3]]));
    }
    let mut lines = vec![];
    for (n, item) in items.iter().enumerate() {
        let [x, y, z, a, w, h, _] = item.geom;
        let (sn, cs) = a.to_radians().sin_cos();
        let local = |v: f64, b: f64| {
            if item.kind == "Wand" {
                proj([x + v * cs, y + v * sn, z + b])
            } else {
                proj([x + v * cs - b * sn, y + v * sn + b * cs, z])
            }
        };
        for [l, b, width, height] in
            std::iter::once([0., 0., w, h]).chain(item.holes.iter().map(|o| o.rect))
        {
            let pts = [
                local(l, b),
                local(l + width, b),
                local(l + width, b + height),
                local(l, b + height),
            ];
            for p in pts {
                limits.extend_with(p)
            }
            lines.push((n, pts));
        }
    }
    if !limits.min.is_finite() || !limits.max.is_finite() {
        return None;
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 300.), Sense::click());
    let paint = ui.painter_at(rect);
    paint.rect_filled(rect, 6., crate::design::NAVY);
    let scale = zoom
        * ((rect.width() - 24.) / limits.width().max(0.01)).min(276. / limits.height().max(0.01));
    let screen = |p: Pos2| rect.center() + (p - limits.center()) * scale;
    let mut near = None;
    let mut best = 14.;
    for pt in cloud {
        let q = screen(proj([pt[1], pt[2], pt[3]]));
        paint.circle_filled(q, 1.55, Color32::from_rgb(125, 194, 208));
        if let Some(mouse) = resp.hover_pos() {
            let d = q.distance(mouse);
            if d < best {
                best = d;
                near = Some((q, pt));
            }
        }
    }
    for (n, points) in lines {
        let color = if n == selected {
            Color32::GOLD
        } else if items[n].accepted {
            Color32::LIGHT_GREEN
        } else {
            Color32::WHITE
        };
        paint.add(Shape::closed_line(
            points.map(screen).to_vec(),
            Stroke::new(1.7_f32, color),
        ));
    }
    if let Some((q, pt)) = near {
        paint.circle_filled(q, 4., Color32::GOLD);
        paint.text(
            rect.left_top() + vec2(8., 8.),
            Align2::LEFT_TOP,
            format!("#{}   {:.4}   {:.4}   {:.4}", pt[0], pt[1], pt[2], pt[3]),
            FontId::monospace(13.),
            Color32::WHITE,
        );
        if resp.clicked() {
            return Some(pt[0] as usize);
        }
    }
    None
}
fn item_editor(ui: &mut Ui, p: &Plan, item: &mut Item) -> Option<String> {
    let mut applied = None;
    if let Some(base) = &item.old_base {
        ui.label(crate::sprache::satz!(
            "Früherer Stand {} · Maße und Zielbezüge neu bestätigen.",
            base["revision"]
        ));
    }
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("{} · {}", item.kind, item.id));
        ui.checkbox(&mut item.locked, crate::sprache::t("Geometrie fixieren"));
    });
    if bruecke::zeichnungsbeleg(item) {
        bruecke::zeichnungsobjekt(ui, p, item);
        return None;
    }
    if let Some(m) = item.source.quality.get("manual") {
        ui.label(crate::sprache::satz!(
            "Manuelles Feldaufmaß · {} · unabhängige Kontrolle erforderlich",
            m["reference"]
        ));
    } else {
        ui.label(crate::sprache::satz!(
            "95 % der Punkte innerhalb {:.1} mm · {} Quellen",
            item.source.error * 1000.,
            item.source.evidence.as_array().map_or(0, Vec::len)
        ));
    }
    ui.collapsing(
        crate::sprache::t("Quellpunkte und ursprüngliche Geometrie"),
        |ui| {
            ui.monospace(serde_json::to_string_pretty(&item.source).unwrap());
        },
    );
    let mut choice = None;
    let mut updated_holes = None;
    for (key, befund) in &item.pending {
        ui.push_id(key, |ui| {
            ui.label(crate::sprache::satz!(
                "Nachaufnahme {} · bisher {:?} · neu {:?}",
                key.chars().take(10).collect::<String>(),
                item.geom,
                befund.geom
            ));
            fusion::flaeche(ui,befund);
            if nachtrag::joint(befund){
                ui.label(crate::sprache::t("Gemeinsame Auswertung · Umriss und unbeteiligte Öffnungen bleiben erhalten."));
                let mut trial=item.clone();
                let mut count=0;
                for (n,r) in befund.holes.iter().enumerate(){
                    let Some(rect)=review::projected(item.geom,befund,*r) else{continue};
                    ui.label(crate::sprache::satz!("Abstand {:.3} · Brüstung {:.3} · Breite {:.3} · Höhe {:.3} m",rect[0],rect[1],rect[2],rect[3]));
                    let mut candidate=trial.clone();
                    match nachtrag::update(&mut candidate,befund,key,n){
                        Ok(())=>{
                            let label=if candidate.holes.len()>trial.holes.len(){crate::sprache::t("Neue Öffnung anlegen").to_string()}else{
                                let id=trial.holes.iter().zip(&candidate.holes).find(|(a,b)|a!=b).map_or(crate::sprache::t("unverändert"),|(a,_)|a.id.as_str());
                                crate::sprache::satz!("Öffnung {id} neu prüfen")
                            };
                            let id=ui.id().with(("joint",n,sha(befund)));
                            let mut take=ui.data_mut(|d|d.get_temp::<bool>(id)).unwrap_or(false);
                            if ui.checkbox(&mut take,label).changed(){ui.data_mut(|d|d.insert_temp(id,take));}
                            if take{trial=candidate;count+=1;}
                        }
                        Err(e)=>{ui.label(crate::sprache::meldung(e));}
                    }
                }
                if count>0 && ui.button(crate::sprache::satz!("{count} Öffnungen zur Kontrolle übernehmen")).clicked(){
                    updated_holes=Some(trial.holes);choice=Some((key.clone(),4));
                }
                ui.label(crate::sprache::satz!("{} unklare Sichtbefunde · Brüstung und Abschlüsse bei fehlendem Nachweis nachmessen.",befund.quality["unresolved"].as_array().map_or(0,Vec::len)));
                ui.collapsing(crate::sprache::t("Belegpunkte und Kanten"),|ui|{ui.monospace(serde_json::to_string_pretty(befund).unwrap());});
                if ui.add_enabled(befund.quality["frame"]==json!(item.geom),Button::new(crate::sprache::t("Nur als Zusatzbeleg behalten"))).clicked(){choice=Some((key.clone(),1));}
                if ui.button(crate::sprache::t("Vergleich verwerfen")).clicked(){choice=Some((key.clone(),0));}
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if item.correcting {
                    if ui
                        .button(crate::sprache::t("Neue Einpassung übernehmen · Entwurf behalten"))
                        .clicked()
                    {
                        choice = Some((key.clone(), 1));
                    }
                    if ui
                        .add_enabled(
                            !item.locked && !item.holes.iter().any(|o| o.locked),
                            Button::new(crate::sprache::t("Neue Einpassung und Umriss übernehmen")),
                        )
                        .clicked()
                    {
                        choice = Some((key.clone(), 2));
                    }
                    if ui.button(crate::sprache::t("Vergleich verwerfen")).clicked() {
                        choice = Some((key.clone(), 0));
                    }
                    return;
                }
                if !item.locked && item.kind == "Wand" && item.old_base.is_none() {
                    if let Some((min, max)) = review::depth(item, befund) {
                        if ui
                            .button(crate::sprache::satz!(
                                "Als Gegenfläche verwenden · {:.1} bis {:.1} mm",
                                1000. * min,
                                1000. * max
                            ))
                            .clicked()
                        {
                            choice = Some((key.clone(), 3));
                        }
                    }
                }
                if ui.button(crate::sprache::t("Als Zusatzbeleg behalten")).clicked() {
                    choice = Some((key.clone(), 1))
                }
                if ui
                    .add_enabled(
                        !item.locked && !item.holes.iter().any(|h| h.locked),
                        Button::new(crate::sprache::t("Umriss aktualisieren")),
                    )
                    .clicked()
                {
                    choice = Some((key.clone(), 2))
                }
                if ui.button(crate::sprache::t("Befund verwerfen")).clicked() {
                    choice = Some((key.clone(), 0))
                }
            });
        });
    }
    if let Some((key, action)) = choice {
        if let Some(d) = item.pending.remove(&key) {
            if action > 0 && nachtrag::joint(&d) {
                if let Some(holes) = updated_holes {
                    item.holes = holes;
                }
                for mut obs in d.quality["unresolved"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .cloned()
                {
                    if let Ok(r) = serde_json::from_value(obs["rect"].clone()) {
                        obs["rect"] = json!(review::projected(item.geom, &d, r));
                    }
                    if let Ok([u, v]) =
                        serde_json::from_value::<[f64; 2]>(obs["retake"]["aimM"].clone())
                    {
                        obs["retake"]["aimM"] =
                            json!(review::projected(item.geom, &d, [u, v, 0., 0.])
                                .map(|[a, b, ..]| [a, b]));
                    }
                    obs["run"] = json!(key);
                    item.proof.unresolved.push(obs);
                }
                // update() öffnet nur die tatsächlich ersetzten Laibungen.
            }
            if action == 3 {
                if let Some((min, max)) = review::depth(item, &d) {
                    review::assign_depth(item, "Nachaufnahme", &key, min, max);
                }
            }
            if action == 2 {
                item.proof = review::Proof {
                    unresolved: d.quality["unresolved"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default(),
                    ..Default::default()
                };
                item.geom[..6].copy_from_slice(&d.geom[..6]);
                for h in &mut item.holes {
                    h.confirmed = false;
                }
            }
            if action > 0 {
                applied = Some(key.clone());
                if item.old_base.take().is_some() || item.correcting {
                    item.correcting = false;
                    item.proof.alignment.clear();
                    item.proof.decisions.clear();
                    if item.proof.opposite.take().is_some() {
                        item.proof.depth_ref.clear();
                        item.proof.depth_control.clear();
                        item.proof.measured[2] = 0.;
                    }
                    for h in &mut item.holes {
                        h.confirmed = false;
                    }
                    item.run = key;
                    item.proof.unresolved = d.quality["unresolved"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    item.source = d;
                } else {
                    item.supplements.insert(key, d);
                }
                item.changed();
            }
        }
    }
    let before = item.clone();
    review::section(ui, item);
    fusion::flaeche(ui, &item.source);
    ui.add_enabled_ui(!item.locked, |ui| {
        level(ui, p, &mut item.level);
        review::target_ui(ui, item, p);
        let mut decision = None;
        for (index, obs) in item.proof.unresolved.iter().enumerate() {
            ui.push_id(("unsicher", index), |ui| {
                fusion::befund(ui,obs);
                ui.label(crate::sprache::satz!(
                    "Sichtlücke {} · {} · {} abweichende Tiefenpunkte",
                    index+1,obs["rect"], obs["obstructed"]
                ));
                ui.horizontal_wrapped(|ui| {
                    if ui.button(crate::sprache::t("Als Öffnung prüfen")).clicked() {
                        decision = Some((index, true));
                    }
                    if ui.button(crate::sprache::t("Verdeckung markieren")).clicked() {
                        decision = Some((index, false));
                    }
                });
            });
        }
        if let Some((index, include)) = decision {
            let record = item.proof.unresolved.remove(index);
            item.proof
                .decisions
                .push(json!({"observation":record,"opening":include}));
            if include {
                if let Ok(mut rect) = serde_json::from_value::<[f64;4]>(record["rect"].clone()) {
                    fusion::luecken(&record,&mut rect);
                    item.holes.push(Hole {
                        sill: (rect[3]==0.).then(feld::Pair::default),
                        id: format!("{}/R{}", item.id, &sha(&record)[..12]),
                        kind: "Öffnung".into(),
                        rect,
                        ..Default::default()
                    });
                }
            }
        }
        ui.label(crate::sprache::t("Meter · Winkel in Grad · 0 bei Dicke bedeutet offen"));
        ui.horizontal_wrapped(|ui| {
            for (k, v) in item.geom.iter_mut().enumerate() {
                number(
                    ui,
                    if k == 5 && item.kind == "Decke" {
                        crate::sprache::t("Tiefe")
                    } else {
                        LABELS[k]
                    },
                    v,
                );
            }
        });
        if item.kind == "Wand" {
            let mut remove = None;
            for (n, h) in item.holes.iter_mut().enumerate() {
                ui.push_id(&h.id.clone(), |ui| {
                    ui.separator();
                    ui.checkbox(&mut h.locked, crate::sprache::t("Laibung fixieren"));
                    ui.add_enabled_ui(!h.locked, |ui| {
                        let old_kind = h.kind.clone();
                        ui.horizontal_wrapped(|ui| {
                            for kind in ["Öffnung", "Fenster", "Tür"] {
                                ui.selectable_value(&mut h.kind, kind.into(), kind);
                            }
                            if ui.button(crate::sprache::t("Verwerfen")).clicked() {
                                remove = Some(n)
                            }
                        });
                        if old_kind != h.kind {
                            h.target.clear();
                            if h.kind=="Tür"{h.sill=None;}
                            h.confirmed = false;
                        }
                        review::hole_ui(ui, h, &item.target, p);
                        if h.rect[2]<=0. || h.rect[3]<=0. {
                            ui.colored_label(crate::design::WARNUNG,crate::sprache::t("Maß offen. Suchposition am Original prüfen und die fehlende Spannweite unabhängig messen."));
                        }
                        let prev = h.rect;
                        ui.horizontal_wrapped(|ui| {
                            for (label, v) in ["Links", "Brüstung", "Breite", "Höhe"]
                                .into_iter()
                                .zip(&mut h.rect)
                            {
                                number(ui, label, v);
                            }
                        });
                        if h.rect != prev {
                            h.confirmed = false;
                        }
                        ui.checkbox(
                            &mut h.confirmed,
                            crate::sprache::t("Ränder durch Original oder Feldmessung belegt"),
                        );
                    });
                });
            }
            if let Some(i) = remove {
                item.holes.remove(i);
            }
            if ui.button(crate::sprache::t("Öffnung ergänzen")).clicked() {
                // Ein gelöschtes letztes Feld darf seine frühere Exportkennung
                // nicht an die nächste manuelle Öffnung vererben.
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
                item.holes.push(Hole {
                    id: format!("{}/F{stamp:x}", item.id),
                    kind: "Öffnung".into(),
                    ..Default::default()
                });
            }
        }
    });
    messung::controls(ui, item);
    if before != *item {
        item.changed()
    }
    review::height(ui, item, p);
    review::controls(ui, item);
    ui.label(crate::sprache::t("Messauftrag für die Nachaufnahme"));
    ui.text_edit_multiline(&mut item.note);
    if ui
        .button(crate::sprache::t("Messauftrag anlegen"))
        .clicked()
    {
        item.plan_shot();
        item.note=format!("{} · {} bei X {:.3}, Y {:.3}, Z {:.3} m. Gegenfläche und Laibung mit Maßstab erfassen, unabhängige Strecke prüfen.",item.level,item.id,item.geom[0],item.geom[1],item.geom[2]);
    }
    if let Some(xyz) = &mut item.proof.station {
        ui.label(crate::sprache::t(
            "Vorgeschlagene Kameraposition · Zugänglichkeit vor Ort prüfen",
        ));
        ui.horizontal_wrapped(|ui| {
            for (v, label) in xyz.iter_mut().zip(["X", "Y", "Z"]) {
                number(ui, label, v);
            }
        });
    }
    dialog::viewpoint(ui, item);
    let prior = item.witness.clone();
    field(
        ui,
        crate::sprache::t("Messbeleg und Korrekturgrund"),
        &mut item.witness,
    );
    if prior != item.witness {
        item.changed();
    }
    ui.checkbox(
        &mut item.checked,
        crate::sprache::t("Abmessungen, Lage und Sperren geprüft"),
    );
    ui.collapsing(crate::sprache::t("Maßabweichungen dieses Bauteils"), |ui| {
        ui.label(messung::item_text(item));
    });
    match item.valid(p, false) {
        Err(e) => {
            item.accepted = false;
            ui.label(crate::sprache::meldung(e));
        }
        Ok(()) => {
            ui.checkbox(
                &mut item.accepted,
                crate::sprache::t("Für Übergabe auswählen"),
            );
        }
    }
    applied
}
fn start(ui: &Ui, key: Id, job: Value, previous: Vec<Run>) {
    bildhinweis::schliessen(ui);
    let t: Task = Default::default();
    ui.data_mut(|d| d.insert_temp(key, t.clone()));
    let ctx = ui.ctx().clone();
    std::thread::spawn(move || {
        let action = job["action"].clone();
        let context = job.as_object().and_then(|_| job.get("context")).cloned();
        let mut job = job;
        if let Some(m) = job.as_object_mut() {
            m.remove("context");
        }
        let res = previous
            .iter()
            .try_for_each(Run::verify)
            .and_then(|_| crate::pilot::worker(job))
            .map(|data| json!({"action":action,"value":data,"context":context}));
        *t.lock().unwrap() = Some(res);
        ctx.request_repaint();
    });
}
impl Survey {
    fn receive(&mut self, res: Value) -> Resultat<String> {
        if !res["context"].is_null() && res["context"] != sha(self) {
            return Err(
                "Die Eingaben haben sich während der Berechnung geändert. Ergebnis verworfen."
                    .into(),
            );
        }
        let data = res["value"].clone();
        match res["action"].as_str() {
            Some("capture") => {
                let vorgabe = self
                    .kamera
                    .as_ref()
                    .map(kamera::Eingabe::lesen)
                    .transpose()?;
                for group in data["groups"].as_array().into_iter().flatten() {
                    kamera::pruefen(group, data["files"].as_array().map_or(&[], Vec::as_slice))?;
                    if group["metric"] == false && group.get("knownCamera") != vorgabe.as_ref() {
                        return Err("Die vorgegebene Kalibrierung wurde verändert.".into());
                    }
                }
                let mut capture: Capture =
                    serde_json::from_value(data).map_err(|e| e.to_string())?;
                self.mobil.attach(&mut capture.files, &self.paths)?;
                self.capture = capture;
                self.refs.clear();
                self.distances.clear();
                self.fit = Default::default();
                if self.capture.groups.is_empty() {
                    return Err(
                        "Keine räumliche Lösung. Bildhinweise prüfen und neu aufnehmen.".into(),
                    );
                }
                Ok("Quellen verarbeitet. Jetzt Passpunkte wählen.".into())
            }
            Some("fit") => {
                self.fit = serde_json::from_value(data).map_err(|e| e.to_string())?;
                if self.fit.passed {
                    if let Err(e) = self.fit_run().passpunkte() {
                        self.fit.passed = false;
                        return Err(e);
                    }
                }
                if self
                    .fit
                    .items
                    .iter()
                    .any(|d| d.quality["patch"].is_object())
                {
                    self.fit.auswahl = Some(BTreeSet::new());
                }
                if let Err(e) = self
                    .mobil
                    .check_lines(&self.fit.registration, self.limit)
                    .and_then(|_| self.mobil.pruefe_strecken(&self.fit.registration))
                {
                    self.fit.passed = false;
                    return Err(e);
                }
                self.follow_face = usize::MAX;
                if !self.focus_valid() {
                    self.fit = Default::default();
                    return Err("Messziel geändert. Erneut einpassen.".into());
                }
                Ok(format!(
                    "{} Flächen · Kontrollstatus {}",
                    self.fit.items.len(),
                    if self.fit.passed {
                        "innerhalb Toleranz"
                    } else {
                        "gesperrt"
                    }
                ))
            }
            Some("joint") => {
                self.single(serde_json::from_value(data).map_err(|e| e.to_string())?)?;
                Ok("Gemeinsame Auswertung am Bauteil prüfen.".into())
            }
            Some("frame" | "observe" | "local_scan") => Ok(String::new()),
            _ => Err("Unbekanntes Ergebnis".into()),
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        pilot: &Pilot,
        active: [bool; 3],
        bilder: &mut Messbilder,
    ) {
        let root = Id::new(("spatial", &p.bezug.digest, &pilot.paths, active));
        let msg = root.with("message");
        let ctx = ui.ctx().clone();
        let report =
            |res: Resultat<String>| ctx.data_mut(|d| d.insert_temp(msg, res.unwrap_or_else(|e| e)));
        let paths = pilot
            .paths
            .iter()
            .filter(|path| crate::fach::quelle(path).is_some_and(|i| active[i]))
            .cloned()
            .collect::<Vec<_>>();
        let task = ui.data_mut(|d| d.get_temp::<Task>(root));
        if let Some(t) = task {
            let result = t.lock().unwrap().take();
            if let Some(res) = result {
                ui.data_mut(|d| {
                    d.remove::<Task>(root);
                });
                report(res.and_then(|mut v| {
                    let ansicht = matches!(v["action"].as_str(), Some("observe" | "frame"))
                        .then(|| v["value"].take());
                    let scan = (v["action"] == "local_scan").then(|| v["value"].take());
                    let neu = matches!(v["action"].as_str(), Some("capture" | "fit" | "joint"));
                    let status = self.receive(v)?;
                    if neu {
                        station::ausblenden(ui);
                    }
                    if let Some(data) = scan {
                        station::oeffnen(ui, root, self, data)?;
                    }
                    if let Some(daten) = ansicht {
                        bildhinweis::oeffnen(ui, root, daten)?;
                    }
                    Ok(status)
                }));
            } else {
                ui.spinner();
                ui.label(crate::sprache::t("SURVEY verarbeitet die Auswahl lokal …"));
                cancel(ui, root);
                return;
            }
        }
        if let Some(text) = ui
            .data_mut(|d| d.get_temp::<String>(msg))
            .filter(|x| !x.is_empty())
        {
            ui.label(crate::sprache::meldung(text));
        }
        let mut launch: Option<Value> = None;
        if let Some(req) = bildhinweis::kante_lesen(ui, self) {
            match req {
                Ok(job) => launch = Some(job),
                Err(e) => report(Err(e)),
            }
        }
        if !p.bezug.beispiel && p.path.is_some() {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(crate::sprache::t("PLAN-Auftrag verknüpfen"))
                    .clicked()
                {
                    report(bind(p).map(|r| {
                        self.request = Some(r);
                        "Auftrag gebunden".into()
                    }));
                }
                if let Some(r) = &self.request {
                    ui.label(crate::sprache::satz!(
                        "Entwurf für {} · Vorgang {}",
                        p.name,
                        r["operationId"].as_str().unwrap_or("offen")
                    ));
                    ui.label(&p.bezug.revision);
                    if ui.button(crate::sprache::t("Lösen")).clicked() {
                        self.request = None;
                    }
                }
            });
        } else if p.bezug.beispiel {
            ui.label(crate::sprache::t(
                "Beispielstand · für eigene Projekte zuerst eine .kplan öffnen.",
            ));
        } else {
            ui.label(crate::sprache::t("Eigenes Aufmaß · Messungen im Koordinatensystem der Zeichnung einpassen. Unter Übergabe lassen sich die Flächen zuordnen."));
        }
        if let Some(q) = ui.data_mut(|d| d.remove_temp::<Value>(root.with("ai-request"))) {
            launch = Some(q);
        }
        if let Some(e) = ui.data_mut(|d| d.remove_temp::<String>(root.with("ai-error"))) {
            report(Err(e));
        }
        if !p.bezug.beispiel
            && p.path.is_some()
            && self.items.is_empty()
            && self.capture.groups.is_empty()
            && paths.is_empty()
            && ui
                .button(crate::sprache::t("Frühere PLAN-Revision neu zuordnen"))
                .clicked()
        {
            if let Some(file) = rfd::FileDialog::new()
                .add_filter(crate::sprache::t("Fachentwurf"), &["json"])
                .pick_file()
            {
                report(
                    current(p)
                        .and_then(|_| crate::entwurf::neu_zuordnen(&file, p))
                        .and_then(|(old, f)| self.revision(old, f.survey)),
                );
            }
        }
        field(ui, crate::sprache::t("Aufnahmebereich"), &mut self.area);
        level(ui, p, &mut self.level);
        if p.path.is_some() {
            review::levels(ui, p, &self.level);
        }
        let scope = self.request.as_ref().map(|r| Focus::resolve(p, r));
        match &scope {
            Some(Ok(focus)) => focus.show(ui, p, &self.level),
            Some(Err(message)) => {
                ui.colored_label(crate::design::WARNUNG, message);
            }
            None => (),
        }
        let focus = scope.as_ref().and_then(|v| v.as_ref().ok());
        if !p.bezug.beispiel && p.path.is_some() {
            self.plan_verlauf(ui, p);
        }
        if let Some(item) = self.items.iter().find(|i| i.correcting) {
            if self.follow != item.id {
                self.follow_face = usize::MAX;
            }
            self.follow = item.id.clone();
            ui.label(crate::sprache::satz!(
                "Einpassung korrigieren · {} · {}",
                item.level,
                item.id
            ));
            if !self
                .runs
                .get(&item.run)
                .is_some_and(|run| self.matches_capture(run))
            {
                ui.colored_label(
                    crate::design::WARNUNG,
                    crate::sprache::t(
                        "Originalaufnahmen erneut laden oder die Korrektur am Bauteil beenden.",
                    ),
                );
            }
        } else if !self.items.is_empty() {
            ComboBox::from_label(crate::sprache::t("Aufnahmeziel"))
                .selected_text(if self.follow.is_empty() {
                    crate::sprache::t("Gesamter Bereich")
                } else {
                    &self.follow
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.follow,
                        String::new(),
                        crate::sprache::t("Gesamter Bereich"),
                    );
                    for item in &self.items {
                        if ui
                            .selectable_value(
                                &mut self.follow,
                                item.id.clone(),
                                format!("{} · {}", item.level, item.id),
                            )
                            .clicked()
                        {
                            self.level = item.level.clone();
                        }
                    }
                });
        } else {
            self.follow.clear();
        }
        if !self.focus_valid() {
            self.fit = Default::default();
            self.follow_face = usize::MAX;
        }
        if let Some(base) = &self.migration {
            ui.label(crate::sprache::satz!(
                "Zuordnung aus {} · offene Bezüge {}",
                base["revision"],
                self.items.iter().filter(|i| i.old_base.is_some()).count()
            ));
        }
        let origin = self.origin.clone();
        let unit = self.unit.clone();
        let use_planes = self.planes;
        let old_lens = self.same_lens;
        let vorher = self.kamera.clone();
        if self.paths != paths || !(active[0] || active[1]) {
            self.same_lens = false;
            self.kamera = None;
        }
        let previous_window = self.window;
        if active[1] {
            ui.label(crate::sprache::t(
                "Videoausschnitt in Sekunden · Ende 0 bis zum Schluss",
            ));
            ui.horizontal_wrapped(|ui| {
                number(ui, crate::sprache::t("Start"), &mut self.window[0]);
                number(ui, crate::sprache::t("Ende"), &mut self.window[1]);
            });
        }
        field(ui, crate::sprache::t("Herkunft"), &mut self.origin);
        ui.horizontal_wrapped(|ui| {
            ui.label("XYZ · PCD · LAS · LAZ · PLY");
            for s in ["m", "mm"] {
                ui.selectable_value(&mut self.unit, s.to_string(), s);
            }
        });
        if paths
            .iter()
            .any(|f| f.extension().is_some_and(|s| s.eq_ignore_ascii_case("xyz")))
        {
            ui.checkbox(
                &mut self.planes,
                crate::sprache::t(
                    "XYZ als lokale Ebenen mit zugehöriger _polygon_0.json einpassen",
                ),
            );
        } else {
            self.planes = false;
        }
        if paths
            .iter()
            .any(|path| matches!(crate::fach::quelle(path), Some(0 | 1)))
        {
            ui.checkbox(&mut self.same_lens,crate::sprache::t("Alle Bilder mit derselben Kamera, Brennweite und Bildgröße gemeinsam kalibrieren"));
            if self.same_lens {
                ui.small(crate::sprache::t("Nur bei unverändertem Zoom, Bildausschnitt und gleicher Ausrichtung verwenden."));
                kamera::eingabe(ui, &mut self.kamera);
            } else {
                self.kamera = None;
            }
        }
        if old_lens != self.same_lens
            || vorher != self.kamera
            || previous_window != self.window
            || use_planes != self.planes
            || origin != self.origin
            || unit != self.unit
            || self.paths != paths
        {
            self.reset_selection();
            self.paths = paths.clone();
        }
        ui.collapsing(
            crate::sprache::satz!("{} aktive Dateien", paths.len()),
            |ui| {
                for path in &paths {
                    ui.label(path.display().to_string());
                }
            },
        );
        ui.checkbox(
            &mut self.consent,
            crate::sprache::t("Einwilligung zur lokalen Verarbeitung dieser Quellen liegt vor"),
        );
        if !self.consent {
            station::ausblenden(ui);
            self.capture = Default::default();
            self.fit = Default::default();
            self.refs.clear();
            self.distances.clear();
        }
        if !self.fit.passed
            && !self
                .items
                .iter()
                .any(|i| i.correcting && self.runs.get(&i.run).is_some_and(|r| r.field.is_none()))
        {
            ui.collapsing(crate::sprache::t("Direktes Feldaufmaß im PLAN-System"),|ui|{
                ui.label(crate::sprache::t("Nur gemessene PLAN-Koordinaten. Dieser Lauf enthält keine Bild- oder Scandaten."));
                number(ui,crate::sprache::t("Lagegrenze in m"),&mut self.limit);
                field(ui,crate::sprache::t("Prüfperson, Datum, Messart"),&mut self.witness);
                if let Some(result)=self.form_ui(ui){report(result);}
            });
        }
        if ui
            .add_enabled(
                !self.kamera.as_ref().is_some_and(|k| k.lesen().is_err()),
                Button::new(crate::sprache::t("Räumlich rekonstruieren")),
            )
            .clicked()
        {
            launch = Some(json!({"action":"capture"}));
        }
        if let Some(req) = bildhinweis::zeigen(ui, self) {
            launch = Some(req);
        }
        if let Some(req) = bildhinweis::vorschau(ui, root, self) {
            launch = Some(req);
        }
        if !self.capture.groups.is_empty() {
            ui.collapsing(
                crate::sprache::t("Kameras, Bildzeiten und Stationen"),
                |ui| {
                    ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                        for f in &self.capture.files {
                            ui.collapsing(f["file"].to_string(), |ui| {
                                ui.monospace(serde_json::to_string_pretty(f).unwrap());
                            });
                        }
                        for g in &self.capture.groups {
                            ui.collapsing(g.key.chars().take(12).collect::<String>(), |ui| {
                                ui.monospace(serde_json::to_string_pretty(&g.info).unwrap());
                            });
                        }
                    });
                },
            );
            let old = (
                self.refs.clone(),
                self.distances.clone(),
                self.limit,
                self.resolution,
                self.crop,
                self.bounds,
            );
            let mut group = ui
                .data_mut(|d| d.get_temp::<usize>(root.with("group")))
                .unwrap_or(0)
                .min(self.capture.groups.len() - 1);
            ui.horizontal_wrapped(|ui| {
                for (j, g) in self.capture.groups.iter().enumerate() {
                    ui.selectable_value(
                        &mut group,
                        j,
                        format!(
                            "{} · {} · {}",
                            j + 1,
                            crate::sprache::t(if g.metric {
                                "Station · m"
                            } else {
                                "Bildverband · relativ"
                            }),
                            g.size
                        ),
                    );
                }
            });
            ui.data_mut(|d| d.insert_temp(root.with("group"), group));
            let g = &self.capture.groups[group];
            ui.label(crate::sprache::t("Punkt anklicken und seine PLAN-Koordinaten in Metern eintragen. Mindestens drei Passpunkte und eine unabhängige Kontrolle je Gruppe."));
            if let Some(index) = canvas(ui, &g.sample, &[], 0) {
                if !self
                    .refs
                    .iter()
                    .any(|r| r.group == group && r.index == Some(index))
                {
                    self.refs.push(RefPoint {
                        group,
                        index: Some(index),
                        ..Default::default()
                    });
                }
            }
            if ui
                .button(crate::sprache::t("Punkt über Index zuordnen"))
                .clicked()
            {
                self.refs.push(RefPoint {
                    group,
                    index: Some(0),
                    ..Default::default()
                });
            }
            if let Some(req) = bildpunkt::eingabe(ui, root, group, self) {
                launch = Some(req);
            }
            let g = &self.capture.groups[group];
            let fit_count = self
                .refs
                .iter()
                .filter(|r| r.group == group && !r.check)
                .count();
            let check_count = self
                .refs
                .iter()
                .filter(|r| r.group == group && r.check)
                .count();
            ui.label(crate::sprache::satz!("{fit_count} Passpunkte · {check_count} unabhängige Kontrollpunkte · Koordinaten in m, auch Null ausdrücklich eintragen."));
            ui.label(crate::sprache::t("Optionale 3D-Kontrollstrecke · zwei Originalpunkte außerhalb der Einpassung wählen."));
            messung::distances(ui, root, &mut self.distances, group, g.size, &self.mobil);
            number(
                ui,
                crate::sprache::t("Kontrollgrenze in m"),
                &mut self.limit,
            );
            number(
                ui,
                crate::sprache::t("Ebenentoleranz in m"),
                &mut self.resolution,
            );
            if let Some(job) = station::zeigen(ui, root, self, g, bilder) {
                launch = Some(job);
            }
            field(
                ui,
                crate::sprache::t("Prüfperson, Datum, Messart"),
                &mut self.witness,
            );
            ui.checkbox(
                &mut self.crop,
                crate::sprache::t("Bearbeitungsbereich in PLAN begrenzen"),
            );
            if self.crop {
                for (k, row) in self.bounds.iter_mut().enumerate() {
                    ui.push_id(k, |ui| {
                        ui.label(if k == 0 {
                            crate::sprache::t("Untergrenze")
                        } else {
                            crate::sprache::t("Obergrenze")
                        });
                        ui.horizontal_wrapped(|ui| {
                            for (v, label) in row.iter_mut().zip(["X", "Y", "Z"]) {
                                number(ui, label, v);
                            }
                        });
                    });
                }
            }
            if old
                != (
                    self.refs.clone(),
                    self.distances.clone(),
                    self.limit,
                    self.resolution,
                    self.crop,
                    self.bounds,
                )
            {
                self.fit = Default::default();
            }
            if self.focus().is_some() {
                ui.label(crate::sprache::satz!("{} · Alle Kontrollpunkte bleiben wirksam. Die Flächensuche ist auf die Wand und {:.0} mm Randbereich beschränkt.",self.follow,4000.0*(2.*self.resolution).max(0.04)));
            }
            if ui
                .button(crate::sprache::t("Einpassen und Flächen erkennen"))
                .clicked()
            {
                launch = Some(json!({"action":"fit"}));
            }
            for (j, r) in self.fit.registration.iter().enumerate() {
                ui.collapsing(
                    crate::sprache::satz!(
                        "Gruppe {} · größte Abweichung {:.1} mm",
                        j + 1,
                        r["maximum"].as_f64().unwrap_or_default() * 1000.
                    ),
                    |ui| {
                        ui.label(messung::report(r, self.limit));
                        ui.collapsing(crate::sprache::t("Matrix und Rohwerte"), |ui| {
                            ui.monospace(serde_json::to_string_pretty(r).unwrap());
                        });
                    },
                );
            }
            if !self.fit.registration.is_empty() {
                ui.label(if self.fit.passed {
                    crate::sprache::t("Einpassung und unabhängige Kontrollen innerhalb der Grenze.")
                } else {
                    crate::sprache::t(
                        "Gesperrt · Abweichungen je Gruppe prüfen und danach neu einpassen.",
                    )
                });
            }
            if !self.fit.passed {
                if let Some(req) = pruefstellen::zeigen(ui, root, self) {
                    launch = Some(req);
                }
            }
            if self.fit.passed {
                if let Some(result) = self.form_ui(ui) {
                    report(result);
                }
                if !self.follow.is_empty()
                    && ui
                        .button(crate::sprache::t(
                            "Nachaufnahme mit bisherigen Wandpunkten auswerten",
                        ))
                        .clicked()
                {
                    match self.joint_job() {
                        Ok(job) => launch = Some(job),
                        Err(e) => report(Err(e)),
                    }
                }
            }
            if !self.fit.preview.is_empty() {
                let preview = self
                    .fit
                    .items
                    .iter()
                    .map(Detection::als_vorschau)
                    .collect::<Vec<_>>();
                if let Some(z) = p.ebene(&self.level).and_then(|e| e.z) {
                    ui.collapsing(
                        crate::sprache::t("Eingepasste Wandfüße gegenüber PLAN"),
                        |ui| {
                            for (n, d) in self
                                .fit
                                .items
                                .iter()
                                .enumerate()
                                .filter(|(_, d)| d.kind == "Wand")
                            {
                                review::residual(ui, &format!("Wand {}", n + 1), d.geom[2], z);
                            }
                        },
                    );
                }
                ui.push_id("Überlagerung", |ui| {
                    let auswahl = if self.follow.is_empty() {
                        ui.data(|d| d.get_temp::<usize>(root.with("inspect")))
                            .filter(|n| *n < preview.len())
                    } else {
                        Some(self.follow_face)
                    };
                    if self.fit.passed && self.consent {
                        if let Some(n) =
                            bilder
                                .vorschau
                                .zeigen(ui, p, &self.fit.preview, &preview, auswahl)
                        {
                            if !self.follow.is_empty() {
                                self.follow_face = n;
                            } else {
                                ui.data_mut(|d| d.insert_temp(root.with("inspect"), n));
                            }
                        }
                    } else {
                        canvas(
                            ui,
                            &self.fit.preview,
                            &preview,
                            auswahl.unwrap_or(usize::MAX),
                        );
                    }
                });
                if self.fit.passed && self.follow.is_empty() {
                    if let Some(n) = raum::zeige(
                        ui,
                        &preview.iter().collect::<Vec<_>>(),
                        self.resolution,
                        self.limit,
                        None,
                    ) {
                        ui.data_mut(|d| d.insert_temp(root.with("inspect"), n));
                    }
                }
                if !self.follow.is_empty() {
                    ui.label(crate::sprache::t("Nur die markierte Messfläche wird als Vergleich vorgeschlagen. Andere Bauteile bleiben erhalten."));
                    for (n, d) in self.fit.items.iter().enumerate() {
                        ui.selectable_value(
                            &mut self.follow_face,
                            n,
                            format!(
                                "{} {} · {:.3} × {:.3} m",
                                n + 1,
                                station::bezeichnung(d),
                                d.geom[4],
                                d.geom[5]
                            ),
                        );
                    }
                }
                if !self.fit.items.is_empty() {
                    ui.collapsing(crate::sprache::t("Flächen und Messbelege"), |ui| {
                        for (n, d) in self.fit.items.iter().enumerate() {
                            ui.push_id(("flaeche", n), |ui| {
                                ui.label(format!(
                                    "{} {} · {:.3} × {:.3} m",
                                    n + 1,
                                    station::bezeichnung(d),
                                    d.geom[4],
                                    d.geom[5]
                                ));
                                fusion::flaeche(ui, d);
                            });
                        }
                    });
                }
                if let Some(result) = self.slope_ui(ui, p, bilder, &preview) {
                    report(result);
                }
                self.auswahl_ui(ui, root);
                ui.label(crate::sprache::meldung(self.advice()));
                if self.ready()
                    && ui
                        .button(if self.follow.is_empty() {
                            crate::sprache::t("Bauteile als Entwurf übernehmen")
                        } else {
                            crate::sprache::t("Messfläche zur Prüfung zuordnen")
                        })
                        .clicked()
                {
                    self.apply();
                    ui.data_mut(|d| d.remove::<usize>(root.with("inspect")));
                }
            }
        }
        if let Some(mut job) = launch {
            let mut ok = true;
            if job["action"] == "capture" {
                ok = self.consent && !self.origin.trim().is_empty() && !paths.is_empty();
                let known = match self.kamera.as_ref().map(kamera::Eingabe::lesen).transpose() {
                    Ok(k) => k,
                    Err(e) => {
                        report(Err(e));
                        return;
                    }
                };
                job = json!({"action":"capture","paths":paths,"unit":self.unit,"planes":self.planes,"sameLens":self.same_lens,"knownCamera":known,"window":self.window});
            } else if job["action"] == "fit" {
                ok = self.consent
                    && !self.capture.groups.is_empty()
                    && self.limit > 0.
                    && self.resolution > 0.
                    && self.refs.iter().all(|r| {
                        !r.label.trim().is_empty() && r.target.iter().all(Option::is_some)
                    })
                    && self
                        .distances
                        .iter()
                        .all(|d| !d.label.trim().is_empty() && d.measured.is_some_and(|v| v > 0.));
                job = json!({"action":"fit","paths":self.paths,"focus":self.focus(),"files":self.capture.files,"bounds":self.crop.then_some(self.bounds),"groups":self.capture.groups,"refs":self.refs,"distances":self.distances,"limit":self.limit,"resolution":self.resolution});
            }
            if ok {
                job["context"] = json!(sha(self));
                let previous = job["blocks"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|b| self.runs.get(b["run"].as_str()?))
                    .cloned()
                    .collect();
                start(ui, root, job, previous);
                return;
            } else {
                report(Err(
                    "Quellen, Einwilligung, Herkunft, Messkennungen, XYZ, Kontrollstrecken und Toleranzen prüfen.".into(),
                ))
            }
        }
        self.parts_ui(ui, p, bilder);
        if self.items.is_empty() && self.runs.is_empty() {
            return;
        }
        ui.separator();
        ui.heading(crate::sprache::satz!(
            "{} Bauteile einschließlich Öffnungen",
            self.counts().1
        ));
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        ui.push_id("Messbauteile", |ui| {
            if let Some(n) = bilder
                .auswahl
                .zeigen(ui, p, &[], &self.items, Some(self.selected))
            {
                self.selected = n;
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (j, i) in self.items.iter().enumerate() {
                ui.selectable_value(
                    &mut self.selected,
                    j,
                    format!(
                        "{} {} {}",
                        crate::sprache::t(&i.kind),
                        i.id,
                        if i.accepted { "✓" } else { "·" }
                    ),
                );
            }
        });
        if let Some(n) = self.raumstand(ui) {
            self.selected = n;
        }
        let mut undo = None;
        ui.collapsing(
            crate::sprache::t("Messläufe und selektive Rücknahme"),
            |ui| {
                for (key, run) in &self.runs {
                    ui.push_id(key, |ui| {
                        ui.label(format!(
                            "{} · {} · {} · {}",
                            run.area,
                            run.level,
                            run.origin,
                            key.chars().take(10).collect::<String>()
                        ));
                        ui.label(crate::sprache::satz!(
                            "{} Quellen · {} Gruppen · {}",
                            run.files.len(),
                            run.groups.len(),
                            run.witness
                        ));
                        if let Some(f) = &run.field {
                            ui.label(f.report());
                        }
                        for (n, registration) in run.registration.iter().enumerate() {
                            ui.collapsing(
                                crate::sprache::satz!("Gruppe {} · Prüfwerte", n + 1),
                                |ui| {
                                    ui.label(messung::report(registration, run.limit));
                                },
                            );
                        }
                        if ui
                            .button(crate::sprache::t(
                                "Lauf zurücknehmen · manuelle Bearbeitungen behalten",
                            ))
                            .clicked()
                        {
                            undo = Some(key.clone());
                        }
                    });
                }
            },
        );
        if let Some(key) = undo {
            self.retract(&key);
            return;
        }
        if self.items.is_empty() {
            return;
        }
        let i = self.selected;
        let zeichnung = bruecke::zeichnungsbeleg(&self.items[i]);
        if zeichnung{
            if ui.button(crate::sprache::t("Verknüpftes Aufmaß erneut prüfen")).clicked(){
                report(bruecke::nachweis_pruefen(self,&self.items[i]).map(|_|"Aktuelle Zeichnung und Maßbelege stimmen überein.".into()));
            }
        }else if self.items[i].correcting{
            let direct=self.runs.get(&self.items[i].run).is_some_and(|r|r.field.is_some());
            ui.colored_label(crate::design::WARNUNG,if direct{crate::sprache::t("Korrektur offen. Direktes Feldaufmaß oben bearbeiten und zur Kontrolle übernehmen.")}else{crate::sprache::t("Korrektur offen. Punkte bearbeiten, neu einpassen und die passende Messfläche zuordnen. Bisherige Messwerte bleiben bis zum Vergleich erhalten.")});
            if self.items[i].pending.is_empty()&&ui.button(crate::sprache::t("Bisherige Einpassung beibehalten")).clicked(){
                self.items[i].correcting=false;
                if self.follow==self.items[i].id{self.follow.clear();} self.fit=Default::default();
            }
        }else if let Some(f)=self.runs.get(&self.items[i].run).and_then(|r|r.field.clone()){
            if let Err(e)=f.check_item(&self.items[i],self.runs[&self.items[i].run].limit){
                ui.colored_label(crate::design::WARNUNG,crate::sprache::meldung(e));self.items[i].accepted=false;
            }
            if !self.items.iter().any(|x|x.correcting) && self.items[i].pending.is_empty() && ui.button(crate::sprache::t("Feldmessung korrigieren")).clicked(){
                let r=&self.runs[&self.items[i].run];
                self.form=f;self.fit=Default::default();self.limit=r.limit;
                self.area=r.area.clone();self.witness=r.witness.clone();self.origin=r.origin.clone();
                self.follow=self.items[i].id.clone();self.level=self.items[i].level.clone();
                self.items[i].accepted=false;self.items[i].checked=false;self.items[i].correcting=true;
            }
        }else if ui.button(crate::sprache::t("Einpassung für dieses Bauteil korrigieren")).on_hover_text(crate::sprache::t("Ersetzt die aktuell eingegebenen Punkte durch die Werte des Messlaufs. Andere Bauteile behalten ihren Lauf.")).clicked(){
            report(self.revise_registration(i).map(|_|"Messpunkte geladen. Korrektur neu einpassen und Fläche wählen.".into()));
        }
        if !zeichnung && self.items[i].kind == "Wand" && !self.items[i].locked {
            let mut choice = None;
            ui.collapsing(crate::sprache::t("Dicke aus gemessener Gegenfläche"),|ui|{
                ui.label(crate::sprache::t("Nur eine nachweislich zugehörige, parallele Innenfläche wählen. Die Dicke wächst entlang der lokalen positiven Y-Achse."));
                for (j,other) in self.items.iter().enumerate(){
                    if j==i||other.old_base.is_some()||other.kind!="Wand"||other.level!=self.items[i].level{continue}
                    let Some((min,max))=review::depth(&self.items[i],&other.source) else{continue};
                    if ui.button(crate::sprache::satz!("{} · {:.1} bis {:.1} mm",other.id,min*1000.,max*1000.)).clicked(){
                        choice=Some((other.id.clone(),other.run.clone(),other.source.clone(),min,max));
                    }
                }
            });
            if let Some((id, key, evidence, min, max)) = choice {
                let target = &mut self.items[i];
                review::assign_depth(target, &id, &key, min, max);
                target.supplements.insert(key, evidence);
            }
        }
        if ui
            .push_id(("inspection", &self.items[i].id.clone()), |ui| {
                review::inspection(ui, &mut self.items[i])
            })
            .inner
        {
            self.follow = self.items[i].id.clone();
            self.level = self.items[i].level.clone();
            self.follow_face = usize::MAX;
        }
        let run = self.runs.get(&self.items[i].run);
        self.items[i].sill_ui(ui, &self.mobil, run, p);
        let applied = ui
            .push_id(&self.items[i].id.clone(), |ui| {
                item_editor(ui, p, &mut self.items[i])
            })
            .inner;
        if let Some(result) = profilvergleich::show(ui, p, &mut self.items[i], &self.runs) {
            report(result);
        }
        if let Some(key) = applied {
            self.applied
                .entry(key)
                .or_default()
                .push(self.items[i].clone());
        }
        if !zeichnung
            && ui
                .button(crate::sprache::t(
                    "Nächste Aufnahme diesem Bauteil zuordnen",
                ))
                .clicked()
        {
            self.follow = self.items[i].id.clone();
            self.level = self.items[i].level.clone();
            if self.items[i].proof.station.is_none() {
                self.items[i].plan_shot();
            }
        }
        let error = std::iter::once(&self.items[i].run)
            .chain(self.items[i].supplements.keys())
            .find_map(|key| {
                let run = self.runs.get(key)?;
                review::evidence_check(&self.items[i], run).err()
            });
        if let Some(e) = error {
            self.items[i].accepted = false;
            ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(e));
        }
        if !p.bezug.beispiel && p.path.is_some() {
            self.teilmenge(ui, i);
        }
        ui.collapsing(crate::sprache::t("Vorschau der PLAN-Zuordnungen"), |ui| {
            for entry in self
                .items
                .iter()
                .filter(|o| o.accepted || o.id == self.items[i].id)
            {
                ui.strong(&entry.id);
                match self.plan_teil(entry) {
                    Ok(teil) => rueckgabe::vergleich_anzeigen(ui, &teil, p),
                    Err(msg) => {
                        ui.colored_label(crate::design::WARNUNG, msg);
                    }
                }
                review::height(ui, entry, p);
                if let (Some(focus), Some(req)) = (focus, self.request.as_ref()) {
                    match focus.cad(p, entry, req) {
                        Ok(()) => {
                            ui.label(crate::sprache::t("Im Auftragsbereich"));
                        }
                        Err(msg) => {
                            ui.colored_label(crate::design::WARNUNG, msg);
                        }
                    }
                }
            }
        });
        if let (Some(focus), Some(req)) = (focus, self.request.as_ref()) {
            for entry in self.items.iter().filter(|o| o.accepted) {
                if let Err(message) = entry.plan_ready(p).and_then(|_| focus.cad(p, entry, req)) {
                    ui.colored_label(crate::design::WARNUNG, message);
                }
            }
        }
        ui.collapsing(crate::sprache::t("Messbericht · aktuelle Auswahl"), |ui| {
            if !self.items.iter().any(|entry| entry.accepted) {
                ui.label(crate::sprache::t("Keine Bauteile zur Übergabe ausgewählt."));
            } else {
                ui.label(messung::text(self, p));
            }
        });
        let objekt = &self.items[i];
        let geschuetzt = objekt.locked || objekt.holes.iter().any(|o| o.locked);
        let abhaengig = self.items.iter().any(|anderes| {
            anderes.id != objekt.id
                && anderes
                    .proof
                    .opposite
                    .as_ref()
                    .is_some_and(|v| v["id"] == objekt.id)
        });
        let mut entfernen = false;
        ui.push_id(("entfernen",&objekt.id),|ui|{
            ui.collapsing(crate::sprache::t("Bauteil aus dem lokalen Aufmaß entfernen"),|ui|{
                ui.label(crate::sprache::satz!("{} und {} zugehörige Öffnungen werden aus dem Arbeitsentwurf entfernt. Ausgegebene Dateien und PLAN bleiben unverändert. Für eine Teilrückgabe genügt es, die Auswahl aufzuheben.",objekt.id,objekt.holes.len()));
                if geschuetzt || abhaengig {
                    ui.colored_label(crate::design::WARNUNG,crate::sprache::t("Fixierung oder Gegenflächenbezug zuerst am betroffenen Bauteil prüfen."));
                } else {
                    entfernen=ui.button(crate::sprache::t("Bauteil und Öffnungen lokal entfernen")).clicked();
                }
            });
        });
        if entfernen {
            let removed = self.items.remove(i);
            self.zurueckgestellt
                .retain(|_, z| !z.gehoert_zu(&removed.id));
            if self.follow == removed.id {
                self.follow.clear();
            }
            for history in self.previous.values_mut().chain(self.applied.values_mut()) {
                history.retain(|entry| entry.id != removed.id);
            }
            self.fruehere_ziele.remove(&removed.id);
            for o in &removed.holes {
                self.fruehere_ziele.remove(&o.id);
            }
            self.proposal = Value::Null;
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(crate::sprache::t("IFC und Manifest wieder einlesen"))
                .clicked()
            {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    report(self.check_pair(p, &dir));
                }
            }
            if ui
                .button(crate::sprache::t("IFC und Quellen speichern"))
                .clicked()
            {
                report(self.save_ifc(p));
            }
        });
        if !p.bezug.beispiel && p.path.is_some() {
            self.plan_ausgabe(ui, p, focus);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auftragsfokus() {
        let mut p = Plan::beispiel();
        p.hoehen
            .geschosse
            .resize_with(p.ebenen.len(), Default::default);
        let wall = p.teile.iter().find(|t| t.art == "Wand").unwrap();
        let idx = wall.geschoss;
        let key = wall.token.clone();
        let other = 1 - idx;
        p.hoehen.geschosse[idx].storey = Some("kPermanent".into());
        p.hoehen.geschosse[other].storey = Some("storey/0".into());
        let mut i = Item {
            level: p.ebenen[idx].clone(),
            ..Default::default()
        };
        let resolve = |p: &Plan, key: &str| Focus::resolve(p, &json!({"focus":[key]}));
        let storey = resolve(&p, "kPermanent").unwrap();
        assert!(storey.check(&p, &i).is_ok());
        assert!(resolve(&p, "storey/0").unwrap().check(&p, &i).is_err());
        assert!(resolve(&p, &i.level).unwrap().check(&p, &i).is_ok());
        let object = resolve(&p, &key).unwrap();
        assert!(object.check(&p, &i).is_err());
        i.target = key.clone();
        assert!(object.check(&p, &i).is_ok());
        i.level = p.ebenen[other].clone();
        assert!(object.check(&p, &i).is_err());
        assert!(storey.check(&p, &i).is_err());
        p.hoehen.geschosse[idx].storey = None;
        assert!(resolve(&p, "kPermanent").is_err());
        p.hoehen.geschosse[idx].storey = Some(key.clone());
        assert!(resolve(&p, &key).is_err());
        p.ebenen[idx] = i.level.clone();
        assert!(resolve(&p, "storey/0").is_err());
    }
    #[test]
    fn spatial_workflow() {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        let Some(exe) = std::env::var_os("SURVEY_PYTHON") else {
            return;
        };
        let mut fixtures = Command::new(exe)
            .args(["-B", "-I", "-c", include_str!("spatial_test.py")])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(fixtures.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let info: Value = serde_json::from_str(&line).unwrap();
        let root = PathBuf::from(info["root"].as_str().unwrap());
        let paths = vec![root.join("a.xyz"), root.join("b.e57")];
        let capture = worker(json!({"action":"capture","paths":paths,"unit":"m"})).unwrap();
        assert_eq!(capture["groups"].as_array().unwrap().len(), 3);
        let mut job = json!({"action":"fit","groups":capture["groups"],"refs":info["refs"],"distances":[{"label":"K-2","group":0,"indices":[1,101],"measured":4.05}],"limit":0.012,"resolution":0.014});
        let failed = worker(job.clone()).unwrap();
        assert_eq!(failed["passed"], false);
        assert!(failed["items"].as_array().unwrap().is_empty());
        let pruefung: Fit = serde_json::from_value(failed.clone()).unwrap();
        let stellen = pruefstellen::liste(&pruefung, 0.012);
        assert_eq!(stellen.len(), 1);
        assert!(stellen[0].strecke);
        assert_eq!(stellen[0].ziel(), "G1 · K-2");
        job["distances"][0]["measured"] = json!(4.005);
        let fit = worker(job).unwrap();
        assert_eq!(
            fit["registration"][0]["matrix"],
            failed["registration"][0]["matrix"]
        );
        assert!(
            (fit["registration"][0]["distances"][0]["deltaM"]
                .as_f64()
                .unwrap()
                + 0.005)
                .abs()
                < 1e-8
        );
        assert_eq!(fit["passed"], true);
        let mut target = json!({"action":"fit","groups":capture["groups"],"refs":info["refs"],"limit":0.012,"resolution":0.014,
            "focus":{"id":"W","geom":[0.,0.,0.,0.,5.,3.,0.]}});
        let local = worker(target.clone()).unwrap();
        assert_eq!(
            local["registration"][0]["matrix"],
            fit["registration"][0]["matrix"]
        );
        assert_eq!(local["items"].as_array().unwrap().len(), 1);
        assert!(local["preview"].as_array().unwrap().iter().all(|pt| pt[2]
            .as_f64()
            .unwrap()
            .abs()
            < 0.17));
        target["focus"]["geom"][1] = json!(100.);
        assert!(worker(target).is_err());
        let mut s = Survey {
            capture: serde_json::from_value(capture).unwrap(),
            fit: serde_json::from_value(fit).unwrap(),
            paths,
            level: "EG".into(),
            area: "Test".into(),
            origin: "synthetisch".into(),
            witness: "Messreihe".into(),
            limit: 0.012,
            resolution: 0.014,
            consent: true,
            ..Default::default()
        };
        let original = s.fit.clone();
        // Evaluate the rotated E57 station as a subsequent visit to the XYZ wall.
        let mut blocks = vec![];
        for (n, key) in ["base", "new"].iter().enumerate() {
            blocks.push(json!({"run":key,"groups":[s.capture.groups[n]],"registration":[s.fit.registration[n]]}));
        }
        let job = json!({"action":"joint","blocks":blocks,"base":"base","geom":[0.,0.,0.,0.,5.,3.,0.],"resolution":s.resolution});
        let d: Detection = serde_json::from_value(worker(job).unwrap()).unwrap();
        assert_eq!(d.holes.len(), 1);
        assert_eq!(d.evidence.as_array().unwrap().len(), 2);
        let mut wall = Item {
            geom: [0., 0., 0., 0., 5., 3., 0.],
            kind: "Wand".into(),
            ..Default::default()
        };
        nachtrag::update(&mut wall, &d, "new", 0).unwrap();
        wall.holes[0].target = "PLAN".into();
        wall.holes[0].locked = true;
        assert!(nachtrag::update(&mut wall, &d, "new", 0).is_err());
        assert_eq!(wall.holes[0].target, "PLAN");
        s.apply();
        assert_eq!(s.counts().1, 18);
        s.fit = original.clone();
        s.apply();
        assert_eq!(s.counts().1, 18);
        let p = Plan::beispiel();
        let i = &mut s.items[0];
        i.set(6, 0.2).unwrap();
        i.checked = true;
        i.witness = "Kontrolle".into();
        i.accepted = true;
        assert!(s.package(&p, true).is_err());
        i_confirm(&mut s.items[0]);
        let restored: Survey = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        let mut request = restored.package(&p, true).unwrap();
        assert_eq!(
            request["items"][0]["measurementReport"]["openings"][0]["checkId"],
            "Feldbuch F"
        );
        assert!(messung::text(&restored, &p).contains("K-2"));
        let mut correction = restored.clone();
        correction.revise_registration(0).unwrap();
        assert_eq!(correction.refs.len(), 12);
        assert_eq!(correction.distances[0].measured, Some(4.005));
        assert!(correction.items[0].correcting && !correction.items[0].accepted);
        request["action"] = json!("ifc");
        let model = worker(request.clone()).unwrap();
        request["text"] = model["text"].clone();
        request["ifcIds"] = model["ids"].clone();
        request["action"] = json!("check_model");
        assert_eq!(worker(request).unwrap()["count"], 3);
        let key = s.items[0].run.clone();
        let before = s.items[0].clone();
        s.fit = original.clone();
        s.witness = "zweite Aufnahme".into();
        s.follow = before.id.clone();
        s.apply();
        let added = s.items[0].pending.keys().next().unwrap().clone();
        let mut inside = s.items[0].pending[&added].clone();
        inside.geom = s.items[0].geom;
        let theta = inside.geom[3].to_radians();
        inside.geom[0] -= 0.25 * theta.sin();
        inside.geom[1] += 0.25 * theta.cos();
        let (min, max) = review::depth(&s.items[0], &inside).unwrap();
        assert!((max - 0.25).abs() < 1e-8);
        let mut updated = s.items[0].clone();
        updated.pending.remove(&added);
        review::assign_depth(&mut updated, "Test", &added, min, max);
        updated.supplements.insert(added.clone(), inside);
        assert!(review::proof(&updated).is_err());
        s.applied.insert(added.clone(), vec![updated.clone()]);
        s.items[0] = updated;
        assert!(s.items[1].pending.is_empty());
        s.items[1].set(0, 7.).unwrap();
        s.retract(&added);
        assert_eq!(s.items[0], before);
        assert_eq!(s.items[1].geom[0], 7.);
        s.items[1].edited = false;
        s.retract(&key);
        assert_eq!(s.items.len(), 1);
        let mut photos = (0..9)
            .step_by(2)
            .map(|i| root.join(format!("{i}.jpg")))
            .collect::<Vec<_>>();
        let clouds = [root.join("c.laz"), root.join("c.ply")];
        let scan = worker(json!({"action":"capture","paths":clouds,"unit":"mm"})).unwrap();
        assert_eq!(scan["groups"][0]["size"], 400);
        assert_eq!(scan["groups"][0]["key"], scan["groups"][1]["key"]);
        assert_eq!(scan["groups"][1]["sample"][1], json!([1., 0.04, 0., 0.]));
        let lokal = worker(json!({"action":"local_scan","file":scan["files"][0],"group":scan["groups"][0],"paths":clouds,"resolution":0.02})).unwrap();
        assert_eq!(lokal["used"], 400);
        let mut station = Survey {
            consent: true,
            paths: clouds.to_vec(),
            resolution: 0.02,
            capture: serde_json::from_value(scan.clone()).unwrap(),
            ..Default::default()
        };
        let vorher = sha(&station);
        let ctx = Context::default();
        let mut bilder = Messbilder::default();
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(720., 620.))),
                ..Default::default()
            },
            |c| {
                CentralPanel::default().show(c, |ui| {
                    let id = Id::new("lokale Probe");
                    ui.data_mut(|d| d.insert_temp(id.with("group"), 0usize));
                    station.consent = false;
                    assert!(station::oeffnen(ui, id, &station, lokal.clone()).is_err());
                    station.consent = true;
                    for (key, value) in [
                        ("passed", json!(true)),
                        ("key", json!("andere")),
                        ("frame", json!("plan")),
                        ("source", scan["files"][1]["sha"].clone()),
                    ] {
                        let mut falsch = lokal.clone();
                        falsch[key] = value;
                        assert!(station::oeffnen(ui, id, &station, falsch).is_err());
                    }
                    station::oeffnen(ui, id, &station, lokal.clone()).unwrap();
                    assert!(station::zeigen(
                        ui,
                        id,
                        &station,
                        &station.capture.groups[0],
                        &mut bilder
                    )
                    .is_none());
                    station::ausblenden(ui);
                });
            },
        );
        assert!(!station.ready());
        assert_eq!(sha(&station), vorher);
        crate::atelier::agentenlauf::heif_pruefen(&root.join("c.heic"));
        photos.push(root.join("c.heic"));
        photos.push(root.join("tour.mp4"));
        photos.push(root.join("a.xyz"));
        let result = worker(json!({"action":"capture","paths":photos,"unit":"m"})).unwrap();
        assert!(
            result["files"][5]["observations"][0]["sharpness"]
                .as_f64()
                .unwrap()
                > 12.
        );
        let group = result["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["metric"] == false)
            .unwrap();
        assert!(group["size"].as_u64().unwrap() > 30);
        assert!(group["cameras"]
            .as_object()
            .unwrap()
            .values()
            .flat_map(|c| c["connections"].as_array().unwrap())
            .any(|link| link["shared"].as_u64().unwrap() > 0));
        let name = group["cameras"]
            .as_object()
            .unwrap()
            .values()
            .next()
            .unwrap()["view"]
            .as_str()
            .unwrap();
        let (file, frame) = result["files"]
            .as_array()
            .unwrap()
            .iter()
            .find_map(|f| {
                f["observations"]
                    .as_array()?
                    .iter()
                    .position(|o| o["view"] == name)
                    .map(|i| (f, i))
            })
            .unwrap();
        let mut job = json!({"action":"frame","file":file,"frame":frame,"paths":photos,
            "marking":{"key":group["key"],"row":0,"view":name,"sha":file["sha"],"pts":file["observations"][frame]["pts"]}});
        let original_mark = worker(job.clone()).unwrap();
        assert_eq!(original_mark["marking"], job["marking"]);
        assert!(original_mark["image"].is_string());
        job["marking"]["view"] = json!("fremd");
        assert!(worker(job).is_err());
        let original = |n: usize| {
            worker(
                json!({"action":"observe","group":group,"point":0,"files":result["files"],"paths":photos,"viewIndex":n}),
            )
        };
        let evidence = original(0).unwrap();
        assert!(evidence["image"].is_string());
        assert_eq!(evidence["key"], group["key"]);
        let next = original(1).unwrap();
        assert_eq!(next["viewIndex"], 1);
        assert_ne!(
            (&next["source"], &next["pts"]),
            (&evidence["source"], &evidence["pts"])
        );
        assert!(original(evidence["pixels"].as_array().unwrap().len()).is_err());
        fixtures.stdin.take().unwrap().write_all(b"\n").unwrap();
        assert!(fixtures.wait().unwrap().success());
    }
    fn i_confirm(i: &mut Item) {
        i.proof.reference = "Kanten separat".into();
        i.proof.depth_ref = "D".into();
        i.proof.depth_control = "D2".into();
        i.proof.measured = [5., 3., 0.2];
        i.proof.tolerance = 0.012;
        i.holes[0].control = messung::Opening {
            reference: "Feldbuch F".into(),
            measured: [Some(1.), Some(0.88), Some(1.12), Some(1.4)],
            from_end: false,
        };
        i.holes[0].evidence = "Testansicht".into();
        i.holes[0].confirmed = true;
        i.holes[0].kind = "Fenster".into();
    }
}
