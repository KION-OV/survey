//! Synthetisches Abbild im KPLAN-Format, ohne Projekt- und Kundendaten.
#![cfg(feature = "plan")]
use kionov_ansicht3d::{
    bau,
    plan::{Fenster, Grundlage, Zeile},
    *,
};
use serde_json::json;
use std::collections::BTreeSet;

const WALL: &str = r#"{"item":{"id":8,"kind":"wall","a":{"x":4,"y":1.5},"b":{"x":10,"y":1.5},"thick":0.4,"height":3,"host":0}}"#;
const WINDOW: &str = r#"{"item":{"id":9,"kind":"window","a":{"x":4.5,"y":1.5},"b":{"x":6,"y":1.5},"thick":0.4,"height":1.2,"sill":0.8,"host":8}}"#;
fn wand() -> Zeile<'static> {
    Zeile {
        token: "W",
        geschoss: 0,
        lokal: 8,
        klasse: "WALL",
        wand: None,
        daten: WALL.as_bytes(),
    }
}
fn fenster() -> Zeile<'static> {
    Zeile {
        token: "F",
        geschoss: 0,
        lokal: 9,
        klasse: "WINDOW",
        wand: Some("W"),
        daten: WINDOW.as_bytes(),
    }
}
fn kopf() -> serde_json::Value {
    json!({"book":{"meta":{"uid":"P","revision":"R"}},"modelId":"M"})
}
fn laden(header: serde_json::Value, rows: Vec<Zeile<'_>>) -> Grundlage {
    Grundlage::kplan(&serde_json::to_vec(&header).unwrap(), rows, 11, "Inhalt")
}
#[test]
fn identitaet_einheiten_und_echte_oeffnung() {
    let quelle = laden(kopf(), vec![fenster(), wand()]);
    let g = quelle
        .abgleichen("P", "M", "R · Stand 11", "Inhalt")
        .unwrap();
    assert_eq!(g.stand().modell, "M");
    assert!(quelle
        .abgleichen("P", "anderes", "R · Stand 11", "Inhalt")
        .is_err());
    let mut kopie = kopf();
    kopie["book"]["meta"]["modelId"] = json!("anderes");
    assert!(laden(kopie, vec![wand()]).gebaeude().is_err());
    assert_eq!(g.paket.objekte.len(), 2);
    assert!(g.hinweise.is_empty());
    assert!(quelle
        .abgleichen("P", "M", "R · Stand 12", "Inhalt")
        .is_err());
    assert!(quelle.abgleichen("P", "M", "R · Stand 11", "neu").is_err());
    assert!(quelle
        .abgleichen("unbekannt", "M", "R · Stand 11", "Inhalt")
        .is_err());
    let f = g
        .paket
        .objekte
        .iter()
        .find(|o| o.kennung.id == "F")
        .unwrap();
    assert_eq!(
        f.kennung.bezuege[0].quelle,
        Quelle::Plan { token: "F".into() }
    );
    let pts = f.dreiecke.iter().flat_map(|(p, _)| p);
    for p in pts {
        assert!((4.5 - 1e-8..=6. + 1e-8).contains(&p[0]));
        assert!((-1.71..=-1.29).contains(&p[1]));
        assert!((0.8 - 1e-8..=2. + 1e-8).contains(&p[2]));
    }
    for (layers, erwartet) in [
        (BTreeSet::new(), Some("F")),
        (BTreeSet::from(["Öffnungen".into()]), None),
    ] {
        let m = g.paket.bauen(&layers).unwrap();
        let z = m.szene();
        let bild = Bild::bauen(
            &egui::Context::default(),
            &z,
            Blick {
                yaw: 0.,
                pitch: 0.,
                ..Default::default()
            },
            Darstellung {
                size: [620, 345],
                ss: 1,
                wahl: None,
                glas: None,
                schnitt: None,
                gpu: false,
            },
            |_| {},
        );
        for (x, ziel) in [(5.25, erwartet), (8.2, Some("W"))] {
            let pos = bild.cam.screen(welt([x, -1.5, 1.3], z.mitte)).to_vec2();
            let (id, _, _) = treffer::Index::neu(&z).punkt(&z, &bild, pos, None, true);
            assert_eq!(bild.hit(pos), id);
            assert_eq!(m.kennung(id).map(|k| k.id.as_str()), ziel);
        }
    }
    let bericht = g.pruefbericht().unwrap();
    assert_eq!(bericht["objekte"], 2);
    assert_eq!(bericht["sha256"].as_str().unwrap().len(), 64);
}
#[test]
fn messen_zwischen_geschossen_und_geaenderter_bezug() {
    let mut h = kopf();
    let platte = json!({"outline":[{"x":0,"y":0},{"x":11,"y":0},{"x":11,"y":3},{"x":0,"y":3}],"slab":0.24,"finish":0.06});
    let e = json!({"clear":3,"plate":platte});
    h["book"]["house"] = json!({"datum":{"ground":1,"offset":0.25},"levels":[e,e,e],"roof":platte});
    h["other"] = json!([{"slot":"slab/0","token":"UG"},{"slot":"slab/1","token":"EG"},{"slot":"slab/2","token":"OG"},{"slot":"roof-slab","token":"D"}]);
    let g = laden(h, vec![wand(), fenster()]);
    let m = g.gebaeude().unwrap();
    let oben = |token: &str| {
        m.paket
            .objekte
            .iter()
            .find(|o| o.kennung.id == token)
            .unwrap()
            .dreiecke
            .iter()
            .flat_map(|(t, _)| t)
            .map(|p| p[2])
            .fold(f64::NEG_INFINITY, f64::max)
    };
    assert!((oben("EG") - oben("UG") - 3.30).abs() < 1e-9);
    assert!((oben("OG") - oben("EG") - 3.30).abs() < 1e-9);
    assert!((oben("W") + 0.05).abs() < 1e-9);
    let ctx = egui::Context::default();
    let mut view = Fenster::default();
    for (hash, ok) in [("Inhalt", true), ("anderer Stand", false), ("Inhalt", true)] {
        let _ = ctx.run(Default::default(), |c| {
            egui::CentralPanel::default().show(c, |ui| {
                assert_eq!(
                    view.zeigen(ui, &g, ("P", "M", "R · Stand 11", hash), 0, Some("F"), 300.)
                        .is_ok(),
                    ok
                );
            });
        });
        assert_eq!(view.ansicht().is_some(), ok);
        if let Some(a) = view.ansicht() {
            assert!(std::ptr::eq(a.paket(), m.paket.as_ref()));
            assert!(
                a.viewer.bildstand(a.sichtbar()).unwrap().0.size[0]
                    <= ctx.input(|i| i.max_texture_side)
            );
        }
    }
}
#[test]
fn falscher_bezug_oder_ungueltiger_ausschnitt_wird_nie_gefuellt() {
    for fehler in [
        vec![wand(), wand()],
        vec![
            wand(),
            Zeile {
                wand: Some("andere"),
                ..fenster()
            },
        ],
        vec![
            wand(),
            Zeile {
                geschoss: 1,
                ..fenster()
            },
        ],
        vec![Zeile {
            klasse: "DOOR",
            ..wand()
        }],
    ] {
        assert!(laden(kopf(), fehler).gebaeude().is_err());
    }
    let g = laden(kopf(), vec![wand()]);
    let mut o = Objekt::neu(g.gebaeude().unwrap().paket.objekte[0].kennung.clone());
    let rand = [[0., 0.], [8., 0.], [8., 6.], [0., 6.]];
    let loch = vec![[1., 1.], [2., 1.], [2., 4.], [1., 4.]];
    bau::horizontal(&mut o, &rand, &[loch], 0., [0; 3]).unwrap();
    let summe: f64 = o
        .dreiecke
        .iter()
        .map(|([a, b, c], _)| ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])) / 2.)
        .sum();
    assert!((summe - 45.).abs() < 1e-9);
    assert!(bau::platte(&mut o, &rand, &[], 1., 0., [0; 3]).is_err());
}
