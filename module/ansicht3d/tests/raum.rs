//! Synthetische Referenzfälle für den gemeinsamen Renderer.
//! SPDX-License-Identifier: AGPL-3.0-only
use kionov_ansicht3d::{staebe::*, Blick};
fn stab(id: u32, z: f64) -> Stab {
    Stab {
        id,
        achse: [[-0.8, 0., z], [0.8, 0., z]],
        radius: 0.025,
        farbe: [10, 128, 45],
    }
}
fn beton() -> Block {
    let p: [_; 8] =
        std::array::from_fn(|i| std::array::from_fn(|j| if i & (1 << j) == 0 { -1. } else { 1. }));
    let mut dreiecke = Vec::new();
    for [a, b, c, d] in [
        [0, 1, 3, 2],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [0, 2, 6, 4],
        [1, 3, 7, 5],
    ] {
        for q in [[a, b, c], [c, d, a]] {
            dreiecke.push((q.map(|i| p[i]), [170; 3]))
        }
    }
    Block::bauteile(17, vec![Bauteil { id: 9, dreiecke }]).unwrap()
}
fn modell() -> Bestand {
    let mut m = Bestand::neu([-2.; 3], [2.; 3]).unwrap();
    m.setzen(beton()).unwrap();
    m.setzen(Block::neu(1, vec![stab(1, 0.)]).unwrap()).unwrap();
    m
}
fn kamera(m: &Bestand) -> kionov_ansicht3d::Camera {
    m.kamera(
        Blick {
            yaw: 0.,
            pitch: 0.,
            ziel: Some(([0.; 3], 2.52)),
            ..Default::default()
        },
        [101; 2],
    )
}
#[test]
fn durchsicht_kasten_und_einschluss() {
    let mut m = modell();
    let c = kamera(&m);
    let id = |m: &Bestand| m.auswahl(&c, [101; 2], [50; 2], None).map(|p| p.id);
    assert_eq!(id(&m), Some(9));
    m.eingeschlossen(1, &[17]).unwrap();
    assert!(m.durchsicht(17, true));
    assert_eq!(id(&m), Some(1));
    let glas = m.rendern(&c, [101; 2], None, None).unwrap();
    assert_eq!(glas.ids[5050], 0);
    m.sichtbar(17, false);
    let ohne = m.rendern(&c, [101; 2], None, None).unwrap();
    assert_ne!(glas.farben, ohne.farben);
    assert_eq!(glas.ids, ohne.ids);
    m.sichtbar(17, true);
    m.durchsicht(17, false);
    m.schneiden(Some(Kasten::neu([-0.5; 3], [0.5; 3]).unwrap()));
    assert_eq!(id(&m), Some(1));
    assert!(m.auswahl(&c, [101; 2], [80, 50], None).is_none());
    assert!(m
        .auswahl(&c, [101; 2], [50; 2], Some((0, -0.1, false)))
        .is_none());
    m.schneiden(None);
    assert!(Kasten::neu([0.; 3], [1., 0., 1.]).is_err());
    m.isolieren(Some(1)).unwrap();
    assert_eq!(id(&m), Some(1));
    m.isolieren(None).unwrap();
    let o = Bauteil {
        id: 9,
        dreiecke: vec![([[-1., 1., -1.], [1., 1., -1.], [0., 1., 1.]], [128; 3])],
    };
    m.setzen(Block::bauteile(17, vec![o]).unwrap()).unwrap();
    assert_eq!(id(&m), Some(1), "Ersatz hebt den Einschluss auf");
}
#[test]
fn geometrische_grenzfaelle() {
    let mut m = modell();
    let mut kreuz = stab(2, 0.);
    kreuz.achse = [[0., -0.8, 0.], [0., 0.8, 0.]];
    m.setzen(Block::neu(2, vec![kreuz, stab(3, 0.95), stab(4, 1.3), stab(5, 0.06)]).unwrap())
        .unwrap();
    let r = m.pruefen(&[1, 2, 3, 4, 5, 1], 0., Some((9, 0.04))).unwrap();
    assert_eq!(r.kollisionen.len(), 1);
    assert!((r.kollisionen[0].abstand + 0.05).abs() < 1e-8);
    assert_eq!(r.deckung.len(), 2);
    assert!((r.deckung[0].abstand - 0.025).abs() < 1e-8);
    assert!(r.deckung[1].abstand < 0.);
    assert_eq!(m.pruefen(&[1, 5], 0.02, None).unwrap().kollisionen.len(), 1);
    assert!(m.pruefen(&[9], 0., None).is_err());
    assert!(m.pruefen(&[1], f64::NAN, None).is_err());
    m.sichtbar(17, false);
    m.markieren(&r);
    let c = kamera(&m);
    let b = m.rendern(&c, [101; 2], None, None).unwrap();
    let rot = b.farben[5100];
    assert!(rot[0] > rot[1]);
    m.markieren(&Pruefbericht::default());
    let glatt = m.rendern_glatt(&c, [101; 2], None, None).unwrap();
    assert_eq!(b.ids, glatt.ids);
    assert_ne!(glatt.farben, b.farben);
}
#[test]
fn alle_sechs_grenzen() {
    let k = Kasten::neu([-1.; 3], [1.; 3]).unwrap();
    for j in 0..3 {
        for s in [-1., 1.] {
            let mut p = [0.; 3];
            p[j] = s;
            assert!(k.schneidet(p, p));
            p[j] *= 1.01;
            assert!(!k.schneidet(p, p))
        }
    }
}
#[test]
fn laden_behaelt_gemeinsame_bloecke() {
    let mut m = modell();
    let mut l = Ladung::wechsel(&mut m, [1, 4, 4], |n| {
        assert_eq!(n, 4);
        Block::neu(n, vec![stab(4, 0.2)])
    });
    while !l.weiter(&mut m, 1).unwrap() {
        std::thread::yield_now()
    }
    assert!(m.stab(1).is_some() && m.stab(4).is_some() && m.bauteil(9).is_none());
    let mut l = Ladung::wechsel(&mut m, [3], |_| Ok(beton()));
    loop {
        match l.weiter(&mut m, 1) {
            Err(_) => break,
            Ok(false) => std::thread::yield_now(),
            _ => panic!("Nummer ungeprüft"),
        }
    }
}
