//! Vom tatsächlich gespeicherten synthetischen PLAN-Fenster über die
//! Offline-Anwendung bis zu einer neuen, separat geprüften Kandidatendatei.
//! Ein synthetischer Auftrag gilt ausschließlich im isolierten Testprozess.
use super::*;
use std::{fs, path::Path, process::Command};

fn ingest(s: &mut Survey, file: &Path, base: &Path) -> Resultat<()> {
    let progress = Progress::default();
    let v = transfer::preview(
        file,
        Zeroizing::new("Nur für die lokale Probe · 3941".into()),
        &progress,
    )?;
    let room = v.data.controls[0].area.clone();
    s.accept_mobile(v.stage(base, &progress)?, base.to_path_buf())?;
    s.mobil.room = room;
    Ok(())
}

#[test]
#[ignore = "Benötigt synthetische PLAN-Stände, mobile Edge-Probe und Node mit Playwright"]
fn fenster_von_plan_ueber_mobil_zur_vorschau() {
    let get = |key: &str| PathBuf::from(std::env::var_os(key).expect(key));
    let dir = get("SURVEY_PLAN_PROBE");
    let probe = get("SURVEY_MOBIL_PROBE");
    let src = dir.join("Stand-3.kplan");
    let alt = fs::read(&src).unwrap();
    let open = |n| Plan::oeffnen(&dir.join(format!("Stand-{n}.kplan")), &false.into()).unwrap();
    let p = open(3);
    let account = if cfg!(windows) {
        "LOCALAPPDATA"
    } else {
        "HOME"
    };
    if std::env::var_os("SURVEY_WINDOW_CHILD").is_none() {
        let root = std::env::temp_dir().join(format!(
            "Fensterprobe-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let loc = root.join(".kionov/plan");
        fs::create_dir_all(&loc).unwrap();
        let b = &p.bezug;
        let db = rusqlite::Connection::open(loc.join("auftraege-v1.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE grants(app,project,revision,digest,state,model,op,focus)")
            .unwrap();
        db.execute("INSERT INTO grants VALUES('survey',?1,?2,?3,'active',?1,'plan-00000000000000000000000000000009',?4)",
            rusqlite::params![b.projekt_id,b.revision,b.digest,r#"["storey/0"]"#]).unwrap();
        drop(db);
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "spatial::mobil::planrunde::fenster_von_plan_ueber_mobil_zur_vorschau",
                "--ignored",
                "--nocapture",
            ])
            .env(account, &root)
            .env("SURVEY_WINDOW_CHILD", "1")
            .status()
            .unwrap();
        assert_eq!(fs::read(&src).unwrap(), alt);
        assert!(
            status.success() && root.join("fertig").is_file(),
            "Prüfbereich {}",
            root.display()
        );
        fs::remove_dir_all(&root).unwrap();
        return;
    }
    let root = get(account);
    assert!(root
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("Fensterprobe-"));
    let base = root.join("Depot");
    let mut stand = crate::entwurf::Stand::default();
    stand.fach.sichten(std::iter::empty());
    let s = &mut stand.fach.survey;
    ingest(s, &probe, &base).unwrap();
    let (ticket, wall) = auftrag::Auftrag::planfenster(&s.mobil, &p, "item/2").unwrap();
    assert_eq!(wall.token, "item/1");
    assert!(ticket.pair(&s.mobil).unwrap().is_none());
    let v2 = serde_json::to_value(&ticket).unwrap();
    assert_eq!(v2["schemaVersion"], "kionov.survey-retake/2");
    let mut ticket = ticket;
    assert!(ticket.vorschlag("arbitrary").is_err());
    ticket.vorschlag("left").unwrap();
    let path = root.join("survey.retake.json");
    ticket.schreiben(&path, None).unwrap();
    assert!(ticket.schreiben(&path, None).is_err());
    let json: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(json["schemaVersion"], "kionov.survey-retake/3");
    assert_eq!(json["viewpoint"], "left");
    assert_eq!(json["taskId"], v2["taskId"]);
    assert_eq!(json["locator"], v2["locator"]);
    assert_eq!(
        json["locator"],
        json!({"wallId":"item/1","fromStart":1,"count":2})
    );
    let legacy = serde_json::to_value(ticket.ohne_folge()).unwrap();
    assert_eq!(legacy.as_object().unwrap().len(), 7);
    assert_eq!(legacy["schemaVersion"], "kionov.survey-retake/1");
    assert_eq!(legacy["taskId"], json["taskId"]);
    assert_eq!(json["objectId"], "item/2");
    let liste = root.join("survey.fieldlist.json");
    etage::listenprobe(s, &p, &liste);
    let status = Command::new("node")
        .args(["Mobil/Pruefen.cjs", "--edge", "--planrunde"])
        .env("SURVEY_PLAN_TICKET", &path)
        .env("SURVEY_LISTE", &liste)
        .env("SURVEY_TESTDIR", &root)
        .status()
        .unwrap();
    assert!(status.success());
    let updated = root.join("Edge/PLAN.kaufnahme");
    ingest(s, &updated, &base).unwrap();
    let before = s.clone();
    ingest(s, &updated, &base).unwrap();
    assert_eq!(*s, before);
    assert!(ingest(s, &probe, &base).is_err());
    assert_eq!(*s, before);
    let pair = ticket.pair(&s.mobil).unwrap().unwrap();
    let quelle = pair.value.mobile.as_ref().unwrap();
    assert!(quelle.image.is_some());
    s.mobil.pruefe_beleg(quelle).unwrap();
    for (model, target) in [(&p, "item/3"), (&open(2), "item/2")] {
        let other = auftrag::Auftrag::planfenster(&s.mobil, model, target)
            .unwrap()
            .0;
        assert!(other.pair(&s.mobil).unwrap().is_none());
    }

    // Eigene synthetische Feldmessung. Die Werte werden nicht aus PLAN kopiert.
    s.area = "Prüfraum".into();
    s.level = "EG".into();
    s.witness = "Synthetische Messung A".into();
    s.origin = "Synthetisches Testfeld".into();
    s.limit = 0.005;
    s.consent = true;
    s.form = nachtrag::Form::aus_zeichnung(
        [0., 0.9, 0., 8., 0.9, 3.],
        [0.001, 0.9, 0., 8., 0.901, 0.],
        "Lage A",
        "Lage B",
    );
    s.direct(s.form.detection(s).unwrap()).unwrap();
    let i = &mut s.items[0];
    i.set(6, 0.2).unwrap();
    i.witness = "Synthetische Messung A".into();
    i.target = "item/1".into();
    i.proof.reference = "Wand B".into();
    i.proof.depth_ref = "Dicke A".into();
    i.proof.depth_control = "Dicke B".into();
    i.proof.measured = [8.001, 3.001, 0.201];
    i.proof.tolerance = 0.005;
    i.holes.push(Hole {
        id: "F".into(),
        kind: "Fenster".into(),
        rect: [1., 0., 1., 1.],
        sill: Some(Default::default()),
        evidence: "Laibung A".into(),
        control: messung::Opening {
            reference: "Laibung B".into(),
            from_end: true,
            measured: [Some(6.), None, Some(1.001), Some(1.)],
        },
        ..Default::default()
    });
    *i = i.plan_window(0, &p, "item/2").unwrap().0;
    let run = s.runs.get(&i.run);
    assert!(i.sill_preview(0, &s.mobil, run, &p).is_err());
    i.holes[0].sill = Some(pair.clone());
    assert!(i.sill_preview(0, &s.mobil, run, &open(2)).is_err());
    let (mut measured, _) = i.sill_preview(0, &s.mobil, run, &p).unwrap();
    assert_eq!(measured.geom, i.geom);
    assert_eq!(measured.holes[0].rect, [1., 0.9, 1., 1.]);
    assert_eq!(
        measured.holes[0].control.measured,
        [Some(6.), Some(0.902), Some(1.001), Some(1.)]
    );
    assert!(!measured.accepted && !measured.checked && !measured.holes[0].confirmed);
    measured.holes[0].confirmed = true;
    measured.checked = true;
    measured.accepted = true;
    *i = measured;
    s.request = Some(bind(&p).unwrap());
    let out = s.package(&p, false).unwrap();
    let items = out["result"]["payload"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    let holes = items[0]["holes"].as_array().unwrap();
    assert_eq!(holes.len(), 1);
    assert_eq!(holes[0]["target"], "item/2");
    assert_eq!(holes[0]["rect"], json!([1., 0.9, 1., 1.]));
    assert_eq!(out["result"]["automaticApproval"], false);
    assert_eq!(out["result"]["automaticPublication"], false);
    let a = protokoll::Ausgabe::aus_paket(&out, &p.bezug.projekt_id).unwrap();
    let check = s.vorbereiten(&p).unwrap();
    assert!(check.bereit());
    let stored = root.join("Entwurf.survey.json");
    crate::entwurf::speichern(&stored, &p, &stand).unwrap();
    let saved = crate::entwurf::lesen(&stored, &p).unwrap().fach.survey;
    assert_eq!(saved.package(&p, false).unwrap(), out);
    assert!(saved.package(&open(2), false).is_err());
    assert_eq!(saved.nachmessziel(&p, "item/2"), Some((0, 0)));
    assert_eq!(saved.nachmessziel(&p, "item/3"), None);
    let mut konflikt = saved.clone();
    konflikt.items.push(saved.items[0].clone());
    assert_eq!(konflikt.nachmessziel(&p, "item/2"), None);
    // Nur synthetische Dateien im separaten, vom Test selbst angelegten Depot.
    let foto = saved.mobil.paths().unwrap().remove(0);
    assert!(foto
        .canonicalize()
        .unwrap()
        .starts_with(root.canonicalize().unwrap()));
    let alt = fs::read(&foto).unwrap();
    let mut defekt = alt.clone();
    defekt[0] ^= 1;
    fs::remove_file(&foto).unwrap();
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&foto)
        .unwrap()
        .write_all(&defekt)
        .unwrap();
    assert!(saved.package(&p, false).is_err());
    let mut wieder = saved.clone();
    assert!(ingest(&mut wieder, &updated, &base).is_err());
    assert_eq!(fs::read(&foto).unwrap(), defekt);
    fs::remove_file(&foto).unwrap();
    assert!(wieder.package(&p, false).is_err());
    ingest(&mut wieder, &updated, &base).unwrap();
    assert_eq!(fs::read(&foto).unwrap(), alt);
    assert_eq!(wieder, saved);
    assert_eq!(wieder.package(&p, false).unwrap(), out);
    let history = protokoll::ort().unwrap();
    assert!(history.starts_with(&root));
    let export = root.join("Rueckgabe");
    fs::create_dir(&export).unwrap();
    saved.plan_speichern(&p, &export, &check).unwrap();
    let file = export.join(protokoll::DATEI);
    assert_eq!(
        protokoll::erneut_lesen(&history, &p.bezug.projekt_id, &file).unwrap(),
        (a, true)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&file).unwrap()).unwrap(),
        out
    );
    let bericht = fs::read_to_string(export.join("Messbericht.txt")).unwrap();
    assert!(!bericht.contains("SHA-256 offen"));
    for wert in [
        "900 ± 1 mm",
        "902 ± 1 mm",
        "Belegdatei ",
        saved.mobil.pruefwert(quelle).unwrap().unwrap(),
        "Änderungen gegenüber PLAN",
        "Nur lokaler Entwurf",
    ] {
        assert!(bericht.contains(wert), "{wert} fehlt im Messbericht");
    }
    assert!(saved.plan_speichern(&p, &export, &check).is_err());
    let nochmal = saved.vorbereiten(&p).unwrap();
    saved.plan_speichern(&p, &export, &nochmal).unwrap();
    assert_eq!(
        protokoll::laden(&history, &p.bezug.projekt_id)
            .unwrap()
            .len(),
        1
    );
    fs::write(root.join("fertig"), b"OK").unwrap();
}
