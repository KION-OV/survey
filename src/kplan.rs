//! Lesender Ausschnitt aus KIONOV.plan bf3fb6e, modellkern/{speicher,abbild}.rs.
//! Das Format bleibt im Eigentum von PLAN. Dieser Adapter schreibt keine Projekte.
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path, time::Duration};
type Result<T> = std::result::Result<T, String>;
const MAX_OBJECTS: usize = 1_000_000;
pub(super) struct Revision {
    pub number: u64,
    pub digest: String,
}
pub(super) const MAX_PROJECT: usize = 128 * 1024 * 1024;
pub(super) const MAX_ROW: usize = 4096;
pub(super) const MAX_BODY: usize = 256 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Row {
    pub floor: u32,
    pub local: u32,
    pub class: String,
    pub host: Option<String>,
    pub payload: Vec<u8>,
}
pub(super) struct Image {
    pub project: Vec<u8>,
    pub rows: BTreeMap<String, Row>,
}
fn feed(h: &mut Sha256, b: &[u8]) {
    h.update((b.len() as u64).to_le_bytes());
    h.update(b);
}
impl Image {
    pub fn content(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"KIONOV.plan/2/content\0");
        feed(&mut h, &self.project);
        h.update((self.rows.len() as u64).to_le_bytes());
        for (key, row) in &self.rows {
            feed(&mut h, key.as_bytes());
            h.update(row.floor.to_le_bytes());
            h.update(row.local.to_le_bytes());
            feed(&mut h, row.class.as_bytes());
            feed(&mut h, row.host.as_deref().unwrap_or("").as_bytes());
            feed(&mut h, &row.payload);
        }
        format!("{:x}", h.finalize())
    }
}
const APP: u32 = 0x4b50_4c4e;
const VERSION: u32 = 2;
const LIMIT: u64 = 512 * 1024 * 1024;
const MAX_REVISIONS: u64 = 1_000_000;
const DAMAGED: &str =
    "Der Prüfwert der Projektdatei stimmt nicht. Bitte eine intakte Kopie öffnen.";
