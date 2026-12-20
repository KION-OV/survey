//! Lokaler Pilot für eine frontal erfasste Wand. Maße intern in Metern.
use crate::plan::Plan;
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Pilot {
    pub paths: Vec<PathBuf>,
    pub origin: String,
    pub consent: bool,
    pub unit: String,
    pub report: Option<Report>,
    pub edges: [f64; 4],
    pub lock: bool,
    pub width: f64,
    pub depth: f64,
    pub control: f64,
    pub tolerance: f64,
    pub fit_id: String,
    pub check_id: String,
    pub witness: String,
    pub level: String,
    pub object: String,
    pub aligned: bool,
    pub confirmed: bool,
    pub accepted: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Report {
    rows: Vec<Value>,
    ratio: f64,
    width: f64,
    #[serde(rename = "box")]
    edges: [f64; 4],
    preview: String,
}
type Answer = Result<Value, String>;
type Task = Arc<Mutex<Option<Answer>>>;

pub(crate) fn worker(job: Value) -> Answer {
    controlled_worker(job, None)
}
pub(crate) fn python() -> PathBuf {
    std::env::var_os("SURVEY_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let p = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
                .join("KionovSurvey/tools312/Scripts/python.exe");
            if p.is_file() {
                p
            } else {
                PathBuf::from("python3")
            }
        })
}
pub(crate) fn controlled_worker(
    job: Value,
    stop: Option<Arc<std::sync::atomic::AtomicBool>>,
) -> Answer {
    let python = python();
    let mut cmd = Command::new(python);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let ai = job["action"] == "ai";
    let job = if !ai && job.get("action").is_some() {
        json!([
            include_str!("pilot.py"),
            include_str!("spatial.py"),
            include_str!("sfm.py"),
            job
        ])
    } else {
        job
    };
    let code = if ai {
        include_str!("astra.py")
    } else if job.is_array() {
        r#"import sys,json
base,spatial_code,SFM,job=json.loads(sys.stdin.buffer.readline())
__name__="survey"
try:
 exec(base)
 exec(spatial_code)
 print(json.dumps(spatial(job),allow_nan=False))
except Exception as error:
 print(json.dumps(dict(error=str(error) or type(error).__name__)))"#
    } else {
        include_str!("pilot.py")
    };
    let mut child = cmd
        .args(["-I", "-c", code])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Lokales Fotowerkzeug fehlt · SURVEY_PYTHON prüfen. {e}"))?;
    let mut pipe = child.stdin.take().unwrap();
    writeln!(pipe, "{job}").map_err(|e| e.to_string())?;

    let out = if ai {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(child.wait_with_output());
        });
        let since = std::time::Instant::now();
        loop {
            if stop
                .as_ref()
                .is_some_and(|s| s.load(std::sync::atomic::Ordering::Relaxed))
            {
                return Err("KI-Anfrage abgebrochen.".into());
            }
            if since.elapsed().as_secs() >= 165 {
                return Err(
                    "Zeitlimit für lokale KI erreicht. Auslastung prüfen und erneut versuchen."
                        .into(),
                );
            }
            match rx.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(result) => break result,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("Lokaler KI-Prozess beendet.".into())
                }
                Err(_) => (),
            }
        }
    } else {
        drop(pipe);
        child.wait_with_output()
    }
    .map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&out.stdout)
        .map_err(|_| String::from_utf8_lossy(&out.stderr).to_string())?;
    if let Some(e) = v["error"].as_str() {
        return Err(e.into());
    }
    Ok(v)
}
fn input(ui: &mut Ui, label: &str, value: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        ui.add(TextEdit::singleline(value).desired_width(170.));
    });
}
fn measure(ui: &mut Ui, label: &str, value: &mut f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        let mut mm = *value * 1000.;
        if ui
            .add(DragValue::new(&mut mm).range(0.0..=100000.).suffix(" mm"))
            .changed()
        {
            *value = mm / 1000.;
        }
        if *value == 0. {
            ui.label("offen");
        }
    });
}
impl Pilot {
    pub fn invalidate(&mut self) {
        self.report = None;
        self.aligned = false;
        self.confirmed = false;
        self.accepted = false;
    }
    fn registered(&self) -> usize {
        self.report.as_ref().map_or(0, |r| {
            r.rows
                .iter()
                .filter(|v| v["status"] == "Registriert")
                .count()
        })
    }
    pub fn geometry(&self) -> Result<[f64; 7], String> {
        let r = self.report.as_ref().ok_or("Bitte Aufnahmen auswerten.")?;
        if r.rows.is_empty() || r.ratio <= 0. || !self.consent || self.origin.trim().is_empty() {
            return Err("Herkunft und Einwilligung prüfen.".into());
        }
        if r.rows
            .iter()
            .any(|v| v.get("station").is_none() && v["status"] != "Duplikat")
            && self.registered() < 2
        {
            return Err("Weitere überlappende Ansicht aufnehmen.".into());
        }
        if !self.aligned || self.width <= 0. || self.fit_id.trim().is_empty() {
            return Err("Wandgrenzen und Maßbezug bestätigen.".into());
        }
        if r.width > 0. && self.width != r.width {
            return Err("Scanmaß verändert.".into());
        }
        let w = self.width;
        let h = w * r.ratio;
        let [x, z, a, b] = self.edges.map(|e| e * w);
        if !(x >= 0. && z >= 0. && a > 0. && b > 0. && x + a <= w && z + b <= h && self.confirmed) {
            return Err("Öffnungsränder am Original belegen.".into());
        }

        if self.object.trim().is_empty() || self.level.is_empty() {
            return Err("Bauteil und Geschoss zuordnen.".into());
        }
        if self.check_id.trim().is_empty()
            || self
                .check_id
                .trim()
                .eq_ignore_ascii_case(self.fit_id.trim())
            || self.witness.trim().is_empty()
            || self.control <= 0.
            || self.tolerance <= 0.
            || (self.control - h).abs() > self.tolerance + 1e-9
        {
            return Err(
                "Unabhängige Höhenkontrolle fehlt oder liegt außerhalb der Toleranz.".into(),
            );
        }
        Ok([w, h, self.depth, x, z, a, b])
    }
    pub fn advice(&self) -> String {
        match self.geometry() {
            Err(e) => format!("{e} Maßhaltige Ausgabe gesperrt."),
            Ok(_) if self.depth <= 0. => {
                "Wanddicke offen. Laibung von innen aufnehmen und nachmessen. IFC gesperrt.".into()
            }
            Ok(_) => format!(
                "{} · Wand und Öffnung am lokalen Ursprung. Höhenabweichung {:.1} mm. {}",
                self.object,
                (self.control - self.width * self.report.as_ref().unwrap().ratio) * 1000.,
                if self.accepted {
                    "Im Entwurf übernommen."
                } else {
                    "Mit dem Prüfplan als Entwurf übernehmen."
                }
            ),
        }
    }
    fn payload(&self, p: &Plan) -> Answer {
        let geometry = self.geometry()?;
        if !self.accepted || !p.ebenen.contains(&self.level) {
            return Err("Vorschlag mit Astra übernehmen und Geschoss prüfen.".into());
        }
        if let Some(path) = &p.path {
            if Plan::oeffnen(path, &false.into())?.bezug != p.bezug {
                return Err("PLAN wurde geändert. Bitte neu zuordnen.".into());
            }
        }
        let r = self.report.as_ref().unwrap();
        let mut checked = std::collections::HashMap::new();
        for row in &r.rows {
            let path = self
                .paths
                .iter()
                .find(|f| f.file_name().and_then(|s| s.to_str()) == row["file"].as_str())
                .ok_or("Quelle fehlt")?;
            if row["sha"].as_str().is_none() {
                return Err("Prüfwert fehlt".into());
            }
            if let Some(previous) = checked.insert(path, &row["sha"]) {
                if previous != &row["sha"] {
                    return Err("Mehrdeutige Dateinamen. Quellen eindeutig benennen.".into());
                }
                continue;
            }
            let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
            let mut hash = Sha256::new();
            std::io::copy(&mut file, &mut hash).map_err(|e| e.to_string())?;
            if format!("{:x}", hash.finalize()) != row["sha"] {
                return Err("Aufnahme geändert. Erneut auswerten.".into());
            }
        }
        let id = format!("{}/{}/{}", p.bezug.projekt_id, self.level, self.object);
        let [w, h, d, x, z, a, b] = geometry;
        Ok(
            json!({"id":id,"level":self.level,"geometry":geometry,"unit":"m","frame":"wall-local XZ","base":p.bezug,
 "fixtureOnly":p.bezug.beispiel,"origin":self.origin,"consent":self.consent,"xyzUnit":self.unit,"sources":r.rows,
 "wall":{"id":id,"width":w,"height":h,"thicknessM":(d>0.).then_some(d)},
 "opening":{"id":format!("{id}/O"),"host":id,"left":x,"sill":z,"width":a,"height":b,"locked":self.lock},
 "reference":{"object":self.object,"level":self.level},"scale":{"wallWidthM":w,"basis":self.fit_id},
 "transform":{"frame":"wall-local","toPlan":null},"open":if d>0.{vec!["toPlan"]}else{vec!["toPlan","thicknessM"]},
 "fit":self.fit_id,"control":{"id":self.check_id,"height":self.control,"residual":self.control-h,"limit":self.tolerance,"record":self.witness}}),
        )
    }
    fn package(&self, p: &Plan) -> Answer {
        let mut data = self.payload(p)?;
        data.as_object_mut().unwrap().remove("geometry");
        if !p.bezug.beispiel {
            return Err(
                "PLAN muss Modellkennung, Snapshot und autorisierten Auftrag liefern.".into(),
            );
        }
        let sample: Value =
            serde_json::from_str(include_str!("../beispiele/uebergabe.json")).unwrap();
        let req = &sample["request"];
        if req["snapshotHash"] != p.bezug.digest
            || req["projectId"] != p.bezug.projekt_id
            || req["revisionId"] != p.bezug.revision
            || self.object != "W-07"
            || self.level != "EG"
        {
            return Err("P27 verlangt W-07 im EG.".into());
        }
        Ok(
            json!({"request":req,"result":{"type":"survey.candidates","baseRevision":req["revisionId"],"undoRef":req["operationId"],"automaticApproval":false,"automaticPublication":false,"payload":data}}),
        )
    }
    #[cfg(windows)]
    fn save(&self, p: &Plan, ifc: bool) -> Result<String, String> {
        let Some(dir) = rfd::FileDialog::new().pick_folder() else {
            return Ok("Abgebrochen".into());
        };
        let mut data = if ifc {
            self.payload(p)?
        } else {
            self.package(p)?
        };
        let mut files = vec![];
        if ifc {
            if self.depth <= 0. {
                return Err("Wanddicke offen".into());
            }
            let result = worker(data.clone())?;
            self.payload(p)?;
            data["ifcWall"] = result["wall"].clone();
            data["ifcOpening"] = result["opening"].clone();
            files.push((
                "Wand.ifc",
                result["text"]
                    .as_str()
                    .ok_or("IFC fehlt")?
                    .as_bytes()
                    .to_vec(),
            ));
        }
        files.push((
            if ifc {
                "Quellen.json"
            } else {
                "survey-test-01.json"
            },
            serde_json::to_vec_pretty(&data).unwrap(),
        ));
        for (name, _) in &files {
            if dir.join(name).exists() {
                return Err(format!("{name} existiert bereits. Freien Ordner wählen."));
            }
        }
        for (name, bytes) in files {
            std::fs::File::create_new(dir.join(name))
                .and_then(|mut f| f.write_all(&bytes))
                .map_err(|e| e.to_string())?;
        }
        Ok(format!("Lokaler Entwurf in {}", dir.display()))
    }
    pub(crate) fn texture(ui: &mut Ui, preview: &str) -> Option<TextureHandle> {
        let id = Id::new(("preview", preview));
        let texture = ui
            .data_mut(|d| d.get_temp::<TextureHandle>(id))
            .or_else(|| {
                let bytes = preview
                    .as_bytes()
                    .chunks_exact(2)
                    .map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok())
                    .collect::<Option<Vec<_>>>()?;
                let im = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg)
                    .ok()?
                    .to_rgba8();
                let t = ui.ctx().load_texture(
                    "Wand",
                    ColorImage::from_rgba_unmultiplied(
                        [im.width() as usize, im.height() as usize],
                        &im,
                    ),
                    TextureOptions::LINEAR,
                );
                ui.data_mut(|d| d.insert_temp(id, t.clone()));
                Some(t)
            });
        texture
    }
    fn preview(&self, ui: &mut Ui, r: &Report) {
        if let Some(t) = Self::texture(ui, &r.preview) {
            if r.ratio <= 0. {
                return;
            }
            let w = ui.available_width().min(300. / r.ratio as f32);
            let rect = ui.image((t.id(), vec2(w, w * r.ratio as f32))).rect;
            let [x, z, a, b] = self.edges.map(|n| n as f32 * w);
            ui.painter().rect_stroke(
                Rect::from_min_size(rect.left_bottom() + vec2(x, -z - b), vec2(a, b)),
                0.,
                Stroke::new(3_f32, Color32::LIGHT_GREEN),
                StrokeKind::Inside,
            );
        }
    }
    pub fn show(&mut self, ui: &mut Ui, p: &Plan, active: [bool; 3]) {
        let before = self.clone();
        let msg = Id::new(("lokales Ergebnis", &p.bezug.digest, &self.paths));
        input(ui, "Herkunft · Aufnahmeauftrag", &mut self.origin);
        ui.checkbox(
            &mut self.consent,
            "Einwilligung für diese lokale Verarbeitung liegt vor",
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("XYZ · PCD · LAS");
            for s in ["m", "mm"] {
                ui.selectable_value(&mut self.unit, s.into(), s);
            }
        });
        if self.unit != before.unit || self.origin != before.origin || !self.consent {
            self.invalidate()
        }
        let paths: Vec<_> = self
            .paths
            .iter()
            .filter(|p| crate::fach::quelle(p).is_some_and(|i| active[i]))
            .collect();
        ui.collapsing(
            format!("{} aktive Dateien · Pfade prüfen", paths.len()),
            |ui| {
                for p in &paths {
                    ui.label(p.display().to_string());
                }
            },
        );
        let job = json!({"paths":paths,"unit":self.unit});
        let key = Id::new((job.to_string(), &p.bezug.digest, &self.origin));
        let task = ui.data_mut(|d| d.get_temp::<Task>(key));
        if let Some(t) = task {
            let result = t.lock().unwrap().take();
            if !self.consent {
                ui.data_mut(|d| d.remove::<Task>(key));
            } else if let Some(res) = result {
                ui.data_mut(|d| d.remove::<Task>(key));
                match res
                    .and_then(|v| serde_json::from_value::<Report>(v).map_err(|e| e.to_string()))
                {
                    Ok(r) => {
                        self.invalidate();
                        self.width = r.width;
                        if !self.lock {
                            self.edges = r.edges;
                        }
                        self.report = Some(r);
                        ui.data_mut(|d| d.remove::<String>(msg));
                    }
                    Err(e) => ui.data_mut(|d| d.insert_temp(msg, e)),
                }
            } else {
                ui.spinner();
                ui.label("Astra prüft die Aufnahmen lokal …");
                if ui.button("Ergebnis verwerfen").clicked() {
                    ui.data_mut(|d| d.remove::<Task>(key));
                }
            }
        } else if ui
            .add_enabled(
                !paths.is_empty() && self.consent && !self.origin.trim().is_empty(),
                Button::new("Mit Astra auswerten"),
            )
            .clicked()
        {
            self.invalidate();
            let t: Task = Default::default();
            ui.data_mut(|d| d.insert_temp(key, t.clone()));
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                *t.lock().unwrap() = Some(worker(job));
                ctx.request_repaint();
            });
        }
        if let Some(text) = ui.data_mut(|d| d.get_temp::<String>(msg)) {
            ui.label(text);
        }
        let Some(r) = &self.report else { return };
        ui.strong(format!(
            "{} registrierte Ansichten · {} Belege",
            self.registered(),
            r.rows.len()
        ));
        ui.collapsing("Quellen und Zuordnung", |ui| {
            ScrollArea::vertical().max_height(190.).show(ui, |ui| {
                for (i, row) in r.rows.iter().enumerate() {
                    ui.push_id(i, |ui| {
                        ui.collapsing(
                            format!(
                                "{} · {} {}",
                                row["file"],
                                row["status"],
                                row["seconds"]
                                    .as_f64()
                                    .map(|s| format!("{s:.3} s"))
                                    .unwrap_or_default()
                            ),
                            |ui| {
                                ui.monospace(serde_json::to_string_pretty(row).unwrap());
                            },
                        );
                    });
                }
            });
        });
        self.preview(ui, r);
        ui.label("Relative Wandansicht · Bildrand = Wandrand. Nur frontal, links nach rechts und vollständig erfasst verwenden.");
        if r.width == 0. {
            measure(ui, "Gemessene Breite", &mut self.width);
        } else {
            ui.label(format!("Scanbreite {:.3} m", self.width));
        }
        input(ui, "Einpassung · ID", &mut self.fit_id);
        ui.checkbox(
            &mut self.aligned,
            "Alle Stationen und Bilder zeigen dieselben Wandgrenzen und Achsen",
        );
        input(ui, "Wandkennung", &mut self.object);
        ui.horizontal_wrapped(|ui| {
            for (i, level) in p.ebenen.iter().enumerate() {
                ui.selectable_value(&mut self.level, level.clone(), p.ebenentext(i));
            }
        });
        ui.checkbox(&mut self.lock, "Öffnung bei Nachaufnahme fixieren");
        ui.add_enabled_ui(!self.lock, |ui| {
            ui.label("Öffnung ab links unten · in Prozent der Wandbreite");
            ui.horizontal_wrapped(|ui| {
                for (label, v) in ["Links", "Brüstung", "Breite", "Höhe"]
                    .into_iter()
                    .zip(&mut self.edges)
                {
                    ui.label(label);
                    let mut n = *v * 100.;
                    if ui
                        .add(DragValue::new(&mut n).speed(0.1).range(0.0..=1000.))
                        .changed()
                    {
                        *v = n / 100.;
                    }
                }
            });
        });
        if self.edges != before.edges {
            self.confirmed = false
        }
        ui.checkbox(
            &mut self.confirmed,
            "Öffnung vor Ort belegt · keine Verdeckung",
        );
        measure(ui, "Wanddicke an der Laibung", &mut self.depth);
        if self.width > 0. {
            ui.label(format!(
                "Abgeleitete Höhe {:.1} mm · Abweichung zur Kontrolle {}",
                self.width * r.ratio * 1000.,
                if self.control > 0. {
                    format!("{:.1} mm", (self.width * r.ratio - self.control) * 1000.)
                } else {
                    "offen".into()
                }
            ));
        }
        input(ui, "Unabhängige Kontrolle · ID", &mut self.check_id);
        input(ui, "Wer, wann, Messart", &mut self.witness);
        measure(ui, "Gemessene Höhe", &mut self.control);
        measure(ui, "Zulässige Abweichung", &mut self.tolerance);

        if before != *self {
            self.accepted = false;
        }
        ui.label(self.advice());
        if self.geometry().is_ok() {
            ui.checkbox(
                &mut self.accepted,
                "Wand und Öffnung in den lokalen Entwurf übernehmen",
            );
            #[cfg(windows)]
            if self.accepted {
                ui.label("Lokaler Ursprung · keine Freigabe. Das Quellenmanifest enthält Dateinamen und Messprotokoll.");
                for (label, ifc) in [
                    ("IFC und Quellen speichern", true),
                    ("PLAN-Testentwurf P27 speichern", false),
                ] {
                    if ui
                        .add_enabled(
                            if ifc {
                                self.depth > 0.
                            } else {
                                p.bezug.beispiel
                            },
                            Button::new(label),
                        )
                        .clicked()
                    {
                        let text = self.save(p, ifc).unwrap_or_else(|e| e);
                        ui.data_mut(|d| d.insert_temp(msg, text));
                    }
                }
                if !p.bezug.beispiel {
                    ui.label("PLAN-Rückgabe wartet auf Modellkennung, Snapshot und autorisierten Auftrag.");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unabhaengige_kontrolle() {
        let mut p = Pilot {
            report: Some(Report {
                rows: vec![json!({"station":0})],
                ratio: 0.6,
                width: 4.,
                edges: [0.; 4],
                preview: String::new(),
            }),
            consent: true,
            origin: "Test".into(),
            edges: [0.1, 0.2, 0.2, 0.2],
            aligned: true,
            confirmed: true,
            level: "EG".into(),
            object: "W-07".into(),
            fit_id: "A".into(),
            check_id: "A".into(),
            control: 2.4,
            tolerance: 0.01,
            witness: "Test".into(),
            ..Default::default()
        };
        assert!(p.geometry().is_err());
        p.width = 4.;
        assert!(p.geometry().is_err());
        p.check_id = "B".into();
        assert!(p.geometry().is_ok());
        p.control = 2.418;
        assert!(p.geometry().is_err());
    }
    #[test]
    fn lokaler_pilot() {
        use std::io::{BufRead, BufReader};
        let Some(exe) = std::env::var_os("SURVEY_PYTHON") else {
            return;
        };
        let mut fixtures = Command::new(&exe)
            .args([
                "-I",
                "-c",
                &format!("import json\n{}", include_str!("pilot_test.py")),
            ])
            .stdout(Stdio::piped())
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(fixtures.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let paths: Vec<PathBuf> = serde_json::from_str::<Value>(&line).unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| PathBuf::from(p.as_str().unwrap()))
            .collect();
        for slice in [&paths[..2], &paths[2..3], &paths[3..], &paths[..]] {
            let value = worker(json!({"paths":slice,"unit":"m"})).unwrap();
            let r: Report = serde_json::from_value(value).unwrap();
            let mut pilot = Pilot {
                report: Some(r),
                paths: slice.to_vec(),
                consent: true,
                origin: "Test".into(),
                edges: [0.3, 0.1, 0.2, 0.2],
                aligned: true,
                confirmed: true,
                level: "EG".into(),
                object: "W-07".into(),
                fit_id: "A".into(),
                check_id: "B".into(),
                control: 3.6,
                tolerance: 0.025,
                witness: "Test".into(),
                accepted: true,
                ..Default::default()
            };
            assert!(pilot.geometry().is_err());
            pilot.width = pilot.report.as_ref().unwrap().width;
            if pilot.width == 0. {
                pilot.width = 6.4;
            }
            let plan = Plan::beispiel();
            let v = pilot.package(&plan).unwrap();
            assert!(v["result"]["payload"]["wall"]["thicknessM"].is_null());
            if slice.len() == 4 {
                pilot.depth = 0.25;
                assert!(worker(pilot.payload(&plan).unwrap()).unwrap()["text"]
                    .as_str()
                    .unwrap()
                    .contains("IFCRELVOIDSELEMENT"));
                let mut validate=Command::new(&exe).args(["-I","-c","import jsonschema,json,sys;jsonschema.validate(json.load(sys.stdin),json.load(open('docs/plan-handoff-v1.schema.json',encoding='utf-8-sig')))"]).stdin(Stdio::piped()).spawn().unwrap();
                validate
                    .stdin
                    .take()
                    .unwrap()
                    .write_all(v.to_string().as_bytes())
                    .unwrap();
                assert!(validate.wait().unwrap().success());
            }
        }
        fixtures.stdin.take().unwrap().write_all(b"\n").unwrap();
        assert!(fixtures.wait().unwrap().success());
    }
}
