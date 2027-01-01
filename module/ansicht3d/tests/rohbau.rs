//! Referenzen für Biegeradius, Tiefentest und dauerhafte Objektkennungen.
//! SPDX-License-Identifier: AGPL-3.0-only
use kionov_ansicht3d::{staebe::*, Blick};

fn form(id: u32) -> Biegestab {
    Biegestab {
        id,
        punkte: vec![[-1., 0., 0.], [0., 0., 0.], [0., 0., 1.]],
        radius: 0.02,
        biegeradius: 0.2,
        farbe: [32, 140, 110],
    }
}
fn neu() -> Bestand {
    Bestand::neu([-2.; 3], [2.; 3]).unwrap()
}
fn blick(ziel: [f64; 3], spanne: f32) -> Blick {
    Blick {
        yaw: 0.,
        pitch: 0.,
        ziel: Some((ziel, spanne)),
        ..Default::default()
    }
}
fn wand(id: u32) -> Bauteil {
    let [a, b, c, d] = [
        [-1., -0.1, -1.],
        [1., -0.1, -1.],
        [1., -0.1, 1.],
        [-1., -0.1, 1.],
    ];
    Bauteil {
        id,
        dreiecke: vec![([a, b, c], [148; 3]), ([c, d, a], [148; 3])],
    }
}
#[test]
fn radius_und_schenkel_gehoeren_zum_selben_stab() {
    let mut m = neu();
    let f = form(71);
    m.setzen(Block::gebogen(1, vec![f.clone()]).unwrap())
        .unwrap();
    assert_eq!(m.anzahl(), 1);
    assert_eq!(m.biegestab(71).unwrap().punkte, f.punkte);
    assert!(m.stab(71).is_none());
    let size = [201; 2];
    let d = 0.2 * (1. - 0.5f64.sqrt());
    for punkt in [[-0.8, 0., 0.], [-d, 0., d], [0., 0., 0.8]] {
        let cam = m.kamera(blick(punkt, 0.2), size);
        let t = m.auswahl(&cam, size, [100; 2], None).unwrap();
        assert_eq!(t.id, 71);
        assert!(!t.schematisch);
        assert!((t.punkt[1] + 0.02).abs() < 0.0001);
    }
    let cam = m.kamera(blick([0.; 3], 0.2), size);
    assert!(m.auswahl(&cam, size, [100; 2], None).is_none());
}
#[test]
fn geschlossener_buegel_und_raeumlicher_haken() {
    let mut m = neu();
    let mut f = form(12);
    f.punkte.extend([[-1., 0., 1.], [-1., 0., 0.]]);
    let mut h = form(13);
    h.punkte.push([0., 1., 1.]);
    m.setzen(Block::gebogen(2, vec![h, f]).unwrap()).unwrap();
    m.isolieren(Some(12)).unwrap();
    let size = [101; 2];
    for ziel in [
        [-1., 0., 0.5],
        [-0.5, 0., 1.],
        [0., 0., 0.5],
        [-0.5, 0., 0.],
    ] {
        let c = m.kamera(blick(ziel, 0.4), size);
        assert_eq!(m.auswahl(&c, size, [50; 2], None).unwrap().id, 12);
    }
    assert!(m.entfernen(2));
    assert!(m.biegestab(12).is_none());
}
#[test]
fn deckung_schnitt_isolation_und_ersatz() {
    let mut m = neu();
    m.setzen(Block::bauteile(3, vec![wand(91)]).unwrap())
        .unwrap();
    m.setzen(Block::gebogen(4, vec![form(42)]).unwrap())
        .unwrap();
    assert!(m
        .setzen(Block::gebogen(4, vec![form(91)]).unwrap())
        .is_err());
    assert_eq!(m.anzahl(), 2);
    m.kennfarben(true);
    let size = [101; 2];
    for spanne in [1., 12.] {
        let c = m.kamera(blick([-0.5, 0., 0.], spanne), size);
        for (schnitt, id) in [(None, 91), (Some((1, -0.05, true)), 42)] {
            let b = m.rendern(&c, size, schnitt, None).unwrap();
            assert_eq!(b.ids[5100], id);
            assert_eq!(b.farben[5100], [id as u8, 0, 0]);
            let t = m.auswahl(&c, size, [50; 2], schnitt).unwrap();
            assert_eq!(t.id, id);
            if id == 91 {
                assert!((t.punkt[1] + 0.1).abs() < 1e-5)
            }
        }
        m.isolieren(Some(42)).unwrap();
        assert_eq!(m.auswahl(&c, size, [50; 2], None).unwrap().id, 42);
        m.isolieren(None).unwrap();
    }
    m.setzen(Block::gebogen(3, vec![form(19)]).unwrap())
        .unwrap();
    assert!(m.bauteil(91).is_none());
    assert!(m.biegestab(19).is_some());
}
#[test]
fn ungueltige_geometrie_wird_abgelehnt() {
    let mut f = form(2);
    f.biegeradius = 1.1;
    assert!(Block::gebogen(1, vec![f]).is_err());
    let mut f = form(2);
    f.punkte.extend([[0., 0., 0.]]);
    assert!(Block::gebogen(1, vec![f]).is_err());
    let mut f = form(2);
    f.punkte.extend([[0., 1., 1.], [-1., 0., 0.]]);
    assert!(Block::gebogen(1, vec![f]).is_err());
    let mut f = form(2);
    f.punkte[2][0] = f64::NAN;
    assert!(Block::gebogen(1, vec![f]).is_err());
    let mut o = wand(5);
    o.dreiecke[0].0 = [[0.; 3]; 3];
    assert!(Block::bauteile(1, vec![o]).is_err());
    assert!(Block::bauteile(1, vec![wand(0)]).is_err());
}