const SCHEMA:[&str;3]=[
    "CREATE TABLE project (id INTEGER PRIMARY KEY CHECK(id=1), body BLOB NOT NULL) STRICT",
    "CREATE TABLE objects (token TEXT PRIMARY KEY, storey INTEGER NOT NULL, local_id INTEGER NOT NULL, kind TEXT NOT NULL, host TEXT, body BLOB NOT NULL) WITHOUT ROWID, STRICT",
    "CREATE TABLE revisions (number INTEGER PRIMARY KEY, parent TEXT NOT NULL, content TEXT NOT NULL, digest TEXT NOT NULL, objects INTEGER NOT NULL, written INTEGER NOT NULL, removed INTEGER NOT NULL) STRICT",
];
fn sql(e: rusqlite::Error) -> String {
    format!("Die lokale Projektdatei konnte nicht verarbeitet werden. {e}")
}
fn connect(path: &Path) -> Result<Connection> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.is_symlink() || metadata.len() > LIMIT {
        return Err("Es wird eine reguläre PLAN-Datei bis 512 MiB benötigt.".into());
    }
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(sql)?;
    db.busy_timeout(Duration::from_secs(3)).map_err(sql)?;
    db.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY; PRAGMA cell_size_check=ON;").map_err(sql)?;
    Ok(db)
}
fn schema_header(db: &Connection) -> Result<()> {
    let app: u32 = db
        .query_row("PRAGMA application_id", [], |r| r.get(0))
        .map_err(sql)?;
    if app != APP {
        return Err("Diese Datei ist kein KIONOV.plan-Projekt.".into());
    }
    let version: u32 = db
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(sql)?;
    if version != VERSION {
        return Err(format!(
            "Projektformat {version} wird nicht unterstützt. Erwartet wird .kplan {VERSION}."
        ));
    }
    let mut stmt = db
        .prepare(
            "SELECT sql FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' ORDER BY rowid LIMIT 4",
        )
        .map_err(sql)?;
    let mut rows = stmt.query([]).map_err(sql)?;
    for ddl in SCHEMA {
        let row = rows
            .next()
            .map_err(sql)?
            .ok_or("Das Projektschema ist unvollständig.")?;
        if row.get::<_, String>(0).map_err(sql)? != ddl {
            return Err("Das Schema der Projektdatei wurde verändert.".into());
        }
    }
    if rows.next().map_err(sql)?.is_some() {
        return Err("Das Projekt enthält unerwartete Tabellen oder Regeln.".into());
    }
    Ok(())
}
fn check_schema(db: &Connection) -> Result<()> {
    schema_header(db)?;
    let ok: String = db
        .query_row("PRAGMA quick_check(1)", [], |r| r.get(0))
        .map_err(sql)?;
    if ok != "ok" {
        return Err("Die Datenbankstruktur ist beschädigt.".into());
    }
    Ok(())
}
fn digest(
    number: u64,
    parent: &str,
    content: &str,
    objects: usize,
    written: usize,
    removed: usize,
) -> String {
    let mut h = Sha256::new();
    h.update(b"KIONOV.plan/2/revision\0");
    h.update(number.to_le_bytes());
    h.update(parent.as_bytes());
    h.update(content.as_bytes());
    for n in [objects, written, removed] {
        h.update((n as u64).to_le_bytes());
    }
    format!("{:x}", h.finalize())
}
fn verify_chain(db: &Connection, objects: usize, content: &str) -> Result<Revision> {
    let mut q=db.prepare("SELECT number,parent,content,digest,objects,written,removed FROM revisions ORDER BY number").map_err(sql)?;
    let mut rows = q.query([]).map_err(sql)?;
    let mut last = Revision {
        number: 0,
        digest: String::new(),
    };
    let mut previous_count = 0usize;
    let mut last_content = String::new();
    while let Some(r) = rows.next().map_err(sql)? {
        let number: u64 = r.get(0).map_err(sql)?;
        let parent: String = r.get(1).map_err(sql)?;
        let current: String = r.get(2).map_err(sql)?;
        let saved: String = r.get(3).map_err(sql)?;
        let count: usize = r.get(4).map_err(sql)?;
        let written: usize = r.get(5).map_err(sql)?;
        let removed: usize = r.get(6).map_err(sql)?;
        if number > MAX_REVISIONS
            || number != last.number + 1
            || parent != last.digest
            || count > MAX_OBJECTS
            || written > count
            || removed > previous_count
            || previous_count - removed > count
            || count - (previous_count - removed) > written
            || current.len() != 64
            || saved != digest(number, &parent, &current, count, written, removed)
        {
            return Err("Die Revisionsfolge der Datei ist beschädigt.".into());
        }
        last = Revision {
            number,
            digest: saved,
        };
        last_content = current;
        previous_count = count;
    }
    if previous_count != objects || last_content != content {
        return Err(DAMAGED.into());
    }
    Ok(last)
}
type Flag = std::sync::atomic::AtomicBool;
fn cancelled(stop: &Flag) -> Result<()> {
    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        Err("Öffnen abgebrochen.".into())
    } else {
        Ok(())
    }
}
fn read_with_cancel(db: &Connection, stop: &Flag) -> Result<(Image, Revision)> {
    cancelled(stop)?;
    check_schema(db)?;
    let project: Vec<u8> = db
        .query_row(
            "SELECT body FROM project WHERE id=1 AND length(body) BETWEEN 1 AND ?1",
            [MAX_PROJECT],
            |r| r.get(0),
        )
        .map_err(sql)?;
    let count: usize = db
        .query_row("SELECT count(*) FROM objects", [], |r| r.get(0))
        .map_err(sql)?;
    if count > MAX_OBJECTS {
        return Err("Zu viele Objekte in der Projektdatei.".into());
    }
    let mut query=db.prepare("SELECT token,storey,local_id,kind,host,body FROM objects WHERE length(body) BETWEEN 1 AND ?1 AND length(token) BETWEEN 1 AND 64 AND length(kind)<=32 AND (host IS NULL OR length(host) BETWEEN 1 AND 64)").map_err(sql)?;
    let mut rows = query.query([MAX_ROW]).map_err(sql)?;
    let mut image = Image {
        project,
        rows: Default::default(),
    };
    let mut bytes = image.project.len();
    while let Some(r) = rows.next().map_err(sql)? {
        if image.rows.len() % 1024 == 0 {
            cancelled(stop)?
        }
        let key: String = r.get(0).map_err(sql)?;
        let row = Row {
            floor: r.get(1).map_err(sql)?,
            local: r.get(2).map_err(sql)?,
            class: r.get(3).map_err(sql)?,
            host: r.get(4).map_err(sql)?,
            payload: r.get(5).map_err(sql)?,
        };
        bytes += row.payload.len();
        if bytes > MAX_BODY || image.rows.insert(key, row).is_some() {
            return Err("Die Objektablage ist zu groß oder nicht eindeutig.".into());
        }
    }
    if image.rows.len() != count {
        return Err("Eine Objektzeile ist unvollständig oder zu groß.".into());
    }
    let rev = verify_chain(db, count, &image.content())?;
    Ok((image, rev))
}

