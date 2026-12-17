//! Räumliches Aufmaß. Messläufe bleiben getrennt von bearbeitbaren Objekten.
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
    let key = root.with("stop");
    let flag = ui.data_mut(|d| d.get_temp::<Stop>(key));
    let ai = flag.is_some();
    if ui
        .button(if ai {
            "KI-Anfrage abbrechen"
        } else {
            "Ergebnis verwerfen"
        })
        .clicked()
    {
        if let Some(flag) = flag {
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        ui.data_mut(|d| {
            d.remove::<Task>(root);
            d.remove::<Stop>(key);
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
    group: usize,
    index: usize,
    target: [f64; 3],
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
    kind: String,
    geom: [f64; 7],
    holes: Vec<[f64; 4]>,
    error: f64,
    evidence: Value,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
struct Fit {
    registration: Vec<Value>,
    passed: bool,
    preview: Vec<[f64; 4]>,
    items: Vec<Detection>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
struct Hole {
    id: String,
    kind: String,
    rect: [f64; 4],
    confirmed: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
struct Item {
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
    pub detail: bool,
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
    paths: Vec<PathBuf>,
    capture: Capture,
    refs: Vec<RefPoint>,
    limit: f64,
    resolution: f64,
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
    for token in r["focus"].as_array().ok_or("Fokus fehlt")? {
        let s = token.as_str().ok_or("Fokus ungültig")?;
        if p.teile.iter().filter(|o| o.token == s).count()
            + p.ebenen.iter().filter(|l| *l == s).count()
            != 1
        {
            return Err(format!("Fokus {s} nicht eindeutig in PLAN"));
        }
    }
    Ok(r)
}
impl Item {
    fn valid(&self, p: &Plan, ifc: bool) -> Resultat<()> {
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
        if ifc && t <= 0. {
            return Err("Dicke fehlt für IFC.".into());
        }
        for (i, hole) in self.holes.iter().enumerate() {
            let [u, v, a, b] = hole.rect;
            if self.kind != "Wand"
                || !hole.confirmed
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
    fn verify(&self) -> Resultat<()> {
        if self.registration.is_empty()
            || self.groups.len() != self.registration.len()
            || self.limit <= 0.
            || self.files.is_empty()
            || !self.consent
            || self.witness.trim().is_empty()
        {
            return Err("Messlauf unvollständig".into());
        }
        for r in &self.registration {
            let errors = r["errors"].as_array().ok_or("Restfehler fehlen")?;
            let mut ids = BTreeSet::new();
            let mut fit = 0;
            let mut control = 0;
            for e in errors {
                if !ids.insert(e["index"].as_u64().ok_or("Punkt fehlt")?)
                    || e["residual"]
                        .as_f64()
                        .is_none_or(|v| v < 0. || v > self.limit)
                {
                    return Err("Kontrolle doppelt oder außerhalb der Grenze".into());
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
        self.fit = Default::default();
        self.consent = false;
        self.proposal = Value::Null;
    }
    pub fn ready(&self) -> bool {
        self.consent
            && self.fit.passed
            && !self.fit.items.is_empty()
            && !self.witness.trim().is_empty()
            && !self.area.trim().is_empty()
            && !self.level.is_empty()
    }
    pub fn advice(&self) -> String {
        if self.ready() {
            return format!(
                "{} Flächen erkannt. Lücken sind ungeprüft. Geschützte Kanten bleiben erhalten.",
                self.fit.items.len()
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
        let mut groups = Vec::new();
        for group in &self.capture.groups {
            let mut g = serde_json::to_value(group).unwrap();
            g.as_object_mut().unwrap().remove("sample");
            groups.push(g)
        }
        let run = Run {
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
        };
        let key = sha(&run);
        if self.runs.contains_key(&key) {
            self.fit.items.clear();
            return;
        }
        let mut replaced = vec![];
        let mut matched = BTreeSet::new();
        self.proposal = Value::Null;
        for source in &self.fit.items {
            let old = self.items.iter().position(|i| {
                let a = i.source.geom;
                let b = source.geom;
                i.level == self.level
                    && i.kind == source.kind
                    && !matched.contains(&i.id)
                    && (0..3).all(|n| (a[n] - b[n]).abs() < 0.25)
                    && (a[3] - b[3]).abs() < 5.
                    && (a[4] - b[4]).abs() < 0.5
            });
            let id = if let Some(j) = old {
                let i = &mut self.items[j];
                matched.insert(i.id.clone());
                if i.locked || i.edited || i.accepted {
                    i.pending.insert(key.clone(), source.clone());
                    i.accepted = false;
                    continue;
                }
                replaced.push(i.clone());
                i.id.clone()
            } else {
                self.seq += 1;
                format!("S-{}-{}", &key[..10], self.seq)
            };
            let mut item = Item {
                id: id.clone(),
                level: self.level.clone(),
                kind: source.kind.clone(),
                geom: source.geom,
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
        self.items.retain(|i| i.run != run || i.edited || i.locked);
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
        }
        self.selected = 0;
        self.proposal = Value::Null;
    }
    fn package(&self, p: &Plan, ifc: bool) -> Resultat<Value> {
        current(p)?;
        let selected = self.items.iter().filter(|i| i.accepted).collect::<Vec<_>>();
        if selected.is_empty() {
            return Err("Geprüfte Bauteile auswählen.".into());
        }
        let mut runs = BTreeMap::new();
        let mut ids = BTreeSet::new();
        let mut targets = BTreeSet::new();
        let mut elements = vec![];
        for i in selected {
            i.valid(p, ifc).map_err(|e| format!("{} · {e}", i.id))?;
            if !ids.insert(i.id.clone()) || (!i.target.is_empty() && !targets.insert(&i.target)) {
                return Err("Doppelter Objektbezug.".into());
            }
            for h in &i.holes {
                if !ids.insert(h.id.clone()) {
                    return Err("Doppelte Öffnung".into());
                }
            }
            if !i.pending.is_empty() {
                return Err(format!("{} · Nachaufnahme zuerst abgleichen.", i.id));
            }
            for run_id in std::iter::once(&i.run).chain(i.supplements.keys()) {
                if runs.contains_key(run_id) {
                    continue;
                }
                let r = self.runs.get(run_id).ok_or("Messlauf fehlt")?;
                if sha(r) != *run_id {
                    return Err("Messlauf verändert".into());
                }
                r.verify()?;
                let mut v = serde_json::to_value(r).unwrap();
                v.as_object_mut().unwrap().remove("paths");
                runs.insert(run_id.clone(), v);
            }
            let mut value = serde_json::to_value(i).unwrap();
            let t = i.geom[6];
            value["thicknessM"] = json!((t > 0.).then_some(t));
            value["open"] = if t > 0. {
                json!([])
            } else {
                value["geom"][6] = Value::Null;
                json!(["thicknessM"])
            };
            value["source"]["geom"][6] = Value::Null;
            for h in value["holes"].as_array_mut().unwrap() {
                h["host"] = json!(i.id)
            }
            elements.push(value);
        }
        let payload = json!({"project":p.bezug.projekt_id,"base":p.bezug,"fixtureOnly":p.bezug.beispiel,"unit":"m","frame":"PLAN XYZ Z-up","geometryFields":["x","y","z","angleDeg","width","heightOrSpan","thickness"],"items":elements,"runs":runs});
        if ifc {
            return Ok(payload);
        }
        let req = self.request.as_ref().ok_or("Bitte Auftrag verknüpfen.")?;
        if bind(p)? != *req {
            return Err("Auftrag veraltet".into());
        }
        let focus = req["focus"].as_array().ok_or("Fokus fehlt")?;
        for i in self.items.iter().filter(|i| i.accepted) {
            if !focus.is_empty()
                && !focus.iter().any(|v| {
                    v.as_str() == Some(i.level.as_str()) || v.as_str() == Some(i.target.as_str())
                })
            {
                return Err(format!("{} liegt außerhalb des Auftrags.", i.id));
            }
        }
        planauftrag::rueckgabe(req, &p.bezug.digest, payload)
    }
    #[cfg(windows)]
    fn save(&self, p: &Plan, ifc: bool) -> Resultat<String> {
        let Some(dir) = rfd::FileDialog::new().pick_folder() else {
            return Ok("Abgebrochen".into());
        };
        let mut data = self.package(p, ifc)?;
        let mut files = vec![];
        if ifc {
            let mut q = data.clone();
            q["action"] = json!("ifc");
            let result = worker(q)?;
            current(p)?;
            data["ifcIds"] = result["ids"].clone();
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
        files.push((
            if ifc {
                "Quellen.json"
            } else {
                "survey.candidates.json"
            },
            bytes.clone(),
        ));
        for (name, _) in &files {
            if dir.join(name).exists() {
                return Err(format!("{name} vorhanden. Freien Ordner wählen."));
            }
        }
        if !ifc {
            let base = planauftrag::register()?
                .parent()
                .ok_or("Registerpfad fehlt")?
                .join("survey");
            std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
            let path = base.join(sha(&data["request"]["operationId"]));
            let fingerprint = sha(&data);
            match std::fs::File::create_new(&path) {
                Ok(mut f) => f
                    .write_all(fingerprint.as_bytes())
                    .map_err(|e| e.to_string())?,
                Err(_) if std::fs::read_to_string(path).ok() == Some(fingerprint) => (),
                Err(_) => {
                    return Err(
                        "Operation bereits anders belegt. Neuen Auftrag in PLAN wählen.".into(),
                    )
                }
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
        ui.label(name);
        ui.add(TextEdit::singleline(s).desired_width(200.));
    });
}
fn number(ui: &mut Ui, label: &str, v: &mut f64) {
    ui.label(label);
    ui.add(DragValue::new(v).speed(0.001).max_decimals(5));
}
fn level(ui: &mut Ui, p: &Plan, value: &mut String) {
    ComboBox::from_label("Geschoss")
        .selected_text(if value.is_empty() {
            "auswählen"
        } else {
            value.as_str()
        })
        .show_ui(ui, |ui| {
            for name in &p.ebenen {
                ui.selectable_value(value, name.clone(), name);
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
        if ui.button("Grundriss").clicked() {
            yaw = 0.;
            pitch = 90.;
        }
        if ui.button("Ansicht").clicked() {
            yaw = 0.;
            pitch = 0.;
        }
        ui.add(Slider::new(&mut yaw, -180.0..=180.).text("Drehung"));
        ui.add(Slider::new(&mut pitch, -90.0..=90.).text("Neigung"));
        ui.add(Slider::new(&mut zoom, 0.5..=10.).text("Zoom"));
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
fn item_editor(ui: &mut Ui, p: &Plan, item: &mut Item) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("{} · {}", item.kind, item.id));
        ui.checkbox(&mut item.locked, "Geometrie fixieren");
    });
    ui.label(format!(
        "95 % der Punkte innerhalb {:.1} mm · {} Quellen",
        item.source.error * 1000.,
        item.source.evidence.as_array().map_or(0, Vec::len)
    ));
    ui.collapsing("Quellpunkte und ursprüngliche Geometrie", |ui| {
        ui.monospace(serde_json::to_string_pretty(&item.source).unwrap());
    });
    let mut choice = None;
    for (key, befund) in &item.pending {
        ui.push_id(key, |ui| {
            ui.label(format!(
                "Nachaufnahme {} · bisher {:?} · neu {:?}",
                key.chars().take(10).collect::<String>(),
                item.geom,
                befund.geom
            ));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Als Zusatzbeleg behalten").clicked() {
                    choice = Some((key.clone(), 1))
                }
                if ui
                    .add_enabled(!item.locked, Button::new("Umriss aktualisieren"))
                    .clicked()
                {
                    choice = Some((key.clone(), 2))
                }
                if ui.button("Befund verwerfen").clicked() {
                    choice = Some((key.clone(), 0))
                }
            });
        });
    }
    if let Some((key, action)) = choice {
        if let Some(d) = item.pending.remove(&key) {
            if action == 2 {
                item.geom[..6].copy_from_slice(&d.geom[..6]);
                for h in &mut item.holes {
                    h.confirmed = false;
                }
            }
            if action > 0 {
                item.supplements.insert(key, d);
                item.changed();
            }
        }
    }
    let before = item.clone();
    ui.add_enabled_ui(!item.locked, |ui| {
        level(ui, p, &mut item.level);
        field(ui, "PLAN-Objekt · optional", &mut item.target);
        ui.label("Meter · Winkel in Grad · 0 bei Dicke bedeutet offen");
        ui.horizontal_wrapped(|ui| {
            for (k, v) in item.geom.iter_mut().enumerate() {
                number(
                    ui,
                    if k == 5 && item.kind == "Decke" {
                        "Tiefe"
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
                    ui.horizontal_wrapped(|ui| {
                        for kind in ["Öffnung", "Fenster", "Tür"] {
                            ui.selectable_value(&mut h.kind, kind.into(), kind);
                        }
                        if ui.button("Verwerfen").clicked() {
                            remove = Some(n)
                        }
                    });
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
                        "Rand am Original belegt · keine Verdeckung",
                    );
                });
            }
            if let Some(i) = remove {
                item.holes.remove(i);
            }
            if ui.button("Öffnung ergänzen").clicked() {
                let index = item
                    .holes
                    .iter()
                    .filter_map(|h| h.id.rsplit_once("/O")?.1.parse::<usize>().ok())
                    .max()
                    .unwrap_or(0)
                    + 1;
                item.holes.push(Hole {
                    id: format!("{}/O{index}", item.id),
                    kind: "Öffnung".into(),
                    ..Default::default()
                });
            }
        }
    });
    if before != *item {
        item.changed()
    }
    field(ui, "Nachaufnahme", &mut item.note);
    if ui.button("Messauftrag anlegen").clicked() {
        item.note=format!("{} · {} bei X {:.3}, Y {:.3}, Z {:.3} m. Gegenfläche und Laibung mit Maßstab erfassen, unabhängige Strecke prüfen.",item.level,item.id,item.geom[0],item.geom[1],item.geom[2]);
    }
    field(ui, "Messbeleg und Korrekturgrund", &mut item.witness);
    ui.checkbox(&mut item.checked, "Abmessungen, Lage und Sperren geprüft");
    match item.valid(p, false) {
        Err(e) => {
            item.accepted = false;
            ui.label(e);
        }
        Ok(()) => {
            ui.checkbox(&mut item.accepted, "Für Übergabe auswählen");
        }
    }
}
fn start(ui: &Ui, key: Id, job: Value) {
    let t: Task = Default::default();
    ui.data_mut(|d| d.insert_temp(key, t.clone()));
    let ctx = ui.ctx().clone();
    let stop = if job["action"] == "ai" {
        let flag: Stop = Default::default();
        ui.data_mut(|d| d.insert_temp(key.with("stop"), flag.clone()));
        Some(flag)
    } else {
        None
    };
    std::thread::spawn(move || {
        let action = job["action"].clone();
        let res = crate::pilot::controlled_worker(job, stop)
            .map(|data| json!({"action":action,"value":data}));
        *t.lock().unwrap() = Some(res);
        ctx.request_repaint();
    });
}
impl Survey {
    fn tool(&mut self) -> Resultat<Option<String>> {
        if self.proposal["context"] != sha(&self.items) {
            return Err("Auswahl verändert. Vorschlag aktualisieren.".into());
        }
        let a = &self.proposal["args"];
        let tool = self.proposal["tool"].as_str().ok_or("Werkzeug fehlt")?;
        if matches!(tool, "capture" | "reconstruct" | "register") {
            return Ok(Some(tool.into()));
        }
        let index = a["index"].as_u64().ok_or("Auswahl fehlt")? as usize;
        let item = self.items.get_mut(index).ok_or("Bauteil fehlt")?;
        match tool {
            "select" => (),
            "resurvey" => item.note = a["reason"].as_str().ok_or("Begründung fehlt")?.into(),
            "correct" => {
                let axis = LABELS
                    .iter()
                    .position(|k| a["field"] == *k)
                    .ok_or("Feld fehlt")?;
                item.set(axis, a["value"].as_f64().ok_or("Maß fehlt")?)?;
            }
            _ => return Err("Unbekanntes Werkzeug".into()),
        }
        self.selected = index;
        Ok(None)
    }
    fn receive(&mut self, res: Value) -> Resultat<String> {
        let data = res["value"].clone();
        match res["action"].as_str() {
            Some("capture") => {
                self.capture = serde_json::from_value(data).map_err(|e| e.to_string())?;
                self.refs.clear();
                self.fit = Default::default();
                Ok("Quellen verarbeitet. Jetzt Passpunkte wählen.".into())
            }
            Some("fit") => {
                self.fit = serde_json::from_value(data).map_err(|e| e.to_string())?;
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
            Some("ai") => {
                self.proposal = data;
                self.proposal["context"] = json!(sha(&self.items));
                Ok("Lokaler KI-Vorschlag · noch nicht angewandt".into())
            }
            Some("observe") => Ok(serde_json::to_string_pretty(&data).unwrap()),
            _ => Err("Unbekanntes Ergebnis".into()),
        }
    }
    pub fn ai(&mut self, ui: &mut Ui, p: &Plan, pilot: &Pilot, active: [bool; 3]) {
        let root = Id::new(("spatial", &p.bezug.digest, &pilot.paths, active));
        if ui.data_mut(|d| d.get_temp::<Task>(root)).is_some() {
            ui.label("Werkzeug läuft …");
            if ui
                .data_mut(|d| d.get_temp::<Stop>(root.with("stop")))
                .is_some()
            {
                cancel(ui, root);
            }
            return;
        }
        let count = pilot.paths.len();
        let mut launch = None;
        let ctx = ui.ctx().clone();
        let report = |res: Resultat<String>| {
            ctx.data_mut(|d| d.insert_temp(root.with("ai-error"), res.unwrap_or_else(|e| e)))
        };
        ui.collapsing("Astra · lokale KI",|ui|{
 ui.label("Lokaler Server · bis zu 50 Sekunden. Nur Frage, Objekttypen, Indizes und Status. Keine vertraulichen Angaben eingeben.");
 if let Some(msg)=ui.data_mut(|d|d.get_temp::<String>(root.with("message"))){if msg.contains("KI")||msg.contains("Werkzeug")||msg.contains("Abgebrochen"){ui.label(msg);}}
 ui.text_edit_multiline(&mut self.prompt);
 if ui.button("Werkzeug vorschlagen").clicked(){
 self.proposal=Value::Null;
 let items=self.items.iter().enumerate().map(|(i,x)|json!({"index":i,"kind":x.kind,"locked":x.locked,"checked":x.checked})).collect::<Vec<_>>();
 launch=Some(json!({"action":"ai","prompt":self.prompt,"items":items,"files":count,"references":self.refs.len()}));
 }
 if !self.proposal.is_null(){
 ui.strong(self.proposal["tool"].as_str().unwrap_or_default());
 ui.label(self.proposal["args"]["reason"].as_str().unwrap_or_default());
 if let Some(i)=self.proposal["args"]["index"].as_u64().and_then(|i|self.items.get(i as usize)){ui.label(format!("{} · {}",i.kind,i.id));}
 if let Some(mut value)=self.proposal["args"]["value"].as_f64(){number(ui,self.proposal["args"]["field"].as_str().unwrap_or("Wert"),&mut value);self.proposal["args"]["value"]=json!(value);}
 if ui.button("Vorschlag anwenden").clicked(){
 match self.tool(){Ok(tool)=>{if let Some(action)=tool{launch=Some(json!({"action":if action=="register"{"fit"}else{"capture"}}))}self.proposal=Value::Null;}
 Err(e)=>report(Err(e))}
 }
 if ui.button("Vorschlag verwerfen").clicked(){self.proposal=Value::Null;}
 }
 });

        if let Some(q) = launch {
            ui.data_mut(|d| d.insert_temp(root.with("ai-request"), q));
        }
    }
    pub fn show(&mut self, ui: &mut Ui, p: &Plan, pilot: &Pilot, active: [bool; 3]) {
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
                    d.remove::<Stop>(root.with("stop"));
                });
                report(res.and_then(|mut v| {
                    if let Some(image) = v["value"]
                        .as_object_mut()
                        .and_then(|o| o.remove("image"))
                        .and_then(|x| x.as_str().map(str::to_owned))
                    {
                        ui.data_mut(|d| d.insert_temp(root.with("image"), image));
                    } else {
                        ui.data_mut(|d| d.remove::<String>(root.with("image")));
                    }
                    self.receive(v)
                }));
            } else {
                ui.spinner();
                ui.label("Astra verarbeitet die Auswahl lokal …");
                cancel(ui, root);
                return;
            }
        }
        if let Some(text) = ui.data_mut(|d| d.get_temp::<String>(msg)) {
            ui.label(text);
        }
        let picture = ui.data_mut(|d| d.get_temp::<String>(root.with("image")));
        if let Some(t) = picture.and_then(|x| Pilot::texture(ui, &x)) {
            ui.image((
                t.id(),
                t.size_vec2() * (ui.available_width() / t.size_vec2().x).min(1.),
            ));
        }
        let mut launch: Option<Value> = None;
        if !p.bezug.beispiel {
            ui.horizontal_wrapped(|ui| {
                if ui.button("PLAN-Auftrag verknüpfen").clicked() {
                    report(bind(p).map(|r| {
                        self.request = Some(r);
                        "Auftrag gebunden".into()
                    }));
                }
                if let Some(r) = &self.request {
                    ui.label(format!("{} · Fokus {}", r["operationId"], r["focus"]));
                    if ui.button("Lösen").clicked() {
                        self.request = None;
                    }
                }
            });
        } else {
            ui.label("Beispielstand · für eigene Projekte zuerst eine .kplan öffnen.");
        }
        if let Some(q) = ui.data_mut(|d| d.remove_temp::<Value>(root.with("ai-request"))) {
            launch = Some(q);
        }
        if let Some(e) = ui.data_mut(|d| d.remove_temp::<String>(root.with("ai-error"))) {
            report(Err(e));
        }
        field(ui, "Aufnahmebereich", &mut self.area);
        level(ui, p, &mut self.level);
        let origin = self.origin.clone();
        let unit = self.unit.clone();
        let use_planes = self.planes;
        field(ui, "Herkunft", &mut self.origin);
        ui.horizontal_wrapped(|ui| {
            ui.label("XYZ · PCD · LAS");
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
                "XYZ als lokale Ebenen mit zugehöriger _polygon_0.json einpassen",
            );
        } else {
            self.planes = false;
        }
        if use_planes != self.planes
            || origin != self.origin
            || unit != self.unit
            || self.paths != paths
        {
            self.reset_selection();
            self.paths = paths.clone();
        }
        ui.collapsing(format!("{} aktive Dateien", paths.len()), |ui| {
            for path in &paths {
                ui.label(path.display().to_string());
            }
        });
        ui.checkbox(
            &mut self.consent,
            "Einwilligung zur lokalen Verarbeitung dieser Quellen liegt vor",
        );
        if !self.consent {
            self.capture = Default::default();
            self.fit = Default::default();
            self.refs.clear();
        }
        if ui.button("Räumlich rekonstruieren").clicked() {
            launch = Some(json!({"action":"capture"}));
        }
        if !self.capture.groups.is_empty() {
            ui.collapsing("Kameras, Bildzeiten und Stationen", |ui| {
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
            });
            let old = (
                self.refs.clone(),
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
                            if g.metric {
                                "Station · m"
                            } else {
                                "Bildverband · relativ"
                            },
                            g.size
                        ),
                    );
                }
            });
            ui.data_mut(|d| d.insert_temp(root.with("group"), group));
            let g = &self.capture.groups[group];
            ui.label("Punkt anklicken und seine PLAN-Koordinaten in Metern eintragen. Mindestens drei Passpunkte und eine unabhängige Kontrolle je Gruppe.");
            if let Some(index) = canvas(ui, &g.sample, &[], 0) {
                if !self
                    .refs
                    .iter()
                    .any(|r| r.group == group && r.index == index)
                {
                    self.refs.push(RefPoint {
                        group,
                        index,
                        ..Default::default()
                    });
                }
            }
            if ui.button("Punkt über Index zuordnen").clicked() {
                self.refs.push(RefPoint {
                    group,
                    ..Default::default()
                });
            }
            let mut del = None;
            for (j, r) in self
                .refs
                .iter_mut()
                .enumerate()
                .filter(|(_, r)| r.group == group)
            {
                ui.push_id(j,|ui|{
 ui.horizontal_wrapped(|ui|{
 ui.add(DragValue::new(&mut r.index).range(0..=g.size.saturating_sub(1)).prefix("#"));
 for (v,label) in r.target.iter_mut().zip(["X","Y","Z"]){number(ui,label,v);}
 ui.checkbox(&mut r.check,"Kontrolle");
 if ui.button("Original").clicked(){launch=Some(json!({"action":"observe","paths":self.paths,"files":self.capture.files,"group":g,"point":r.index}));}
 if ui.button("Entfernen").clicked(){del=Some(j)}
 });});
            }
            if let Some(i) = del {
                self.refs.remove(i);
            }
            number(ui, "Kontrollgrenze in m", &mut self.limit);
            number(ui, "Ebenentoleranz in m", &mut self.resolution);
            field(ui, "Prüfperson, Datum, Messart", &mut self.witness);
            ui.checkbox(&mut self.crop, "Bearbeitungsbereich in PLAN begrenzen");
            if self.crop {
                for (k, row) in self.bounds.iter_mut().enumerate() {
                    ui.push_id(k, |ui| {
                        ui.label(if k == 0 { "Untergrenze" } else { "Obergrenze" });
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
                    self.limit,
                    self.resolution,
                    self.crop,
                    self.bounds,
                )
            {
                self.fit = Default::default();
            }
            if ui.button("Einpassen und Flächen erkennen").clicked() {
                launch = Some(json!({"action":"fit"}));
            }
            for (j, r) in self.fit.registration.iter().enumerate() {
                ui.collapsing(
                    format!(
                        "Gruppe {} · größte Abweichung {:.1} mm",
                        j + 1,
                        r["maximum"].as_f64().unwrap_or_default() * 1000.
                    ),
                    |ui| {
                        ui.monospace(serde_json::to_string_pretty(r).unwrap());
                    },
                );
            }
            if !self.fit.preview.is_empty() {
                let preview = self
                    .fit
                    .items
                    .iter()
                    .map(|d| Item {
                        kind: d.kind.clone(),
                        geom: d.geom,
                        ..Default::default()
                    })
                    .collect::<Vec<_>>();
                ui.push_id("Überlagerung", |ui| {
                    canvas(ui, &self.fit.preview, &preview, usize::MAX);
                });
                ui.label(self.advice());
                if self.ready() && ui.button("Bauteile als Entwurf übernehmen").clicked() {
                    self.apply();
                }
            }
        }
        if let Some(mut job) = launch {
            let mut ok = true;
            if job["action"] == "capture" {
                ok = self.consent && !self.origin.trim().is_empty() && !paths.is_empty();
                job =
                    json!({"action":"capture","paths":paths,"unit":self.unit,"planes":self.planes});
            } else if job["action"] == "fit" {
                ok = self.consent
                    && !self.capture.groups.is_empty()
                    && self.limit > 0.
                    && self.resolution > 0.;
                job = json!({"action":"fit","bounds":self.crop.then_some(self.bounds),"groups":self.capture.groups,"refs":self.refs,"limit":self.limit,"resolution":self.resolution});
            }
            if ok {
                start(ui, root, job);
            } else {
                report(Err(
                    "Quellen, Einwilligung, Herkunft und Toleranzen prüfen.".into(),
                ))
            }
        }
        if self.items.is_empty() {
            return;
        }
        ui.separator();
        ui.heading(format!(
            "{} Bauteile einschließlich Öffnungen",
            self.counts().1
        ));
        self.selected = self.selected.min(self.items.len() - 1);
        canvas(ui, &[], &self.items, self.selected);
        ui.horizontal_wrapped(|ui| {
            for (j, i) in self.items.iter().enumerate() {
                ui.selectable_value(
                    &mut self.selected,
                    j,
                    format!("{} {} {}", i.kind, i.id, if i.accepted { "✓" } else { "·" }),
                );
            }
        });
        let mut undo = None;
        ui.collapsing("Messläufe und selektive Rücknahme", |ui| {
            for (key, run) in &self.runs {
                ui.push_id(key, |ui| {
                    ui.label(format!(
                        "{} · {} · {} · {}",
                        run.area,
                        run.level,
                        run.origin,
                        key.chars().take(10).collect::<String>()
                    ));
                    ui.label(format!(
                        "{} Quellen · {} Gruppen · {}",
                        run.files.len(),
                        run.groups.len(),
                        run.witness
                    ));
                    if ui
                        .button("Lauf zurücknehmen · manuelle Bearbeitungen behalten")
                        .clicked()
                    {
                        undo = Some(key.clone());
                    }
                });
            }
        });
        if let Some(key) = undo {
            self.retract(&key);
            return;
        }
        let i = self.selected;
        if self.items[i].kind == "Wand" && !self.items[i].locked {
            let [x, y, z, angle, w, h, _] = self.items[i].geom;
            let (s, c) = angle.to_radians().sin_cos();
            let mut choice = None;
            ui.collapsing("Dicke aus gemessener Gegenfläche",|ui|{
                ui.label("Nur eine nachweislich zugehörige, parallele Innenfläche wählen. Die Dicke wächst entlang der lokalen positiven Y-Achse.");
                for (j,other) in self.items.iter().enumerate(){
                    if j==i||other.kind!="Wand"||other.level!=self.items[i].level{continue}
                    let [a,b,d,theta,l,r,_]=other.source.geom;
                    let delta=(theta-angle).to_radians();
                    let distance=(b-y)*c-(a-x)*s;
                    let offset=(a-x)*c+(b-y)*s;
                    let end=offset+l*delta.cos();
                    if delta.sin().abs()>0.02||distance<=0.||offset.min(end)>=w||offset.max(end)<=0.||z>=d+r||z+h<=d{continue}
                    if ui.button(format!("{} · {:.1} mm als Messvorschlag",other.id,distance*1000.)).clicked(){
                        choice=Some((other.id.clone(),other.run.clone(),other.source.clone(),distance));
                    }
                }
            });
            if let Some((id, key, evidence, value)) = choice {
                let target = &mut self.items[i];
                target.geom[6] = value;
                target.supplements.insert(key, evidence);
                target.note =
                    format!("Dicke über Gegenfläche {id}. Zugehörigkeit und Versatz prüfen.");
                target.changed();
            }
        }
        ui.push_id(&self.items[i].id.clone(), |ui| {
            item_editor(ui, p, &mut self.items[i])
        });
        if ui.button("Nur dieses Bauteil zurücknehmen").clicked() {
            self.items.remove(i);
            self.proposal = Value::Null;
        }
        #[cfg(windows)]
        ui.horizontal_wrapped(|ui| {
            for (name, ifc) in [
                ("IFC und Quellen speichern", true),
                ("PLAN-Entwurf speichern", false),
            ] {
                if ui
                    .add_enabled(ifc || self.request.is_some(), Button::new(name))
                    .clicked()
                {
                    report(self.save(p, ifc));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spatial_workflow() {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        let Some(exe) = std::env::var_os("SURVEY_PYTHON") else {
            return;
        };
        let mut fixtures = Command::new(exe)
            .args(["-I", "-c", include_str!("spatial_test.py")])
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
        let fit=worker(json!({"action":"fit","groups":capture["groups"],"refs":info["refs"],"limit":0.012,"resolution":0.014})).unwrap();
        assert_eq!(fit["passed"], true);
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
        s.apply();
        assert_eq!(s.counts().1, 18);
        s.fit = original;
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
        request["action"] = json!("ifc");
        assert!(worker(request).unwrap()["text"]
            .as_str()
            .unwrap()
            .contains("IFCRELVOIDSELEMENT"));
        let key = s.items[0].run.clone();
        s.retract(&key);
        assert_eq!(s.items.len(), 1);
        let mut photos = (0..9)
            .step_by(2)
            .map(|i| root.join(format!("{i}.jpg")))
            .collect::<Vec<_>>();
        photos.push(root.join("tour.mp4"));
        photos.push(root.join("a.xyz"));
        let result = worker(json!({"action":"capture","paths":photos,"unit":"m"})).unwrap();
        let group = result["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["metric"] == false)
            .unwrap();
        assert!(group["size"].as_u64().unwrap() > 30);
        let evidence=worker(json!({"action":"observe","group":group,"point":0,"files":result["files"],"paths":photos})).unwrap();
        assert!(evidence["image"].is_string());
        fixtures.stdin.take().unwrap().write_all(b"\n").unwrap();
        assert!(fixtures.wait().unwrap().success());
    }
    fn i_confirm(i: &mut Item) {
        i.holes[0].confirmed = true;
        i.holes[0].kind = "Fenster".into();
    }
}
