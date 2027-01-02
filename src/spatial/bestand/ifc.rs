//! IFC4 der belegten Oberflächen. Der PLAN-Auftrag wird dadurch nicht berührt.
use super::*;
const IFC: &str = "Bestandsflaechen.ifc";
const JSON: &str = "survey.components.json";
fn job(v: &Value) -> Resultat<Value> {
    let mut items = Vec::new();
    for row in v["items"].as_array().ok_or("Keine Bauteile.")? {
        let b = &row["proposal"];
        items.push(json!({"id":b["id"],"level":b["level"],"kind":b["kind"],
           "record":sha(row),"geometry":row["geometry"],"tolerance":b["tolerance_mm"],"uncertainty":b["sigma_mm"]}));
    }
    Ok(
        json!({"action":"components_ifc","project":[v["base"]["projekt_id"],v["modelId"]],"items":items,"context":sha(v)}),
    )
}
fn save(dir: &std::path::Path, mut data: Value, result: &Value) -> Resultat<String> {
    if result["action"] != "components_ifc" || result["context"] != sha(&data) {
        return Err(
            "Auswahl, Quellen oder Modellstand geändert. Ausgabe erneut vorbereiten.".into(),
        );
    }
    let body = &result["value"];
    let bytes = body["text"].as_str().ok_or("IFC fehlt.")?.as_bytes();
    let ids = body["ids"].as_object().ok_or("IFC-Kennungen fehlen.")?;
    let entries = data["items"].as_array().ok_or("Keine Bauteile.")?;
    if ids.len() != entries.len()
        || ids.is_empty()
        || entries.iter().any(|e| {
            let id = e["proposal"]["id"].as_str().unwrap_or("");
            ids.get(id)
                .and_then(Value::as_str)
                .is_none_or(|s| s.len() != 22)
                || body["triangles"][id].as_u64().unwrap_or(0) == 0
        })
    {
        return Err("IFC-Objekte und Quellen stimmen nicht überein.".into());
    }
    data["ifc"] = json!({"schema":"IFC4","name":IFC,"sha256":format!("{:x}",Sha256::digest(bytes)),
        "ids":ids,"triangles":body["triangles"],"role":"observed-surfaces"});
    let json = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
    let model = dir.join(IFC);
    let report = dir.join(JSON);
    for f in [&model, &report] {
        if f.try_exists().map_err(|e| e.to_string())? {
            return Err(format!("{} vorhanden. Freien Ordner wählen.", f.display()));
        }
    }
    protokoll::neu(&model, bytes)?;
    if let Err(e) = protokoll::neu(&report, &json) {
        if protokoll::lesen(&model).is_ok_and(|v| v == bytes) {
            let _ = std::fs::remove_file(&model);
        }
        return Err(e);
    }
    Ok(format!(
        "{} Bauteile als IFC4 und Messvorschläge wieder gelesen · {}",
        ids.len(),
        dir.display()
    ))
}
impl Survey {
    pub(super) fn bestand_ifc(&self, ui: &mut Ui, p: &Plan) {
        let key = ui.id().with(("ifc-flaechen", &p.bezug.projekt_id));
        let status = key.with("status");
        if let Some(task) = ui.data(|d| d.get_temp::<Task>(key)) {
            let answer = task.lock().unwrap().take();
            if let Some(result) = answer {
                ui.data_mut(|d| d.remove::<Task>(key));
                let outcome = (|| {
                    let res = result?;
                    let dir = rfd::FileDialog::new().pick_folder().ok_or("Abgebrochen.")?;
                    let data = self.parts_package(p)?;
                    save(&dir, data, &res)
                })();
                ui.data_mut(|d| d.insert_temp(status, outcome));
            } else {
                ui.spinner();
                ui.label(crate::sprache::t("IFC erstellen und Flächen zurücklesen …"));
                if ui.button(crate::sprache::t("Ausgabe abbrechen")).clicked() {
                    ui.data_mut(|d| d.remove::<Task>(key));
                }
            }
        } else if ui
            .button(crate::sprache::t("IFC4 mit Messvorschlägen speichern …"))
            .on_hover_text(crate::sprache::t(
                "Erfasste Flächen und Bezüge. Keine automatische Übernahme in PLAN.",
            ))
            .clicked()
        {
            ui.data_mut(|d| d.remove::<Resultat<String>>(status));
            match self.parts_package(p).and_then(|v| job(&v)) {
                Ok(q) => start(ui, key, q, Vec::new()),
                Err(e) => ui.data_mut(|d| d.insert_temp(status, Resultat::<String>::Err(e))),
            }
        }
        if let Some(msg) = ui.data(|d| d.get_temp::<Resultat<String>>(status)) {
            match msg {
                Ok(text) => {
                    ui.label(crate::sprache::meldung(text));
                }
                Err(e) => {
                    ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(e));
                }
            }
        }
    }
}

#[cfg(test)]
pub(super) fn probe(items: Vec<Value>) {
    if std::env::var_os("SURVEY_PYTHON").is_none() {
        return;
    }
    let mut data = json!({"base":{"projekt_id":"Synthetisch"},"modelId":"Feld","items":items});
    let mut q = job(&data).unwrap();
    let key = q.as_object_mut().unwrap().remove("context").unwrap();
    let result = worker(q).unwrap();
    let out = json!({"action":"components_ifc","context":key,"value":result});
    let dir = std::env::temp_dir().join(format!("survey-bauteile-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    save(&dir, data.clone(), &out).unwrap();
    let file = protokoll::lesen(&dir.join(IFC)).unwrap();
    let doc: Value = serde_json::from_slice(&protokoll::lesen(&dir.join(JSON)).unwrap()).unwrap();
    assert_eq!(doc["ifc"]["sha256"], format!("{:x}", Sha256::digest(&file)));
    assert!(save(&dir, data.clone(), &out).is_err());
    assert_eq!(file, protokoll::lesen(&dir.join(IFC)).unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
    data["items"][0]["proposal"]["level"] = json!("Anderes Geschoss");
    assert!(save(&dir, data, &out).is_err());
}