pub(super) fn load(path: &Path, stop: &Flag) -> Result<(Image, Revision)> {
    let mut conn = connect(path)?;
    let tx = conn.transaction().map_err(sql)?;
    let result = read_with_cancel(&tx, stop)?;
    tx.commit().map_err(sql)?;
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Plan;
    use rusqlite::params;
    use std::{fs, sync::atomic::AtomicBool};
    #[test]
    fn echtes_format_nur_lesen() {
        // Minimale Formatprobe. Keine Kopie einer Kundendatei.
        let root = std::env::temp_dir().join(format!(
            "{}-{}-{:?}",
            env!("CARGO_PKG_NAME"),
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&root).unwrap();
        let file = root.join("Test.kplan");
        let project=br#"{"book":{"meta":{"project":"Leseprobe","uid":"LOCAL-1","revision":"D"},"volumes":{"forms":{"1":{"key":"1","bow":0.1,"head":{"roof":"R-1","gap":0.1}}},"bodies":[{"id":"R-1","kind":"roof","pitch":35.0}]},"decken":{"liste":{"3":{"id":3,"ebene":0,"unterkante":2.4,"typ":{"schichten":[{"dicke":0.2}]},"kontur":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":4}],"oeffnungen":[{"schichten":[0]}]}}}},"levels":[[1]],"other":[]}"#.to_vec();
        let obj=br#"{"item":{"id":1,"kind":"wall","a":{"x":1.0,"y":0.0},"b":{"x":5.5,"y":0.0},"thick":0.24,"height":3.0,"sill":0.0,"host":0},"parameters":{"wall":{"origin":{"x":1.0,"y":0.0},"tangent":{"x":1.0,"y":0.0},"normal":{"x":0.0,"y":1.0},"length":4.5}}}"#.to_vec();
        let mut img = Image {
            project,
            rows: BTreeMap::new(),
        };
        img.rows.insert(
            "item/1".into(),
            Row {
                floor: 0,
                local: 1,
                class: "WALL".into(),
                host: None,
                payload: obj,
            },
        );
        let db = Connection::open(&file).unwrap();
        db.pragma_update(None, "application_id", APP).unwrap();
        db.pragma_update(None, "user_version", VERSION).unwrap();
        for stmt in SCHEMA {
            db.execute_batch(stmt).unwrap()
        }
        db.execute("INSERT INTO project VALUES(1,?1)", params![img.project])
            .unwrap();
        db.execute(
            "INSERT INTO objects VALUES('item/1',0,1,'WALL',NULL,?1)",
            params![img.rows["item/1"].payload],
        )
        .unwrap();
        let content = img.content();
        db.execute(
            "INSERT INTO revisions VALUES(1,'',?1,?2,1,1,0)",
            params![content, digest(1, "", &content, 1, 1, 0)],
        )
        .unwrap();
        let before = fs::read(&file).unwrap();
        let stop = AtomicBool::new(false);
        let doc = Plan::oeffnen(&file, &stop).unwrap();
        assert_eq!(doc.name, "Leseprobe");
        assert_eq!(doc.formen["item/1"]["bow"], 0.1);
        assert_eq!(
            doc.dachkoerper[0]["id"],
            doc.formen["item/1"]["head"]["roof"]
        );
        assert!(doc.decken[0].name.ends_with("LOCAL-1/decke/3"));
        assert_eq!(doc.decken[0].daten["oeffnungen"][0]["schichten"][0], 0);
        assert_eq!(doc.teile.len(), 1);
        // Exercise the real read-only adapter in an isolated child account directory.
        if std::env::var_os("SURVEY_REGISTER_TEST_CHILD").is_some() {
            crate::spatial::verify_binding(&doc);
        } else {
            let area = root.join("account");
            let register = area.join(".kionov/plan");
            fs::create_dir_all(&register).unwrap();
            let registry = register.join("auftraege-v1.sqlite");
            let conn = Connection::open(&registry).unwrap();
            conn.execute_batch(
                "CREATE TABLE grants(app,project,revision,digest,state,model,op,focus)",
            )
            .unwrap();
            conn.execute(
                "INSERT INTO grants VALUES('survey',?1,?2,?3,'active','building','test-01',?4)",
                params![
                    doc.bezug.projekt_id,
                    doc.bezug.revision,
                    doc.bezug.digest,
                    r#"["item/1"]"#
                ],
            )
            .unwrap();
            drop(conn);
            let result = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "kplan::tests::echtes_format_nur_lesen"])
                .env(
                    if cfg!(windows) {
                        "LOCALAPPDATA"
                    } else {
                        "HOME"
                    },
                    &area,
                )
                .env("SURVEY_REGISTER_TEST_CHILD", "1")
                .status()
                .unwrap();
            fs::remove_file(registry).unwrap();
            fs::remove_dir(register).unwrap();
            fs::remove_dir(area.join(".kionov")).unwrap();
            fs::remove_dir(area).unwrap();
            assert!(result.success());
        }
        assert_eq!(doc.teile[0].laenge(), 4.5);
        assert_eq!(doc.bezug.revision, "D · Stand 1");
        assert!(!doc.bezug.beispiel);
        assert!(Plan::oeffnen(&file, &AtomicBool::new(true)).is_err());
        assert_eq!(fs::read(&file).unwrap(), before);
        db.execute_batch("UPDATE revisions SET digest='fehler'")
            .unwrap();
        assert!(Plan::oeffnen(&file, &stop).is_err());
        db.execute_batch("PRAGMA user_version=9").unwrap();
        assert!(Plan::oeffnen(&file, &stop).is_err());
        drop(db);
        fs::remove_file(&file).unwrap();
        fs::remove_dir(&root).unwrap();
    }
}
