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
    let v = astra::anwenden(&delta, &m, &[], "Fachtest")
        .unwrap()
        .unwrap();
    assert_eq!(v.waende[0].oeffnungen[0].breite, 1.1);
    m.waende[0].fixiert = true;
    assert!(astra::anwenden(&delta, &m, &[], "Fachtest").is_err());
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
    let q = abgleich::vergleichen(&a, &b, [0, 0], 1.).unwrap();
    assert_eq!(q.paare.len(), 1);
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
    assert!(astra::anwenden(&fremd, &m, &[], "Fachtest").is_err());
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
    m = astra::anwenden(&p, &m, &[q], "Fachtest").unwrap().unwrap();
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
