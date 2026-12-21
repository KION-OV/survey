//! Gemeinsamer Transport für das Modellfenster, die Begehung und den Aufmaßdialog.
use super::*;
use crate::ki::Verbindung;
pub(super) struct Ausgabe {
    pub text: String,
    pub lauf: String,
    pub nutzung: Value,
    pub suche: Vec<String>,
}
fn chatgpt(
    dir: &Path,
    prompt: &str,
    bildpfade: &[PathBuf],
    stufe: Denkstufe,
    internet: bool,
    stop: &AtomicBool,
) -> Result<Ausgabe, String> {
    let mut cmd = befehl(&codex(), dir);
    cmd.args([
        "exec",
        "--ephemeral",
        "--ignore-user-config",
        "--skip-git-repo-check",
        "--no-subagents",
        "--sandbox",
        "read-only",
        "--color",
        "never",
        "--model",
        MODEL,
        "--json",
        "-c",
        stufe.konfiguration(),
        "-c",
        "features.shell_tool=false",
        "-c",
        if internet {
            "web_search=\"live\""
        } else {
            "web_search=\"disabled\""
        },
        "-c",
        "mcp_servers={}",
        "-c",
        "features.apps=false",
    ]);
    for p in bildpfade {
        cmd.arg("-i").arg(p);
    }
    cmd.arg("-");
    let (ok, out, err) = ausfuehren(cmd, prompt.as_bytes(), stop, 3600)?;
    let mut nutzung = Value::Null;
    let mut suche = Vec::new();
    let mut text = String::new();
    let mut fehler = String::new();
    let mut lauf = String::new();
    for line in out.lines() {
        let Ok(ev) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match ev["type"].as_str() {
            Some("turn.completed") => nutzung = ev["usage"].clone(),
            Some("thread.started") => lauf = ev["thread_id"].as_str().unwrap_or("").into(),
            Some("item.completed") if ev["item"]["type"] == "web_search" => {
                if let Some(q) = ev["item"]["query"].as_str() {
                    suche.push(q.to_owned());
                }
            }
            Some("item.completed") if ev["item"]["type"] == "agent_message" => {
                text = ev["item"]["text"].as_str().unwrap_or("").into()
            }
            Some("error" | "turn.failed") => {
                fehler = ev["message"]
                    .as_str()
                    .or_else(|| ev["error"]["message"].as_str())
                    .unwrap_or("Antwort abgebrochen.")
                    .to_owned()
            }
            _ => (),
        }
    }
    if !ok || text.is_empty() {
        if fehler.is_empty() {
            fehler = err.lines().rev().take(3).collect::<Vec<_>>().join(" ");
        }
        return Err(format!(
            "ChatGPT · GPT-6.3 · {} · {}",
            stufe.titel(),
            fehler.chars().take(600).collect::<String>()
        )
        .into());
    }

    if lauf.is_empty() {
        return Err("Die Aufrufkennung fehlt.".into());
    }
    Ok(Ausgabe {
        text,
        lauf,
        nutzung,
        suche,
    })
}

