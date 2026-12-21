use super::*;
use crate::entwurf;
use serde_json::json;
use std::fs;

fn rechteckhaus() -> Modell {
    let mut m = Modell::neu();
    m.name = "Kontrollkörper".into();
    let pts = vec![[0., 0.], [8., 0.], [8., 5.], [0., 5.]];
    m.ebenen[0].kontur = pts.clone();
    m.ebenen[0].hoehe = Some(2.8);
    for k in 0..4 {
        m.waende.push(Wand {
            id: format!("W{k}"),
            a: pts[k],
            b: pts[(k + 1) % 4],
            dicke: Some(0.25),
            quelle: "Synthetische Prüfung".into(),
            ..Default::default()
        });
    }
    m.waende[0].oeffnungen.push(Oeffnung {
        id: "T".into(),
        art: "Tür".into(),
        ab: 1.75,
        breite: 1.25,
        bruestung: Some(0.),
        hoehe: Some(2.2),
        anschlag: Some(Anschlag {
            band_b: true,
            umgekehrt: true,
        }),
        ..Default::default()
    });
    m.raeume.push(Raum {
        name: "Raum".into(),
        mitte: [4., 2.],
        flaeche: Some(36.8),
        ..Default::default()
    });
    m.raeume.push(Raum {
        name: "Podest".into(),
        mitte: [4., 3.],
        art: "Treppe".into(),
        ..Default::default()
    });
    m
}
#[test]
fn zeichnung_anschlag_bericht_und_revision() {
    let mut m = rechteckhaus();
    let vorher = planexport::zeichnung(&m).unwrap();
    assert_eq!(
        vorher["cad_ng"]["rooms"]["records"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    m.waende[0].drehen();
    let gedreht = planexport::zeichnung(&m).unwrap();
    for feld in ["a", "b", "back_swing"] {
        assert_eq!(vorher["items"][1][feld], gedreht["items"][1][feld]);
    }
    let dir = std::env::temp_dir().join(format!("test-{}", m.id));
    fs::create_dir(&dir).unwrap();
    let pfad = dir.join("Test.survey.json");
    let mut stand = entwurf::Stand::default();
    stand.fach.sichten(std::iter::empty());
    stand.modell = Some(m.clone());
    entwurf::speichern(&pfad, &m.plan(), &stand).unwrap();
    let (_, alt) = entwurf::eigen(&pfad).unwrap().unwrap();
    assert_eq!(alt.modell.as_ref(), Some(&m));
    let delta =
        json!({"umbau":{"aendern":[{"ids":["T"],"wert":{"breite":1.1},"beleg":"Ortstermin"}]}});
    let v = agentenlauf::anwenden(&delta, &m, &[], "Fachtest")
        .unwrap()
        .unwrap();
    assert_eq!(v.waende[0].oeffnungen[0].breite, 1.1);
    m.waende[0].fixiert = true;
    assert!(agentenlauf::anwenden(&delta, &m, &[], "Fachtest").is_err());
    stand.modell = Some(v.clone());
    let bak = entwurf::fortschreiben(&pfad, &m.plan(), &alt, &stand)
        .unwrap()
        .unwrap();
    assert_eq!(entwurf::eigen(&pfad).unwrap().unwrap().1.modell, Some(v));
    assert_eq!(entwurf::eigen(&bak).unwrap().unwrap().1, alt);
    assert!(entwurf::fortschreiben(&pfad, &m.plan(), &alt, &stand).is_err());
    m.waende[0].dicke = None;
    assert!(!bericht::bericht(&m)["zeichnungMoeglich"].as_bool().unwrap());
    m.einheit = "relativ".into();
    assert!(planexport::zeichnung(&m).is_err());
    m.skalieren(2., "Prüfstrecke");
    assert_eq!(m.raeume[0].flaeche, Some(36.8));
    fs::remove_file(pfad).unwrap();
    fs::remove_file(bak).unwrap();
    fs::remove_dir(dir.join("SURVEY-Verlauf")).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn lage_und_gedrehtes_dach_kontrolle_bleibt_unabhaengig() {
    let mut m = rechteckhaus();
    m.daecher.push(Dach {
        a: [0., 0.],
        b: [8., 5.],
        art: "Sattel X".into(),
        traufe: 3.,
        prozent: 40.,
        dicke: Some(0.21),
        ..Default::default()
    });
    m.adresse = "Prüfstand".into();
    m.ort = Some(
        json!({"adresse":"Prüfstand","gebaeude":[{"id":"P","kontur":[[12.,4.],[12.,12.],[7.,12.25],[7.,4.]]}]}),
    );
    m.lage = Some(lage::Lage {
        id: "P".into(),
        grund: "Test".into(),
        faktor: 1.,
        ..Default::default()
    });
    let t:einpassung::Einpassung=serde_json::from_value(json!({
        "bereich":[[-1,-1],[9,-1],[9,6],[-1,6]],"begruendung":"Prüfstand",
        "paare":[{"modell":[0,0],"karte":[12,4]},{"modell":[8,0],"karte":[12,12]},{"modell":[8,5],"karte":[7,12.25],"kontrolle":true}]
    })).unwrap();
    let n = t.vorschau(&m).unwrap();
    let r = n.einpassungen.last().unwrap();
    assert!((r.drehung - 90.).abs() < 1e-8);
    let (_, rms, max) = r.werte();
    assert!(rms < 1e-9);
    assert!((max.unwrap() - 0.25).abs() < 1e-8);
    assert_eq!(n.waende[0].oeffnungen, m.waende[0].oeffnungen);
    let d = &n.daecher[0];
    for s in d.seiten() {
        assert!((s.hoehe(d, [9.5, 8.]) - 4.).abs() < 1e-9);
    }
    assert!(n.pruefen().is_ok());
    m.waende[1].fixiert = true;
    assert!(t.vorschau(&m).is_err());
    assert_eq!(m.waende[0].a, [0., 0.]);
}

#[test]
fn lagevergleich_erzwingt_keine_mehrdeutigen_paare() {
    let mut a = rechteckhaus();
    a.adresse = "Testgelände".into();
    a.ort = Some(
        json!({"adresse":"Testgelände","bezug":"EPSG:25832","treffer":{"id":"P","ost":320000,"nord":5000000},"gebaeude":[{"id":"G"}]}),
    );
    a.lage = Some(lage::Lage {
        id: "G".into(),
        ursprung: [1., 5.],
        winkel: 90.,
        faktor: 1.,
        grund: "Synthetische Prüfung".into(),
        ..Default::default()
    });
    let mut b = a.clone();
    let w = &mut b.waende[0];
    std::mem::swap(&mut w.a, &mut w.b);
    w.oeffnungen[0].ab = 5.1;
    w.oeffnungen[0].bruestung = Some(0.13);
    w.oeffnungen[0].hoehe = Some(2.07);
    b.ebenen[0].z = Some(-2.); // Modelle haben absichtlich andere Nullpunkte.
    let q = abgleich::vergleichen(&a, &b, [0, 0], 1.).unwrap();
    assert_eq!(q.paare.len(), 1);
    assert_eq!(q.paare[0].unterkante_ab_hauptebene_delta_m, Some(0.13));
    assert!(q.paare[0].sturz_ab_hauptebene_delta_m.unwrap().abs() < 1e-8);
    assert!((q.paare[0].rechts.lokale_unterkante_m.unwrap() + 1.87).abs() < 1e-8);
    assert!((q.median_horizontal_m.unwrap() - 0.1).abs() < 1e-8);
    let mut w = b.waende[0].oeffnungen[0].clone();
    w.id = "Zweite".into();
    w.ab = 6.4;
    b.waende[0].oeffnungen.push(w);
    let q = abgleich::vergleichen(&a, &b, [0, 0], 2.).unwrap();
    assert!(q.paare.is_empty());
    assert_eq!(q.links[0].kandidaten, 2);
    assert_eq!(q.rechts.len(), 2);
    assert!(abgleich::bericht(&a, &b, &[[0, 0], [0, 0]], 1.).is_err());
    b.ort.as_mut().unwrap()["treffer"]["id"] = json!("Anderer Ort");
    assert!(abgleich::vergleichen(&a, &b, [0, 0], 1.).is_err());
}

#[test]
fn dachprofil_hat_ohne_beleg_keinen_absoluten_nullpunkt() {
    let mut m = rechteckhaus();
    m.adresse = "Testgelände".into();
    m.daecher.push(Dach {
        a: [0., 0.],
        b: [8., 5.],
        art: "Flach".into(),
        traufe: 3.,
        dicke: Some(0.2),
        ..Default::default()
    });
    m.ort = Some(
        json!({"adresse":"Testgelände","gebaeude":[{"id":"G","raster_m":{"x_y_dom_dgm_n":[[0,6,104,101,9],[-1,7,104,101,9],[-2,7,105,101,9],[-2,7,105,101,9],[0,9,119,101,2],[4,2,112,101,8]]}}]}),
    );
    let mut l = lage::Lage {
        id: "G".into(),
        ursprung: [1., 5.],
        winkel: 90.,
        faktor: 1.,
        grund: "Prüfstand".into(),
        ..Default::default()
    };
    // In Kartenkoordinaten gedreht. Ein Ausreißer liegt absichtlich in
    // der Kontrolle und darf nicht zur Ebenenanpassung beitragen.
    let daten = &mut m.ort.as_mut().unwrap()["gebaeude"][0]["raster_m"];
    daten["schritt_m"] = json!(0.5);
    daten["dom_zeilen"] = json!((0..15)
        .map(|row| {
            let werte = (0..9)
                .map(|col| {
                    if row == 0 && col == 0 {
                        134.
                    } else {
                        104. + row as f64 * 0.1 + col as f64 * 0.05
                    }
                })
                .collect::<Vec<_>>();
            json!([-3.5, 5.5 + row as f64 * 0.5, werte])
        })
        .collect::<Vec<_>>());
    let r = raum::dachvergleich::berechnen(&m, &l).unwrap();
    assert_eq!(r.flaechen.len(), 1);
    let seite = &r.flaechen[0];
    assert_eq!((seite.rasterzellen, seite.kontrolle), (135, 27));
    let n = seite.neigung.as_ref().unwrap();
    assert!(n.modell_prozent.abs() < 1e-8);
    assert!((n.gradient_raster[0] - 0.2).abs() < 1e-8);
    assert!((n.gradient_raster[1] + 0.1).abs() < 1e-8);
    assert!(n.p90_kontrolle_m < 1e-8);
    assert!(n.p90_neigung_allein_m > 0.4);
    assert!(!r.fest);
    assert_eq!(r.proben.len(), 4);
    assert_eq!(r.anzahl, 3);
    assert_eq!(r.versatz_m, 101.);
    assert!((r.rms_m - (1f64 / 3.).sqrt()).abs() < 1e-8);
    assert!(r.proben[3].differenz.is_none());
    l.hoehenbezug = Some(lage::Hoehenbezug {
        modell_z: 0.,
        raster_z: 100.,
        beleg: "Testdatum".into(),
    });
    let fest = raum::dachvergleich::berechnen(&m, &l).unwrap();
    assert!(fest.fest);
    assert!((fest.rms_m - 2f64.sqrt()).abs() < 1e-8);
    let fremd = json!({"umbau":{"lage":l}});
    assert!(agentenlauf::anwenden(&fremd, &m, &[], "Fachtest").is_err());
    m.lage = Some(l);
    assert_eq!(bericht::bericht(&m)["dachvergleich"]["max_abs_m"], 2.);
    assert_eq!(m.daecher[0].traufe, 3.);
}

#[test]
fn fassadenpunkte_und_glb_sind_am_modell_nachpruefbar() {
    let mut m = rechteckhaus();
    let q = format!("Wand.jpg · SHA256 {}", "a".repeat(64));
    let p = json!({"umbau":{"bildbezuege":[{"ebene":0,"bild":1,"fassade":{"a":[0,0],"b":[8,0],"bezug":"Prüfwand"},"punkte":[
        {"uv":[0,0],"xy":[0,3],"kontrolle":false},{"uv":[1,0],"xy":[8,3],"kontrolle":false},
        {"uv":[1,1],"xy":[8,0],"kontrolle":false},{"uv":[0,1],"xy":[0,0],"kontrolle":false},
        {"uv":[0.5,0.5],"xy":[4,1.625],"kontrolle":true}
    ]}]}});
    m = agentenlauf::anwenden(&p, &m, &[q], "Fachtest")
        .unwrap()
        .unwrap();
    let fit = m.bildbezuege[0].berechnen().unwrap();
    assert!((fit.max_kontrolle.unwrap() - 0.125).abs() < 1e-7);
    let pfad = std::env::temp_dir().join(format!("test-{}.glb", m.id));
    let b = zeichnung::Blatt::default();
    raum::ausgabe::speichern(&m, &pfad, &b, true).unwrap();
    let bytes = fs::read(&pfad).unwrap();
    assert_eq!(&bytes[..4], b"glTF");
    let laenge =
        |offset| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
    assert_eq!(laenge(8), bytes.len());
    let doc: serde_json::Value = serde_json::from_slice(&bytes[20..20 + laenge(12)]).unwrap();
    assert_eq!(doc["extras"]["freigabe"], false);
    assert!(doc["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["name"] == "T · Tür"));
    fs::remove_file(&pfad).unwrap();
    m.einheit = "relativ".into();
    assert!(raum::ausgabe::speichern(&m, &pfad, &b, true).is_err());
    assert!(!pfad.exists());
}

#[test]
fn zwei_getrennte_platten_auf_einer_ebene_bleiben_einzeln_gebunden() {
    let mut m = rechteckhaus();
    m.raeume.clear();
    m.ebenen.push(Ebene {
        name: "Dachgeschoss".into(),
        z: Some(3.),
        ..m.ebenen[0].clone()
    });
    let kontur = vec![[12., 0.], [16., 0.], [16., 4.], [12., 4.]];
    m.teilgeschosse.push(Teilgeschoss {
        ebene: 1,
        z: 3.,
        kontur: kontur.clone(),
        name: "Ost oben".into(),
        quelle: "Synthetische Prüfung".into(),
    });
    for (id, a, b) in [
        ("W-West", [0., 0.], [8., 0.]),
        ("W-Ost", [12., 0.], [16., 0.]),
    ] {
        m.waende.push(Wand {
            id: id.into(),
            ebene: 1,
            a,
            b,
            dicke: Some(0.25),
            quelle: "Synthetische Prüfung".into(),
            ..Default::default()
        });
    }
    let auftrag = json!({"umbau":{"staffeln":[
        {"stufe":{"name":"West","grund":"Prüfung","bezug":[0,1],"anteil":-0.5,"platten":[{"ebene":1}]}},
        {"stufe":{"name":"Ost","grund":"Prüfung","bezug":[0,1],"anteil":0.5,"platten":[{"ebene":1,"teilgeschoss":"Ost oben"}]}}
    ]}});
    let gebunden = agentenlauf::anwenden(&auftrag, &m, &[], "Fachtest")
        .unwrap()
        .unwrap();
    let mut g: Modell = serde_json::from_slice(&serde_json::to_vec(&gebunden).unwrap()).unwrap();
    g.pruefen().unwrap();
    let p = g.platten(1).unwrap();
    assert_eq!(p.len(), 2);
    assert_eq!(p[0].z, 1.5);
    assert_eq!(p[1].z, 4.5);
    assert_eq!(p[1].ring, kontur);
    assert_eq!(g.wandfuss(&g.waende[5]), Some(4.5));
    assert_eq!(bericht::bericht(&g)["sonderhoehen"][0]["z"], 4.5);
    let ost = planexport::teilmodell(&g, "Ost").unwrap();
    assert!(ost.teilgeschosse.is_empty());
    assert_eq!(ost.ebenen[0].kontur, kontur);
    assert_eq!(ost.ebenen[0].z, Some(4.5));
    let st = staffel::Auswahl::lesen(&g, &g.staffeln[1]);
    assert_eq!(st.vorschau(&g, Some("Ost")).unwrap(), g);
    // Ein weiterer Kartenumriss liefert die fehlenden Dachproben, ohne
    // neue Wände anzulegen. Ein fremdes Nachbarhaus ist kein Kandidat.
    let mut ort = g.clone();
    ort.adresse = "Synthetische Doppelanlage".into();
    ort.lage = Some(lage::Lage {
        id: "G".into(),
        faktor: 1.,
        grund: "Fachtest".into(),
        ..Default::default()
    });
    ort.ort = Some(json!({"adresse":ort.adresse,"gebaeude":[
        {"id":"G","kontur":m.ebenen[0].kontur,"raster_m":{"x_y_dom_dgm_n":[[1,1,106,100,9],[4,2,106,100,9],[6,3,106,100,9]]}},
        {"id":"O","kontur":kontur,"raster_m":{"x_y_dom_dgm_n":[[13,1,107.5,100,9],[14,2,107.5,100,9],[15,3,107.5,100,9]]}},
        {"id":"X","kontur":[[16,0],[20,0],[20,4],[16,4]]}
    ]}));
    for (a, b, name) in [([0., 0.], [8., 5.], ""), ([12., 0.], [16., 4.], "Ost")] {
        ort.daecher.push(Dach {
            a,
            b,
            art: "Flach".into(),
            traufe: 6.,
            staffel: name.into(),
            quelle: "Fachtest".into(),
            ..Default::default()
        });
    }
    let mut voll = staffel::Auswahl::lesen(&ort, &ort.staffeln[1]);
    let probe = |id: &str, aus: &mut staffel::Auswahl| {
        aus.stufe.gebaeude = id.into();
        let antrag = json!({"umbau":{"staffeln":[aus]}});
        agentenlauf::anwenden(&antrag, &ort, &[], "Fachtest")
    };
    assert!(probe("G", &mut voll).is_err());
    assert!(probe("X", &mut voll).is_err());
    let erweitert = probe("O", &mut voll).unwrap().unwrap();
    assert_eq!(erweitert.waende, ort.waende);
    let status = bericht::bericht(&erweitert);
    assert_eq!(status["dachvergleich"]["anzahl"], 6);
    assert_eq!(
        status["richtungsprobe"]["einzelprobe"]["teile"][1]["anzahl"],
        3
    );
    assert_eq!(
        status["staffeln"][1]["platten"][0]["kartenvergleich"]["rmsM"],
        0.
    );
    let mut falsch = g.clone();
    falsch.teilgeschosse[0].z = 4.5;
    assert!(falsch.pruefen().is_err());
    let mut doppelt = g.clone();
    doppelt.teilgeschosse.push(doppelt.teilgeschosse[0].clone());
    assert!(doppelt.pruefen().is_err());
    let mut schnitt = g.clone();
    schnitt.teilgeschosse[0].kontur = vec![[7., 0.], [16., 0.], [16., 4.], [7., 4.]];
    assert!(schnitt.pruefen().unwrap_err().contains("überschneidet"));
    let mut ruecksprung = g.clone();
    ruecksprung.teilgeschosse[0].kontur = vec![
        [12., 0.],
        [13., 0.],
        [13., 1.],
        [13.2, 1.],
        [13.2, 0.],
        [16., 0.],
        [16., 4.],
        [12., 4.],
    ];
    assert!(ruecksprung.pruefen().unwrap_err().contains("außerhalb"));
    let mut hoeher = g.clone();
    hoeher.ebenen[1].z = Some(3.2);
    hoeher.teilplatten_nachfuehren();
    hoeher.pruefen().unwrap();
    assert!((hoeher.teilhoehe(&hoeher.teilgeschosse[0]) - 4.8).abs() < 1e-8);
    staffel::Auswahl::loesen(&mut g, "Ost").unwrap();
    assert!(planexport::teilmodell(&g, "West").is_err());
    staffel::Auswahl::loesen(&mut g, "West").unwrap();
    assert_eq!(g.teilgeschosse, m.teilgeschosse);
    assert_eq!(g.waende, m.waende);
}

#[test]
fn halbgeschoss_schneidet_platten_und_behaelt_lokale_masse() {
    let mut m = rechteckhaus();
    m.raeume.clear();
    m.ebenen[0].kontur = vec![[0., 0.], [8., 0.], [8., 2.], [8., 5.], [0., 5.], [0., 2.]];
    m.ebenen[0].aufbau = Some(Aufbau {
        roh: 0.2,
        aufbau: 0.1,
        belag: 0.02,
        estrich: 0.06,
        quelle: "Synthetische Prüfung".into(),
    });
    m.decke = Some(0.2);
    m.ebenen.push(Ebene {
        name: "OG".into(),
        z: Some(3.1),
        ..m.ebenen[0].clone()
    });
    for i in [1, 3] {
        let mut v = m.waende[i].clone();
        v.a[1] = 2.;
        m.waende[i].b = v.a;
        v.id = format!("Ende{i}");
        m.waende.push(v);
    }
    let mut oben = m.waende.clone();
    for w in &mut oben {
        w.id.push_str("-OG");
        w.ebene = 1;
        w.oeffnungen.clear();
    }
    m.waende.extend(oben);
    m.daecher.push(Dach {
        a: [0., 0.],
        b: [8., 2.],
        art: "Flach".into(),
        dicke: Some(0.2),
        traufe: 6.1,
        ..Default::default()
    });
    m.ausbau = Some(ausbau::Ausbau {
        details: vec![ausbau::Detail {
            name: "Wiederholung".into(),
            quelle: "Prüfung".into(),
            art: "Quader".into(),
            punkte: vec![[1., 4., 0.], [2., 5., 1.]],
            versatz: vec![[0., -4., 0.]],
            ..Default::default()
        }],
        ..Default::default()
    });
    let arg = json!({"umbau":{"staffeln":[{
        "stufe":{"name":"Anbau","grund":"Synthetische Prüfung","bezug":[0,1],"anteil":-0.5,
        "platten":[{"ebene":0,"von":5,"bis":2},{"ebene":1,"von":5,"bis":2}]},
        "daecher":[0],"kopien":{"0":[1]}}]}});
    let g = agentenlauf::anwenden(&arg, &m, &[], "Fachtest")
        .unwrap()
        .unwrap();
    let mut g: Modell = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    g.pruefen().unwrap();
    assert_eq!(g.wandfuss(&g.waende[0]), Some(-1.55));
    assert_eq!(g.wandfuss(&g.waende[2]), Some(0.));
    assert_eq!(g.waende[0].oeffnungen, m.waende[0].oeffnungen);
    assert_eq!(
        g.platten(1)
            .unwrap()
            .iter()
            .map(|p| flaeche(&p.ring))
            .sum::<f64>(),
        40.
    );
    assert_eq!(
        g.detail_lage(&g.ausbau.as_ref().unwrap().details[0])
            .versatz[0][2],
        -1.55
    );
    assert_eq!(g.dachlagen()[0].traufe, 6.1 - 1.55);
    assert_eq!(
        bericht::bericht(&g)["bauteile"][0]["oeffnungen"][0]["unterkanteZ"],
        -1.55
    );
    assert!(planexport::zeichnung(&g).is_err());
    let teil = planexport::teilmodell(&g, "Anbau").unwrap();
    let json = planexport::zeichnung(&teil).unwrap();
    assert_eq!(json["cad_ng"]["house"]["datum"]["offset"], -1.55);
    assert_eq!(teil.waende.len(), 6);
    let st = staffel::Auswahl::lesen(&g, &g.staffeln[0]);
    assert_eq!(st.vorschau(&g, Some("Anbau")).unwrap(), g);
    g.ebenen[1].z = Some(3.4);
    assert_eq!(g.wandfuss(&g.waende[0]), Some(-1.7));
    let mut fehler = st.clone();
    fehler.stufe.platten[0].von = Some(2);
    assert!(fehler.vorschau(&g, Some("Anbau")).is_err());
    staffel::Auswahl::loesen(&mut g, "Anbau").unwrap();
    assert_eq!(g.waende, m.waende);
    assert_eq!(g.ausbau, m.ausbau);
}

#[test]
fn tor_nur_mit_ausdruecklicher_plan_zuordnung() {
    let mut m = rechteckhaus();
    let a = json!({"id":"T","vorher":"Tür","art":"Tor","quelle":"Bild #1 · durchgehende Führungsschienen"});
    let q = json!({"umbau":{"oeffnungsarten":[a]}});
    assert!(agentenlauf::anwenden(&q, &m, &[], "Fachtest").is_err());
    m.waende[0].oeffnungen[0].anschlag = None;
    m.waende[0].oeffnungen[0].quelle = "Ausgangsbeleg".into();
    let mut g = agentenlauf::anwenden(&q, &m, &[], "Fachtest")
        .unwrap()
        .unwrap();
    assert!(g.waende[0].oeffnungen[0].quelle.contains("Ausgangsbeleg"));
    assert!(agentenlauf::anwenden(&q, &g, &[], "Fachtest").is_err());
    assert!(planexport::zeichnung(&g).is_err());
    let mut fremd = g.clone();
    fremd.waende[0].oeffnungen[0].plan_als_tuer = true;
    assert!(agentenlauf::anwenden(&json!({"modell":fremd}), &g, &[], "Fachtest").is_err());
    g.waende[0].oeffnungen[0].plan_als_tuer = true;
    assert_eq!(
        planexport::zeichnung(&g).unwrap()["items"][1]["kind"],
        "door"
    );
    assert_eq!(g.waende[0].oeffnungen[0].art, "Tor");
    let sum = "a".repeat(64);
    g.quellen = vec![
        format!("Film.mp4 · SHA256 {sum} · 1.000 s, 2.120 s"),
        format!("Film.mp4 · SHA256 {sum} · 1.510 s"),
    ];
    assert_eq!(g.quellzahl(), 1);
    assert_eq!(bildbezug::bildfolge(&g.quellen).len(), 3);
}

#[test]
fn anbau_mit_gemeinsamer_fuge_und_unabhaengiger_richtungsprobe() {
    let mut m = rechteckhaus();
    m.adresse = "Synthetischer Doppelbau".into();
    m.ebenen.push(Ebene {
        name: "OG".into(),
        z: Some(3.),
        hoehe: Some(2.8),
        kontur: m.ebenen[0].kontur.clone(),
        ..Default::default()
    });
    m.lage = Some(lage::Lage {
        id: "G".into(),
        faktor: 1.,
        grund: "Fachtest".into(),
        ..Default::default()
    });
    m.ort = Some(json!({"adresse":m.adresse,"gebaeude":[
        {"id":"G","kontur":m.ebenen[0].kontur,"raster_m":{"x_y_dom_dgm_n":[[1,1,106,100,9],[4,2,106,100,9],[6,3,106,100,9]]}},
        {"id":"H","kontur":[[7.93,0.2],[12,0],[12,5],[7.94,4.8]],"raster_m":{"x_y_dom_dgm_n":[[9,1,104.5,100,9],[10,2,104.5,100,9],[11,3,104.5,100,9],[11,3,104.5,100,9]]}}
    ],"weitere_adresspunkte":[{"nummer":"Test","xy":[10,2],"kandidaten":[{"id":"H","im_umriss":true}]}]}));
    m.daecher.push(Dach {
        a: [0., 0.],
        b: [8., 5.],
        art: "Flach".into(),
        traufe: 6.,
        ..Default::default()
    });
    assert_eq!(anbau::nachbarn(&m)[0]["lokalerUmriss"][0][0], 7.93);
    let mut v = json!({"umbau":{"anbau":{"name":"Kopf","gebaeude":"H","prefix":"K","grund":"Fachtest","geschosse":[0],
        "bezug":[0,1],"anteil":-0.5,
        "oeffnungen":[{"ebene":0,"kante":1,"oeffnung":{"id":"Fenster-K","art":"Fenster","ab":1.0,"breite":0.8,"bruestung":1.0,"hoehe":1.1,"quelle":"Fachtest"}}],
        "daecher":[{"art":"Flach","a":[8,0],"b":[12,5],"traufe":6,"prozent":0.0,"quelle":"Fachtest"}]}}});
    // Überlappung, dann doppelte Wand an der Fuge.
    let flaechenfehler = agentenlauf::anwenden(&v, &m, &[], "Fachtest").unwrap_err();
    assert!(flaechenfehler.contains("überschneidet"), "{flaechenfehler}");
    v["umbau"]["anbau"]["anschluesse"] = json!([[0, 0, 1], [3, 0, 2]]);
    let kantenfehler = agentenlauf::anwenden(&v, &m, &[], "Fachtest").unwrap_err();
    assert!(kantenfehler.contains("überlagert"), "{kantenfehler}");
    v["umbau"]["anbau"]["fugen"] = json!([[0, 3]]);
    let g = agentenlauf::anwenden(&v, &m, &[], "Fachtest")
        .unwrap()
        .unwrap();
    let mut g: Modell = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    g.pruefen().unwrap();
    assert_eq!(g.waende.len(), 7);
    assert_eq!(g.waende[5].dicke, None);
    assert_eq!(g.wandfuss(&g.waende[5]), Some(-1.5));
    assert_eq!(
        g.platten(0)
            .unwrap()
            .iter()
            .map(|p| flaeche(&p.ring).abs())
            .sum::<f64>(),
        60.
    );
    let b = bericht::bericht(&g);
    assert_eq!(b["dachvergleich"]["anzahl"], 6);
    assert_eq!(b["dachvergleich"]["umrisse"][1]["anzahl"], 3);
    let p = &b["richtungsprobe"]["einzelprobe"];
    assert_eq!(p["bezugspunkte"], 3);
    let q = &p["teile"][0];
    assert_eq!(
        (
            q["entwurfRmsM"].as_f64(),
            q["ohneRmsM"].as_f64(),
            q["umgekehrtRmsM"].as_f64()
        ),
        (Some(0.), Some(1.5), Some(3.))
    );
    assert!(agentenlauf::anwenden(&v, &g, &[], "Fachtest").is_err());
    let teil = planexport::teilmodell(&g, "Kopf").unwrap();
    assert_eq!(teil.ebenen[0].z, Some(-1.5));
    assert_eq!(teil.waende.len(), 3);
    assert!(planexport::zeichnung(&teil).is_err());
    // Die nächste obere Wand des Nachbarn beginnt im unteren Geschoss
    // auf derselben Achse, aber in umgekehrter Richtung.
    v["umbau"]["anbau"]["geschosse"] = json!([0, 1]);
    let vorher = agentenlauf::anwenden(&v, &m, &[], "Fachtest")
        .unwrap()
        .unwrap();
    let fund = vorher.anschluesse();
    assert_eq!(fund.len(), 1);
    assert!(fund[0].gegenlaeufig && fund[0].frei);
    assert!((fund[0].ueberdeckung - 1.3).abs() < 1e-8);
    assert!(planexport::teilmodell(&vorher, "").is_err());
    let befehl = json!({"umbau":{"wandfugen":[{"unten":"W1","oben":"K-1-3","beleg":"Synthetische Doppelachse"}]}});
    let mut sperre = vorher.clone();
    sperre.waende[1].fixiert = true;
    assert!(agentenlauf::anwenden(&befehl, &sperre, &[], "Fachtest").is_err());
    let mut mit = agentenlauf::anwenden(&befehl, &vorher, &[], "Fachtest")
        .unwrap()
        .unwrap();
    assert_eq!(vorher.waende, mit.waende);
    assert_eq!(mit.wandhoehe(&mit.waende[1]), Some(1.5));
    assert_eq!(
        planexport::teilmodell(&mit, "").unwrap().waende[1].hoehe,
        Some(1.5)
    );
    assert!(mit.anschluesse()[0].beleg.is_some());
    assert!(agentenlauf::anwenden(&befehl, &mit, &[], "Fachtest").is_err());
    mit.ebenen[1].z = Some(3.2);
    let mut geladen: Modell = serde_json::from_slice(&serde_json::to_vec(&mit).unwrap()).unwrap();
    geladen.pruefen().unwrap();
    assert_eq!(bericht::bericht(&geladen)["bauteile"][1]["kopfZ"], 1.6);
    geladen.waende[1].a[0] += 0.01;
    assert!(geladen.pruefen().is_err());
    geladen.wandfugen.clear();
    assert_eq!(geladen.wandhoehe(&geladen.waende[1]), Some(2.8));
    g.skalieren(2., "Prüfung");
    g.pruefen().unwrap();
    assert_eq!(g.platten(0).unwrap()[0].ring[0], [16., 0.]);
    assert_eq!(g.wandfuss(&g.waende[5]), Some(-3.));
}

#[test]
fn geschosswechsel_mit_wendung_und_aufgeloester_doppelzeichnung() {
    let mut m = rechteckhaus();
    m.ebenen.push(Ebene {
        name: "OG".into(),
        z: Some(3.),
        hoehe: Some(2.8),
        ..Default::default()
    });
    m.ebenen.push(Ebene {
        name: "DG".into(),
        z: Some(6.),
        hoehe: Some(2.8),
        ..Default::default()
    });
    for k in 1..=2 {
        let mut w = m.waende[0].clone();
        w.id = format!("Z{k}");
        w.ebene = k;
        w.oeffnungen[0].art = "Fenster".into();
        w.oeffnungen[0].anschlag = None;
        w.oeffnungen[0].id = format!("F{k}");
        w.drehen();
        m.waende.push(w);
    }
    let mut v = json!({"umbau":{"umsetzen":[{"id":"T","von":"W0","nach":"Z1","bruestung":0.1,"beleg":"Synthetische Prüfung"}]}});
    assert!(agentenlauf::anwenden(&v, &m, &[], "Fachtest").is_err());
    v["umbau"]["umsetzen"].as_array_mut().unwrap().push(json!({"id":"F1","von":"Z1","nach":"Z2","doppelt_mit":"F2","beleg":"Synthetisch doppelt erfasstes Treppenfeld"}));
    let g = agentenlauf::anwenden(&v, &m, &[], "Fachtest")
        .unwrap()
        .unwrap();
    assert!(g.waende[0].oeffnungen.is_empty());
    assert_eq!(g.waende[4].oeffnungen[0].id, "T");
    assert_eq!(g.waende[4].oeffnungen[0].ab, 5.);
    assert_eq!(g.zuordnungen[0].nachher_z, Some(3.1));
    assert_eq!(g.zuordnungen[1].vorher.id, "F1");
    assert_eq!(g.zuordnungen[1].nachher, "F2");
    assert_eq!(g.waende[5].oeffnungen.len(), 1);
    m.waende[5].fixiert = true;
    assert!(agentenlauf::anwenden(&v, &m, &[], "Fachtest").is_err());
}

#[test]
fn zwischenpodest_und_gelaende_bleiben_getrennt() {
    assert_eq!(
        agentenlauf::belegnummern("#4, 1–3").unwrap(),
        vec![4, 1, 2, 3]
    );
    assert!(agentenlauf::belegnummern("1-5, 5").is_err());
    assert!(agentenlauf::belegnummern("2–51").is_err());
    let mut m = rechteckhaus();
    m.ebenen.push(Ebene {
        name: "OG".into(),
        z: Some(3.),
        hoehe: Some(2.8),
        kontur: m.ebenen[0].kontur.clone(),
        ..Default::default()
    });
    let mut oben = m.waende[0].clone();
    oben.id = "Z1".into();
    oben.ebene = 1;
    oben.oeffnungen.clear();
    oben.drehen();
    m.waende.push(oben);
    let mut v = json!({"umbau":{"umsetzen":[{"von":"W0","nach":"W0","weiter_in":"Z1","id":"T","bruestung":1.5,"hoehe":2.2,"beleg":"Synthetische Prüfung, Tür über Zwischenpodest"}]}});
    let mut g = agentenlauf::anwenden(&v, &m, &[], "Fachtest")
        .unwrap()
        .unwrap();
    let f = g.fortsetzungen().unwrap()[&4][0];
    assert_eq!((f.von, f.bis), (5., 6.25));
    assert!((f.hoehe - 0.7).abs() < 1e-8);
    assert_eq!(g.zuordnungen[0].vorher_z, Some(0.));
    assert_eq!(g.waende[0].oeffnungen.len(), 1);
    assert!(g.waende[4].oeffnungen.is_empty());
    assert!(planexport::zeichnung(&g)
        .unwrap_err()
        .contains("Trägerwand"));
    let neu = |uk: f64| json!({"umbau":{"oeffnungen_neu":[{"wand":"Z1","oeffnung":{"id":"Oben","art":"Fenster","ab":5.1,"breite":0.8,"bruestung":uk,"hoehe":1.2,"quelle":"synthetisch"}}]}});
    assert!(agentenlauf::anwenden(&neu(0.6), &g, &[], "Fachtest").is_err());
    let klar = agentenlauf::anwenden(&neu(0.8), &g, &[], "Fachtest")
        .unwrap()
        .unwrap();
    assert_eq!(klar.waende[4].oeffnungen.len(), 1);
    assert!(agentenlauf::anwenden(&neu(0.8), &klar, &[], "Fachtest").is_err());
    let mut gesperrt = m.clone();
    gesperrt.waende[4].fixiert = true;
    assert!(agentenlauf::anwenden(&v, &gesperrt, &[], "Fachtest").is_err());
    v["umbau"]["umsetzen"][0]["weiter_in"] = json!("");
    assert!(agentenlauf::anwenden(&v, &m, &[], "Fachtest").is_err());
    g.adresse = "Prüfstand".into();
    let z = vec![vec![-50; 10]; 8];
    g.ort = Some(
        json!({"adresse":g.adresse,"gebaeude":[{"id":"G","kontur":g.ebenen[0].kontur}],
        "hoehen":{"relief":{"dgm_cm":z,"dom_cm":z,"basis_m":100.0,"ost_m":0.0,"sued_m":-6.0,"schritt_m":1.0}}}),
    );
    g.lage = Some(lage::Lage {
        id: "G".into(),
        faktor: 1.,
        grund: "synthetisch".into(),
        ..Default::default()
    });
    let profil = raum::relief::zugang::berechnen(&g, None, None).unwrap();
    assert_eq!(profil.eintraege.len(), 1);
    assert_eq!(profil.eintraege[0].punkte[0].differenz_m, None);
    g.lage.as_mut().unwrap().hoehenbezug = Some(lage::Hoehenbezug {
        raster_z: 100.,
        modell_z: 0.,
        beleg: "synthetisch".into(),
    });
    g.pruefen().unwrap();
    let b = bericht::bericht(&g);
    let zug = &b["gelaendeAnOeffnungen"]["eintraege"][0];
    assert_eq!(zug["punkte"].as_array().unwrap().len(), 5);
    assert_eq!(zug["punkte"][0]["differenz_m"], 2.);
    assert_eq!(b["bauteile"][0]["oeffnungen"][0]["sturzZ"], 3.7);
    assert_eq!(bericht::kompakt(&g)["zugaenge"]["profile"][0][0], "T");
    let noch: Modell = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    assert_eq!(g, noch);
    assert_eq!(noch.fortsetzungen().unwrap()[&4][0], f);
}

#[test]
fn konkurrierende_wandachsen_bleiben_reversibel() {
    let mut m = rechteckhaus();
    let mut aktiv = m.waende[0].oeffnungen[0].clone();
    aktiv.id = "Eingang".into();
    m.waende[1].oeffnungen.push(aktiv);
    m.ausbau = Some(ausbau::Ausbau {
        details: vec![ausbau::Detail {
            name: "Vordach".into(),
            quelle: "Synthetische Zeichnung".into(),
            art: "Quader".into(),
            punkte: vec![[1., 0., 2.], [3., 1., 2.2]],
            ..Default::default()
        }],
        gruppen: vec![ausbau::Gruppe {
            ids: vec!["T".into()],
            art: "Tür".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    let befehl = json!({"umbau":{"zurueckstellen":{"paare":[{"id":"T","wand":"W0","stattdessen":"Eingang"}],"details":[{"index":0,"name":"Vordach"}],"beleg":"Synthetische Eckzuordnung"}}});
    // Ein von Hand gesetzter Anschlag sowie eine Fixierung sperren die Rückstellung.
    assert!(agentenlauf::anwenden(&befehl, &m, &[], "Fachtest").is_err());
    m.waende[0].oeffnungen[0].anschlag = None;
    m.waende[1].fixiert = true;
    assert!(agentenlauf::anwenden(&befehl, &m, &[], "Fachtest").is_err());
    m.waende[1].fixiert = false;
    let v = agentenlauf::anwenden(&befehl, &m, &[], "Fachtest")
        .unwrap()
        .unwrap();
    let mut g: Modell = serde_json::from_slice(&serde_json::to_vec(&v).unwrap()).unwrap();
    g.pruefen().unwrap();
    assert!(g.reserviert("T") && g.waende[0].oeffnungen.is_empty());
    assert!(g.ausbau.as_ref().unwrap().details[0].verdeckt);
    let r = bericht::bericht(&g);
    assert_eq!(r["uebersicht"]["oeffnungen"], 1);
    assert_eq!(r["darstellungOhneZiel"], json!([]));
    let mut konflikt = g.clone();
    konflikt.waende[1].oeffnungen[0].id = "T".into();
    assert!(konflikt.pruefen().is_err());
    g.waende[0].drehen();
    g.waende[1].oeffnungen[0].hoehe = Some(2.4);
    g.skalieren(2., "Prüfung");
    g.wieder_aufnehmen(0).unwrap();
    assert_eq!(g.waende[0].oeffnungen[0].ab, 10.);
    assert_eq!(g.waende[1].oeffnungen[0].hoehe, Some(4.8));
    assert!(!g.ausbau.as_ref().unwrap().details[0].verdeckt);
    assert!(g.alternativen.is_empty());
}

#[test]
fn bruestung_teilfelder_echte_laibung_und_ruecknahme() {
    let mut m = rechteckhaus();
    m.quellen
        .push(format!("Aufnahme.jpg · SHA256 {}", "a".repeat(64)));
    let mut schritt = json!({"umbau":{"fenster":[{
        "ids":["T"],"bilder":[1],"beleg":"Synthetische Schnittprobe","vorher":"Tür","befund":"sichtbar",
        "felder":[{"art":"Fenster","bruestung":0.83,"anteil":0.6,"fluegel":2},
                  {"art":"Tür","bruestung":0.02,"anteil":0.4,"fluegel":1}]
    }]}});
    let anwenden =
        |v: &serde_json::Value, m: &Modell| agentenlauf::anwenden(v, m, &[], "Feldprüfung");
    assert!(anwenden(&schritt, &m).is_err(), "manueller Anschlag");
    m.waende[0].oeffnungen[0].anschlag = None;
    let neu = anwenden(&schritt, &m).unwrap().unwrap();
    let w = &neu.waende[0];
    let t = &w.oeffnungen[0];
    let f = &w.oeffnungen[1];
    assert_eq!((t.id.as_str(), t.ab, t.breite), ("T", 2.5, 0.5));
    assert_eq!(f.id, "T-F1");
    assert_eq!((f.ab, f.breite, f.bruestung), (1.75, 0.75, Some(0.83)));
    assert_eq!(f.hoehe.unwrap() + f.bruestung.unwrap(), 2.2);
    let zeichnung = planexport::zeichnung(&neu).unwrap();
    assert_eq!(zeichnung["items"][2]["kind"], "window");
    assert_eq!(zeichnung["items"][2]["sill"], 0.83);
    assert_eq!(zeichnung["items"][2]["b"], zeichnung["items"][1]["a"]);
    let geladen: Modell = serde_json::from_slice(&serde_json::to_vec(&neu).unwrap()).unwrap();
    let folge = json!({"umbau":{"fenster":[{
        "ids":["T-F1"],"bilder":[1],"beleg":"Trennung am Rahmen geprüft","vorher":"Fenster","befund":"sichtbar",
        "felder":[{"art":"Fenster","bruestung":0.83,"anteil":1.0,"fluegel":1}]
    }]}});
    let teil = anwenden(&folge, &geladen).unwrap().unwrap();
    let teil: Modell = serde_json::from_slice(&serde_json::to_vec(&teil).unwrap()).unwrap();
    let ausgabe = bericht::bericht(&teil);
    assert_eq!(ausgabe["uebersicht"]["geteilteOeffnungen"], 1);
    assert_eq!(ausgabe["fenstergruppen"][0]["felder"], json!(["T-F1", "T"]));
    assert_eq!(ausgabe["fensterSeitBefundGeaendert"], json!([]));
    assert!(!teil
        .fensterpruefung("T")
        .unwrap()
        .feld_veraendert(&teil, "T"));
    assert!(teil.fenster_zurueck("T").is_err());
    let rueck = teil.fenster_zurueck("T-F1").unwrap();
    assert_eq!(rueck.fensterbuch, geladen.fensterbuch);
    assert_eq!(rueck.waende, geladen.waende);
    assert_eq!(rueck.ausbau, geladen.ausbau);
    let alt = geladen.fenster_zurueck("T-F1").unwrap();
    assert_eq!(alt.waende, m.waende);
    assert_eq!(alt.ausbau, m.ausbau);
    assert!(alt.fensterbuch.is_empty());
    let mut edit = geladen;
    edit.waende[0].oeffnungen[1].bruestung = Some(0.71);
    assert_eq!(edit.offene_feldwechsel(), vec!["T-F1"]);
    assert!(!edit.fenstergruppen()[0].aktuell);
    assert!(edit.fenster_zurueck("T").is_err());
    schritt["umbau"]["fenster"][0]["bilder"] = json!([2]);
    assert!(anwenden(&schritt, &m).is_err(), "unbekanntes Foto");
    schritt["umbau"]["fenster"][0]["bilder"] = json!([1]);
    schritt["umbau"]["fenster"][0]["felder"][1]["anteil"] = json!(0.7);
    assert!(anwenden(&schritt, &m).is_err(), "ungültige Feldbreiten");
}

#[test]
fn sonnenschein_ausrichtung_lokale_zeit_und_schattenkoerper() {
    use crate::atelier::{raum::schatten, sonne::Studie};
    let mut m = rechteckhaus();
    m.adresse = "Prüfstand".into();
    let gitter = vec![vec![0; 25]; 25];
    let bauteile = json!([{"id":"eigen","kontur":m.ebenen[0].kontur},
        {"id":"nachbar","kontur":[[-8.,9.],[16.,9.],[16.,12.],[-8.,12.]],"n":40,"abdeckung":1.,
        "terrain_m":200.,"dom_m":214.,"punkte_cm":[[-500,1000,21400],[600,1000,21400],[1400,1000,21400]]}]);
    m.ort = Some(
        json!({"adresse":"Prüfstand","treffer":{"wgs84":[15.,46.5]},"gebaeude":bauteile,
            "hoehen":{"umfeld":{"gebaeude":bauteile},"relief":{"dgm_cm":gitter,"dom_cm":gitter,"schritt_m":1.,
                "basis_m":200.,"ost_m":-10.,"sued_m":-8.}}}),
    );
    m.lage = Some(lage::Lage {
        id: "eigen".into(),
        grund: "Test".into(),
        faktor: 1.,
        hoehenbezug: Some(lage::Hoehenbezug {
            modell_z: 0.,
            raster_z: 200.,
            beleg: "Synthetischer Bezug".into(),
        }),
        ..Default::default()
    });
    m.waende[2].dicke = None;
    m.waende[2].oeffnungen.push(Oeffnung {
        id: "S".into(),
        art: "Fenster".into(),
        ab: 3.,
        breite: 2.,
        bruestung: Some(0.9),
        hoehe: Some(1.3),
        ..Default::default()
    });
    let mut s = Studie::default();
    let winter = s.stand(&m).unwrap();
    assert_eq!(winter.utc_minuten, 60);
    assert!((winter.hoehe_grad - 20.1).abs() < 0.3);
    assert!((winter.azimut_grad - 180.).abs() < 1.2);
    assert!((winter.strahl.iter().map(|n| n * n).sum::<f64>() - 1.).abs() < 1e-10);
    m.nachaufnahme(
        vec![sichtluecken::Vorschlag {
            waende: vec!["W1".into()],
            bilder: Vec::new(),
            beleg: "Außenwand verdeckt".into(),
            blick: "Seitlicher Blick".into(),
        }],
        true,
    )
    .unwrap();
    let r = schatten::bericht(&m, &s, false).unwrap();
    assert_eq!(r["waendeZurNachaufnahme"], 1);
    assert_eq!(r["zeitpunkt"]["fenster"].as_array().unwrap().len(), 1);
    assert_eq!(r["umfeld"]["selbst"], json!(["eigen"]));
    assert_eq!(r["zeitpunkt"]["fenster"][0]["weitere"]["nachbar"], 144);
    let quelle = &r["zeitpunkt"]["fenster"][0]["ursachen"][0];
    assert_eq!(quelle["anzahl"], 144);
    assert_eq!(quelle["name"], "nachbar");
    assert_eq!(quelle["umgebung"], true);
    assert!((quelle["von"][1].as_f64().unwrap() - 5.).abs() < 1e-5);
    assert!((quelle["bis"][1].as_f64().unwrap() - 9.).abs() < 1e-5);
    assert!((quelle["laenge_m"].as_f64().unwrap() * winter.strahl[1] - 4.).abs() < 1e-5);
    let mut blatt = zeichnung::Blatt::default();
    blatt.schatten(false);
    blatt.wahl(Some(2), Some(0));
    blatt.ausschnitt_setzen(&m, raum::Blick::Strahl(None));
    assert_eq!(blatt.pruefblick, raum::Blick::Strahl(None));
    blatt.fit();
    assert_eq!(blatt.pruefblick, raum::Blick::Modell);
    assert_eq!(blatt.loch, Some(0));
    s.umgebung = false;
    let r = schatten::bericht(&m, &s, false).unwrap();
    assert_eq!(r["zeitpunkt"]["fenster"][0]["direkt"], 144);
    // Nur grafisch eingetragene 50 cm Tiefe dürfen in der Gegenprobe
    // keinen Schatten werfen. Am Südfenster wird genau eine Reihe zusätzlich
    // vom Sturz getroffen (0,25 m · tan(20°) zwischen 1/24 und 3/24 der Höhe).
    let mut achse = m.clone();
    achse.ausbau = Some(ausbau::Ausbau {
        gruppen: vec![ausbau::Gruppe {
            ids: vec!["W2".into()],
            tiefe: Some(0.5),
            quelle: "Synthetische Geometrie".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    let stand = |m: &Modell, st: &Studie| {
        schatten::bericht(m, st, false).unwrap()["zeitpunkt"]["fenster"][0].clone()
    };
    let mit_tiefe = stand(&achse, &s);
    assert_eq!(mit_tiefe["direkt"], 132);
    assert_eq!(mit_tiefe["wandtiefe_im_modell_m"], 0.5);
    assert_eq!(mit_tiefe["wanddicke_m"], serde_json::Value::Null);
    let mut ohne = s.clone();
    ohne.ohne_wandannahmen = true;
    let achsflaeche = stand(&achse, &ohne);
    assert_eq!(achsflaeche["direkt"], 144);
    assert_eq!(achsflaeche["brutto_m2"], 2.6);
    assert!((achsflaeche["direkt_m2"].as_f64().unwrap() - 2.6).abs() < 1e-8);
    assert_eq!(
        achsflaeche["wandtiefe_im_modell_m"],
        serde_json::Value::Null
    );
    achse.waende[2].dicke = Some(0.5);
    assert_eq!(stand(&achse, &ohne)["direkt"], 132);
    assert_eq!(stand(&achse, &ohne)["wanddicke_m"], 0.5);
    m.waende[2].drehen();
    assert_eq!(
        schatten::bericht(&m, &s, false).unwrap()["zeitpunkt"]["fenster"][0]["direkt"],
        144
    );
    m.quellen
        .push(format!("Aufnahme.jpg · SHA256 {}", "b".repeat(64)));
    m.ausbau = Some(ausbau::Ausbau {
        details: vec![ausbau::Detail {
            name: "Vergleichsfläche".into(),
            quelle: "Prüfstand".into(),
            art: "Quader".into(),
            punkte: vec![[2.9, 5.08, 0.8], [5.1, 5.1, 2.4]],
            ..Default::default()
        }],
        ..Default::default()
    });
    let fall = json!({"umbau":{"sonnenschutz":[{"details":[0],"beleg":"Bild des synthetischen Schilds","bilder":[1],"art":"Rollladen"}]}});
    let mut falsch = fall.clone();
    falsch["umbau"]["sonnenschutz"][0]["details"] = json!([0, 0]);
    assert!(agentenlauf::anwenden(&falsch, &m, &[], "Fachtest").is_err());
    falsch["umbau"]["sonnenschutz"][0]["details"] = json!([0]);
    falsch["umbau"]["sonnenschutz"][0]["bilder"] = json!([2]);
    assert!(agentenlauf::anwenden(&falsch, &m, &[], "Fachtest").is_err());
    m = agentenlauf::anwenden(&fall, &m, &[], "Fachtest")
        .unwrap()
        .unwrap();
    let frei = schatten::bericht(&m, &s, false).unwrap();
    assert_eq!(frei["zeitpunkt"]["fenster"][0]["direkt"], 144);
    s.aufnahmezustand = true;
    let mit = schatten::bericht(&m, &s, false).unwrap();
    assert_eq!(mit["zeitpunkt"]["fenster"][0]["selbst"], 144);
    assert_eq!(mit["beweglicherSonnenschutz"][0]["bilder"], json!([1]));
    let q = &mit["zeitpunkt"]["fenster"][0]["ursachen"][0];
    assert_eq!(q["name"], "Detail 0 · Vergleichsfläche");
    assert_eq!(q["umgebung"], false);
    assert!((q["bis"][1].as_f64().unwrap() - 5.08).abs() < 1e-5);
    let mut mit_zwei = m.clone();
    let mut vorn = mit_zwei.ausbau.as_ref().unwrap().details[0].clone();
    vorn.name = "Näher am Fenster".into();
    vorn.punkte[0][1] = 5.03;
    vorn.punkte[1][1] = 5.06;
    mit_zwei.ausbau.as_mut().unwrap().details.push(vorn);
    let probe = schatten::bericht(&mit_zwei, &s, false).unwrap();
    assert_eq!(
        probe["zeitpunkt"]["fenster"][0]["ursachen"][0]["name"],
        "Detail 1 · Näher am Fenster"
    );
    assert_eq!(
        probe["zeitpunkt"]["fenster"][0]["ursachen"][0]["anzahl"],
        144
    );
    assert_eq!(
        frei["beweglicherSonnenschutz"],
        mit["beweglicherSonnenschutz"]
    );
    m.ort.as_mut().unwrap()["fernhorizont"] =
        json!({"nord_hoehe_grad":(0..12).map(|i|[i*30,25]).collect::<Vec<_>>()});
    assert!(!s.stand(&m).unwrap().direkt());
    s.zeit = "2026-03-29T02:25".into();
    assert!(s.stand(&m).is_err());
    s.zeit = "2026-10-25T02:25".into();
    assert_eq!(s.stand(&m).unwrap().utc_minuten, 120);
    s.zweite_stunde = true;
    assert_eq!(s.stand(&m).unwrap().utc_minuten, 60);
    s.zeit = "2026-06-21T13:00".into();
    let sommer = s.stand(&m).unwrap();
    assert_eq!(sommer.utc_minuten, 120);
    assert!((sommer.hoehe_grad - 66.95).abs() < 0.3 && sommer.direkt());
    m.sonne = Some(s);
    assert_eq!(
        m,
        serde_json::from_slice::<Modell>(&serde_json::to_vec(&m).unwrap()).unwrap()
    );
}

#[test]
fn verdeckung_bleibt_ohne_ersatzfenster_und_folgt_dem_pruefstand() {
    use sichtluecken::Status;
    let mut m = rechteckhaus();
    m.quellen
        .push(format!("Standort.jpg · SHA256 {}", "e".repeat(64)));
    let mut t = json!({"umbau":{"sichtluecken":[{
        "waende":["W1","W2"],"bilder":[1],"beleg":"Sichtblende verdeckt den unteren Abschluss.",
        "blick":"Seitlicher Blick auf die Rückwand mit sichtbarer Schwelle."
    }]}});
    let anwenden =
        |v: &serde_json::Value, m: &Modell| agentenlauf::anwenden(v, m, &[], "Fassadenkontrolle");
    let mut neu = anwenden(&t, &m).unwrap().unwrap();
    assert_eq!(neu.sichtauftraege(), 2);
    assert_eq!(m.waende, neu.waende);
    assert_eq!(m.fensterbuch, neu.fensterbuch);
    assert_eq!(
        bericht::bericht(&neu)["sichtluecken"][0]["status"],
        "Nachaufnahme"
    );
    assert!(anwenden(&t, &neu).is_err(), "bereits markiert");
    let mut gemischt = t.clone();
    gemischt["umbau"]["aendern"] = json!([]);
    assert!(anwenden(&gemischt, &m).is_err());
    t["umbau"]["sichtluecken"][0]["bilder"] = json!([2]);
    assert!(anwenden(&t, &m).is_err(), "kein zweites Foto");
    assert!(neu.sichtvermerk("W2", true, " ").is_err());
    neu.sichtvermerk("W2", true, "Kontrolle am Bau, durchgehend geschlossen.")
        .unwrap();
    let mut stand: Modell = serde_json::from_slice(&serde_json::to_vec(&neu).unwrap()).unwrap();
    stand.pruefen().unwrap();
    assert_eq!(stand.sichtauftraege(), 1);
    stand.waende[2].drehen();
    assert_eq!(
        stand.luecke("W2").unwrap().status(&stand),
        Status::Geaendert
    );
    assert_eq!(stand.sichtauftraege(), 2);
    stand
        .sichtvermerk("W2", false, "Neue Richtung und Zuordnung prüfen.")
        .unwrap();
    assert_eq!(stand.luecke("W2").unwrap().verlauf.len(), 2);
    stand.waende.remove(2);
    assert_eq!(stand.luecke("W2").unwrap().status(&stand), Status::Fehlt);
}

#[test]
fn balkontiefe_verschiebt_vorderkante_und_gelaender_gemeinsam() {
    let mut m = rechteckhaus();
    m.quellen
        .push(format!("Profil.jpg · SHA256 {}", "e".repeat(64)));
    m.flaechen.push(Flaeche {
        name: "Balkon".into(),
        kontur: vec![[1., 5.], [5., 5.], [5., 6.6], [1., 6.6]],
        dicke: Some(0.15),
        quelle: "Kontrollkörper".into(),
        ..Default::default()
    });
    let g = ausbau::Detail {
        name: "Seitengeländer".into(),
        art: "Geländer".into(),
        punkte: vec![
            [1.1, 5.25, 0.],
            [1.1, 6.5, 0.],
            [4.9, 6.5, 0.],
            [4.9, 5.25, 0.],
        ],
        hoehe: 1.,
        breite: 0.03,
        quelle: "Synthetische Prüfung".into(),
        ..Default::default()
    };
    m.ausbau = Some(ausbau::Ausbau {
        details: vec![g],
        ..Default::default()
    });
    let v = json!({"umbau":{"ausladung":{"wand":"W2","bisher_m":1.6,"tiefe_m":0.9,"flaechen":[0],"details":[0],"bilder":[1],"beleg":"Synthetisches Profil"}}});
    let anwenden = |v: &serde_json::Value, m: &Modell| agentenlauf::anwenden(v, m, &[], "Balkon");
    let mut fehlt = v.clone();
    fehlt["umbau"]["ausladung"]["details"] = json!([]);
    assert!(anwenden(&fehlt, &m).is_err());
    let neu = anwenden(&v, &m).unwrap().unwrap();
    assert_eq!(neu.waende, m.waende);
    let r = &neu.flaechen[0].kontur;
    assert_eq!(&r[..2], &m.flaechen[0].kontur[..2]);
    assert!((r[2][1] - 5.9).abs() < 1e-8);
    let d = &neu.ausbau.as_ref().unwrap().details[0].punkte;
    assert_eq!(d[0], [1.1, 5.25, 0.]);
    assert!((d[1][1] - 5.8).abs() < 1e-8);
    let mut geladen: Modell = serde_json::from_slice(&serde_json::to_vec(&neu).unwrap()).unwrap();
    let vorher = geladen.ausladung_zurueck("W2").unwrap();
    assert_eq!(vorher.flaechen, m.flaechen);
    assert_eq!(vorher.ausbau, m.ausbau);
    assert!(anwenden(&v, &neu).is_err(), "Ausgangsmaß veraltet");
    geladen.ausbau.as_mut().unwrap().details[0].hoehe += 0.1;
    assert!(geladen.ausladung_zurueck("W2").is_err());
    m.waende[2].drehen();
    assert_eq!(anwenden(&v, &m).unwrap().unwrap().flaechen, neu.flaechen);
    m.waende[2].fixiert = true;
    assert!(anwenden(&v, &m).is_err());
}

#[test]
#[ignore = "Lokale Testantworten über Loopback, benötigt SURVEY_PYTHON mit Pillow. Kein Modell."]
fn modellanschluss_ohne_modell() {
    use crate::ki::{Anbieter, Verbindung, Ziel, Zugang};
    use agentenlauf::{client, Auftrag, Denkstufe};
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        sync::atomic::AtomicBool,
    };
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let ki = Verbindung {
        anbieter: Anbieter::Lokal,
        ziel: Some(Ziel {
            adresse: format!("http://{}/v1", socket.local_addr().unwrap()),
            modell: "synthetisch".into(),
            zugang: Zugang::Sitzung,
            schluessel: "nur-test".into(),
            bilder: true,
            schema: true,
            ..Default::default()
        }),
    };
    let empfaenger = std::thread::spawn(move || {
        for schritt in 0..6 {
            let (mut client, _) = socket.accept().unwrap();
            client
                .set_read_timeout(Some(std::time::Duration::from_secs(8)))
                .unwrap();
            let mut reader = BufReader::new(&client);
            let mut kopf = String::new();
            while !kopf.ends_with("\r\n\r\n") {
                assert!(reader.read_line(&mut kopf).unwrap() > 0);
            }
            assert!(kopf.contains("Authorization: Bearer nur-test\r\n"));
            let antwort = if schritt == 0 {
                assert!(kopf.starts_with("GET /v1/models "));
                json!({"data":[{"id":"synthetisch"}]}).to_string()
            } else {
                assert!(kopf.starts_with("POST /v1/chat/completions "));
                let n = kopf
                    .lines()
                    .find_map(|x| x.strip_prefix("Content-Length: "))
                    .unwrap()
                    .parse::<usize>()
                    .unwrap();
                let mut daten = vec![0; n];
                reader.read_exact(&mut daten).unwrap();
                let body = String::from_utf8(daten).unwrap();
                assert!(!body.contains("nur-test"));
                let msg: serde_json::Value = serde_json::from_str(&body).unwrap();
                assert_eq!(msg["model"], "synthetisch");
                assert_eq!(msg["stream"], false);
                let inhalt = match schritt {
                    1 => {
                        assert!(!body.contains("Kontrollkörper"));
                        json!({"ok":true})
                    }
                    2 => {
                        assert_eq!(msg["response_format"]["type"], "json_schema");
                        assert!(!body.contains("Kontrollkörper"));
                        json!({"Objekt":"Tür","Nummer":1,"Handlung":"Auswählen"})
                    }
                    3 | 4 => {
                        assert!(body.contains("Kontrollkörper"));
                        assert!(body.contains("data:image/"));
                        assert!(!body.contains("GeheimerUnterordner"));
                        json!({"antwort":"Synthetische Änderung","umbau":{"aendern":[{"ids":["T"],"wert":{"breite":1.1},"beleg":"Testmaß"}]}})
                    }
                    _ => {
                        assert!(body.contains("data:image/"));
                        assert_eq!(msg["response_format"]["type"], "json_schema");
                        json!({"befund":"Nur Transporttest","stellen":[],"stiegen":[],"offen":["Keine Ableitung aus Testdaten."]})
                    }
                };
                json!({"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":inhalt.to_string()}}],
                    "usage":{"prompt_tokens":12,"completion_tokens":9}}).to_string()
            };
            write!(client,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",antwort.len(),antwort).unwrap();
        }
    });
    let stop = AtomicBool::new(false);
    assert_eq!(client::modelle(&ki, &stop).unwrap(), ["synthetisch"]);
    client::probe(&ki, &stop).unwrap();
    let dialog = client::dialog(
        &ki,
        Denkstufe::High,
        json!({"prompt":"Bitte die erste Tür auswählen.","state":{},"history":[]}),
        &stop,
    )
    .unwrap();
    assert_eq!(dialog["tool"], "select");
    let mut m = rechteckhaus();
    let d = std::env::temp_dir().join(format!("GeheimerUnterordner-{}", m.id));
    fs::create_dir(&d).unwrap();
    let bild = d.join("Test.png");
    image::RgbImage::new(480, 360).save(&bild).unwrap();
    let mut a = Auftrag {
        ki,
        frage: "Die Testtür auf 110 cm ändern.".into(),
        dateien: vec![bild.clone()],
        ..Default::default()
    };
    let r = agentenlauf::auswerten(&a, &m, &stop, |_| {}).unwrap();
    assert_eq!(m.waende[0].oeffnungen[0].breite, 1.25);
    let v = r.modell.unwrap();
    assert_eq!(v.waende[0].oeffnungen[0].breite, 1.1);
    assert!(r.lauf.starts_with("Lokal · synthetisch · "));
    assert_eq!(r.aufrufe[0].eingabe, Some(12));
    assert!(r.aufrufe[0].stufe.is_none());
    assert!(!serde_json::to_string(&v).unwrap().contains("nur-test"));
    m.waende[0].fixiert = true;
    assert!(agentenlauf::auswerten(&a, &m, &stop, |_| {}).is_err());
    a.begehung = true;
    let r = agentenlauf::auswerten(&a, &m, &stop, |_| {}).unwrap();
    assert_eq!(r.modell.unwrap().begehungen.len(), 1);
    a.video = begehung::Videoweg::Original;
    assert!(agentenlauf::auswerten(&a, &m, &stop, |_| {})
        .unwrap_err()
        .text
        .contains("ChatGPT"));
    empfaenger.join().unwrap();
    fs::remove_file(bild).unwrap();
    fs::remove_dir(d).unwrap();
}
