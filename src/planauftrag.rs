//! PLAN · lokaler Entwurfsauftrag im selben Betriebssystemkonto.
//! Das Register ist privat. Keine Bau-, Schreib- oder Veröffentlichungsrechte.
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

pub const APPS: &[(&str, &str, &str, &str)] = &[
    (
        "struct",
        "wholeBuilding",
        "deriveSystem",
        "structure.proposal",
    ),
    ("cde", "drawingRegister", "prepareIssue", "delivery.draft"),
    ("energy", "wholeBuilding", "compareRuns", "energy.scenarios"),
    (
        "survey",
        "surveyArea",
        "proposeElements",
        "survey.candidates",
    ),
    ("view", "modelView", "compareElement", "viewpoint.created"),
    (
        "coordinate",
        "federation",
        "draftTopic",
        "coordination.topicDraft",
    ),
    (
        "rebar",
        "selectionWithContext",
        "layoutLinks",
        "rebar.layoutDraft",
    ),
    (
        "timber",
        "selectionWithContext",
        "inspectJoint",
        "timber.check",
    ),
    ("cost", "quantities", "previewForecast", "cost.variance"),
    (
        "schedule",
        "constructionPhase",
        "simulateDelay",
        "schedule.variant",
    ),
];

pub fn register() -> Result<PathBuf, String> {
    let env = if cfg!(windows) {
        "LOCALAPPDATA"
    } else {
        "HOME"
    };
    let root = std::env::var_os(env)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("Das persönliche Anwendungsverzeichnis fehlt.")?;
    Ok(root
        .join(".kionov")
        .join("plan")
        .join("auftraege-v1.sqlite"))
}

pub fn snapshot(projekt: &str, modell: &str, revision: &str, digest: &str) -> String {
    let mut sha = Sha256::new();
    sha.update(b"KIONOV.plan/2/handoff/1\0");
    for key in [projekt, modell, revision, digest] {
        sha.update((key.len() as u64).to_le_bytes());
        sha.update(key.as_bytes());
    }
    format!("sha256:{:x}", sha.finalize())
}

/// Nur mit dem aus der unveränderten .kplan geprüften Bezug aufrufen.
pub fn auftrag(app: &str, projekt: &str, revision: &str, digest: &str) -> Result<Value, String> {
    let (_, scope, tool, _) = APPS
        .iter()
        .find(|x| x.0 == app)
        .ok_or("Kein direkter PLAN-Auftrag für dieses Modul.")?;
    let db = Connection::open_with_flags(
        register()?,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|_| "Zuerst in PLAN unter Baustelle → Fachmodule einen lokalen Auftrag erteilen.")?;
    db.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF;")
        .map_err(|e| e.to_string())?;
    let (model,op,focus):(String,String,String)=db.query_row(
        "SELECT model,op,focus FROM grants WHERE app=?1 AND project=?2 AND revision=?3 AND digest=?4 AND state='active'",
        [app,projekt,revision,digest], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?)))
        .optional().map_err(|e|e.to_string())?.ok_or("Für diesen Stand ist kein aktiver PLAN-Auftrag vorhanden.")?;
    let focus: Vec<String> = serde_json::from_str(&focus).map_err(|e| e.to_string())?;
    if [projekt, &model, revision, &op]
        .iter()
        .any(|s| s.trim().is_empty())
        || digest.len() != 64
        || !digest
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        || focus.iter().any(|s| s.trim().is_empty())
        || focus
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != focus.len()
        || (*scope == "selectionWithContext" && focus.is_empty())
    {
        return Err("Der PLAN-Auftrag ist unvollständig.".into());
    }
    Ok(
        json!({"schemaVersion":"kionov.plan-handoff/1","source":"KIONOV.plan","appId":app,
        "projectId":projekt,"modelId":model,"revisionId":revision,
        "snapshotHash":snapshot(projekt,&model,revision,digest),"scope":scope,
        "focus":focus,"tool":tool,"operationId":op}),
    )
}

/// Bindet das fachlich geprüfte Ergebnis an den vor der Bearbeitung gewählten Auftrag.
pub fn rueckgabe(request: &Value, digest: &str, payload: Value) -> Result<Value, String> {
    let field = |k: &str| {
        request[k]
            .as_str()
            .ok_or_else(|| format!("Im PLAN-Auftrag fehlt {k}."))
    };
    let app = field("appId")?;
    let live = auftrag(app, field("projectId")?, field("revisionId")?, digest)?;
    if &live != request || !payload.is_object() || payload.as_object().is_some_and(|o| o.is_empty())
    {
        return Err("Auftrag geändert oder Ergebnis leer. Bitte neu prüfen.".into());
    }
    let kind = APPS
        .iter()
        .find(|x| x.0 == app)
        .ok_or("Unbekanntes Modul.")?
        .3;
    Ok(
        json!({"request":live,"result":{"type":kind,"baseRevision":request["revisionId"],
        "undoRef":request["operationId"],"automaticApproval":false,"automaticPublication":false,
        "payload":payload}}),
    )
}