pub(super) const TRANSPORT: &str = include_str!("../../ki/modellserver.py");
fn python_json(
    dir: &Path,
    code: &str,
    eingabe: &Value,
    stop: &AtomicBool,
    dauer: u64,
) -> Result<Value, String> {
    let mut cmd = befehl(&crate::pilot::python(), dir);
    cmd.args(["-X", "utf8", "-I", "-c", code]);
    let bytes =
        serde_json::to_vec(eingabe).map_err(|_| "Ungültige Eingabe für den Modelladapter.")?;
    let (ok, out, _) = ausfuehren(cmd, &bytes, stop, dauer)?;
    if !ok {
        return Err(
            "Modelladapter konnte nicht ausgeführt werden. Python 3 und SURVEY_PYTHON prüfen."
                .into(),
        );
    }
    let result: Value =
        serde_json::from_str(&out).map_err(|_| "Antwort des Modelladapters unlesbar.")?;
    if let Some(e) = result["fehler"].as_str() {
        return Err(e.into());
    }
    Ok(result)
}
fn server(
    dir: &Path,
    ki: &Verbindung,
    mut eingabe: Value,
    stop: &AtomicBool,
    dauer: u64,
) -> Result<Value, String> {
    eingabe["ziel"] = ki.transport(eingabe["art"] != "liste")?;
    python_json(dir, TRANSPORT, &eingabe, stop, dauer)
}
pub(crate) fn modelle(ki: &Verbindung, stop: &AtomicBool) -> Result<Vec<String>, String> {
    let v = server(&env::temp_dir(), ki, json!({"art":"liste"}), stop, 18)?;
    let mut namen: Vec<String> =
        serde_json::from_value(v["modelle"].clone()).map_err(|_| "Modellliste fehlt.")?;
    namen.retain(|n| crate::ki::modellname(n));
    if namen.is_empty() {
        return Err("Keine Modelle gemeldet. Modellkennung direkt eingeben.".into());
    }
    Ok(namen)
}
pub(crate) fn probe(ki: &Verbindung, stop: &AtomicBool) -> Result<(), String> {
    let v = server(&env::temp_dir(), ki, json!({"art":"test"}), stop, 50)?;
    if v["ok"] != true {
        return Err("Die JSON-Probe war nicht eindeutig.".into());
    }
    Ok(())
}
pub(super) fn anfrage(
    a: &Auftrag,
    dir: &Path,
    prompt: &str,
    bilder: &[PathBuf],
    internet: bool,
    stop: &AtomicBool,
) -> Result<Ausgabe, String> {
    if a.ki.ist_chatgpt() {
        return chatgpt(dir, prompt, bilder, a.denkstufe, internet, stop);
    }
    let v = server(
        dir,
        &a.ki,
        json!({"art":"auftrag","prompt":prompt,"bilder":bilder}),
        stop,
        940,
    )?;
    Ok(Ausgabe {
        text: v["text"].as_str().ok_or("Antwort fehlt.")?.into(),
        lauf: v["lauf"].as_str().ok_or("Aufrufkennung fehlt.")?.into(),
        nutzung: v["nutzung"].clone(),
        suche: vec![],
    })
}

/// Der lokale Dialog prüft Zwischenergebnisse, bevor er ein weiteres Feld
/// erfragt. Keine der Modellantworten hat Zugriff auf einen Prozess oder Pfad.
pub(crate) fn dialog(
    ki: &Verbindung,
    stufe: Denkstufe,
    mut job: Value,
    stop: &AtomicBool,
) -> Result<Value, String> {
    ki.bereit()?;
    if ki.ist_chatgpt() {
        konto(stop)?;
    }
    let t = Temp::neu()?;
    let mut antworten = vec![];
    for _ in 0..3 {
        job["antworten"] = json!(antworten);
        let v = python_json(&t.0, include_str!("../../ki/dialog.py"), &job, stop, 10)?;
        if v["tool"].is_string() {
            return Ok(v);
        }
        if !v["messages"].is_array() || !v["schema"].is_object() {
            return Err("Kein eindeutiger Aufmaßauftrag.".into());
        }
        let antwort = if ki.ist_chatgpt() {
            let prompt = format!("Ordne den Auftrag ausschließlich nach diesen Regeln zu. Bearbeite keine Dateien. Gib ausschließlich das JSON-Objekt mit den verlangten Feldern aus.\n{}",v["messages"]);
            let r = chatgpt(&t.0, &prompt, &[], stufe, false, stop)?;
            let raw = r.text.trim();
            let raw = raw
                .strip_prefix("```json")
                .or_else(|| raw.strip_prefix("```"))
                .and_then(|s| s.trim().strip_suffix("```"))
                .unwrap_or(raw);
            serde_json::from_str(raw).map_err(|_| "Antwort zum Aufmaß ist kein JSON-Objekt.")?
        } else {
            server(
                &t.0,
                ki,
                json!({"art":"dialog","messages":v["messages"],"schema":v["schema"]}),
                stop,
                165,
            )?["antwort"]
                .clone()
        };
        antworten.push(antwort);
    }
    Err("Keine eindeutige Antwort zum Aufmaß. Bitte eine einzelne Änderung formulieren.".into())
}
