//! Regressionen für die fensterlose Ausgabe.
//! SPDX-License-Identifier: AGPL-3.0-only
use kionov_ansicht3d::*;

fn modell() -> Modell {
    let mut p = Paket::default();
    p.staende.insert(
        "s".into(),
        Stand {
            projekt: "A".into(),
            modell: "B".into(),
            revision: "1".into(),
            pruefwert: "Test".into(),
        },
    );
    for (id, y) in [("vorne", -1.), ("hinten", 1.)] {
        let mut o = Objekt::neu(Kennung {
            id: id.into(),
            layer: id.into(),
            gruppe: id.into(),
            titel: id.into(),
            bezuege: vec![Bezug {
                stand: "s".into(),
                quelle: Quelle::Fach {
                    modul: "Test".into(),
                    objekt: id.into(),
                },
            }],
        });
        // Erste Ecke auf der Ebene X=0. Die Kante zur zweiten Ecke verlässt den Halbraum.
        o.dreiecke
            .push(([[0., y, 1.], [1., y, -1.], [-1., y, -1.]], [220, 80, 40]));
        p.objekte.push(o);
    }
    p.bauen(&Default::default()).unwrap()
}

fn frontal() -> Blick {
    Blick {
        yaw: 0.,
        pitch: 0.,
        ..Default::default()
    }
}

#[test]
fn schnitt_durch_ecke_behaelt_die_sichtbare_haelfte() {
    let m = modell();
    for (rev, x, weg) in [(false, 80, 120), (true, 120, 80)] {
        let b = m
            .rendern(frontal(), [201, 201], Some((0, 0., rev)))
            .unwrap();
        assert_eq!(b.pixel([x, 100]).unwrap().0.id, "vorne");
        assert_eq!(b.auswahl([x, 100]).unwrap().0.id, "vorne");
        assert!(b.pixel([weg, 100]).is_none());
        assert!(b.auswahl([weg, 100]).is_none());
    }
}

#[test]
fn tiefe_und_auswahl_stimmen_mit_der_texturvariante_ueberein() {
    let m = modell();
    for (schnitt, name, tiefe) in [(None, "vorne", 1.), (Some((1, 0., true)), "hinten", -1.)] {
        let b = m.rendern(frontal(), [201, 201], schnitt).unwrap();
        let k = Darstellung {
            size: [201, 201],
            ss: 1,
            wahl: None,
            glas: None,
            schnitt,
            gpu: false,
        };
        let gui = Bild::bauen(&egui::Context::default(), &m.szene(), frontal(), k, |_| {});
        assert_eq!(gui.ids, b.bild().ids);
        assert_eq!(gui.tiefe, b.bild().tiefe);
        let (obj, d) = b.pixel([100, 100]).unwrap();
        assert_eq!((obj.id.as_str(), d), (name, tiefe));
        let (obj, p) = b.auswahl([100, 100]).unwrap();
        assert_eq!(obj.id, name);
        assert_eq!(p, [0., -f64::from(tiefe), 0.]);
        assert_ne!(b.farben()[100 * 201 + 100], b.farben()[0]);
        assert_eq!(b.bild().tiefe[0], f32::NEG_INFINITY);
        assert!(b.pixel([usize::MAX, 0]).is_none());
        assert!(b.auswahl([0, 201]).is_none());
    }
}

#[test]
fn fehler_vor_der_rasterung() {
    let m = modell();
    for size in [[0, 100], [1, 4097], [usize::MAX, usize::MAX]] {
        assert!(m.rendern(frontal(), size, None).is_err());
    }
    for schnitt in [Some((3, 0., false)), Some((0, f64::NAN, true))] {
        assert!(m.rendern(frontal(), [1, 1], schnitt).is_err());
    }
    for b in [
        Blick {
            zoom: 0.,
            ..frontal()
        },
        Blick {
            yaw: f32::NAN,
            ..frontal()
        },
        Blick {
            ziel: Some(([0.; 3], 0.)),
            ..frontal()
        },
    ] {
        assert!(m.rendern(b, [1, 1], None).is_err());
    }
}
