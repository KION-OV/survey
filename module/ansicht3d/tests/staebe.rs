//! Kleine Referenzfälle mit bekannten Treffern, unabhängig von der Lastprobe.
//! SPDX-License-Identifier: AGPL-3.0-only
use kionov_ansicht3d::{staebe::*, Blick};
fn stab(id: u32, y: f64) -> Stab {
    Stab {
        id,
        achse: [[-1., y, 0.], [1., y, 0.]],
        radius: 0.02,
        farbe: [42, 154, 168],
    }
}
fn neu() -> Bestand {
    Bestand::neu([-2.; 3], [2.; 3]).unwrap()
}
fn frontal(spanne: f32) -> Blick {
    Blick {
        yaw: 0.,
        pitch: 0.,
        ziel: Some(([0.; 3], spanne)),
        ..Default::default()
    }
}
#[test]
fn nummern_und_blocktausch_sind_eindeutig() {
    let mut m = neu();
    let a = stab(1, 0.);
    let b = stab(2, 1.);
    assert!(Block::neu(1, vec![a, a]).is_err());
    assert!(Block::neu(1, vec![stab(0, 0.)]).is_err());
    assert!(Block::neu(1, vec![stab(3, f64::NAN)]).is_err());
    assert!(Block::neu(1, vec![Stab { radius: 0., ..a }]).is_err());
    m.setzen(Block::neu(1, vec![a]).unwrap()).unwrap();
    m.setzen(Block::neu(2, vec![b]).unwrap()).unwrap();
    assert!(m.setzen(Block::neu(1, vec![b]).unwrap()).is_err());
    assert!(m.setzen(Block::neu(1, vec![stab(7, 3.)]).unwrap()).is_err());
    assert_eq!(m.stab(1), Some(&a));
    m.setzen(Block::neu(1, vec![stab(4, -1.)]).unwrap())
        .unwrap();
    assert_eq!(m.stab(2), Some(&b));
    assert!(m.stab(1).is_none());
    assert_eq!(m.anzahl(), 2);
    assert!(m.entfernen(1));
    assert_eq!(m.anzahl(), 1);
}
#[test]
fn schnitt_filter_und_isolation_behalten_die_richtige_id() {
    let mut m = neu();
    m.setzen(Block::neu(1, vec![stab(1, 0.5), stab(2, -0.5)]).unwrap())
        .unwrap();
    let size = [101; 2];
    let pixel = [50; 2];
    for (spanne, fern) in [(12., true), (1., false)] {
        let c = m.kamera(frontal(spanne), size);
        let hit = m.auswahl(&c, size, pixel, None).unwrap();
        assert_eq!((hit.id, hit.schematisch), (2, fern));
        let y = if fern { -0.5 } else { -0.52 };
        assert!((hit.punkt[1] - y).abs() < 1e-5);
        let schnitt = Some((1, 0., true));
        assert_eq!(m.auswahl(&c, size, pixel, schnitt).unwrap().id, 1);
        assert_eq!(m.rendern(&c, size, schnitt, None).unwrap().ids[5100], 1);
        assert!(m.auswahl(&c, size, [101, 0], None).is_none());
        assert!(m.sichtbar(1, false));
        assert!(m.auswahl(&c, size, pixel, None).is_none());
        m.isolieren(Some(1)).unwrap();
        assert!(m.isolieren(Some(55)).is_err());
        assert_eq!(m.auswahl(&c, size, pixel, None).unwrap().id, 1);
        m.isolieren(None).unwrap();
        assert!(m.sichtbar(1, true));
    }
}
#[test]
fn naher_nachbar_verdeckt_keine_fremde_achse() {
    let mut m = neu();
    let mut nachbar = stab(2, -1.);
    for p in &mut nachbar.achse {
        p[2] = 0.1;
    }
    m.setzen(Block::neu(1, vec![stab(1, 0.), nachbar]).unwrap())
        .unwrap();
    let c = m.kamera(frontal(10.1), [101; 2]);
    assert_eq!(m.auswahl(&c, [101; 2], [50, 50], None).unwrap().id, 1);
    assert_eq!(m.auswahl(&c, [101; 2], [50, 49], None).unwrap().id, 2);
}
#[test]
fn laengsachse_zeigt_die_stirnflaeche() {
    let mut m = neu();
    let s = Stab {
        achse: [[0., -1., 0.], [0., 1., 0.]],
        ..stab(1, 0.)
    };
    m.setzen(Block::neu(1, vec![s]).unwrap()).unwrap();
    let c = m.kamera(frontal(0.1), [101; 2]);
    let t = m.auswahl(&c, [101; 2], [50; 2], None).unwrap();
    assert!((t.punkt[1] + 1.).abs() < 1e-5);
    assert_eq!(m.rendern(&c, [101; 2], None, None).unwrap().ids[5100], 1);
}
#[test]
fn blockweise_laden_und_fehler_melden() {
    let mut m = neu();
    let mut l =
        Ladung::starten([Block::neu(1, vec![stab(1, 0.)]), Err("Fehler".into())].into_iter());
    let start = std::time::Instant::now();
    loop {
        assert!(start.elapsed().as_secs() < 10);
        match l.weiter(&mut m, 1) {
            Ok(false) => std::thread::yield_now(),
            Ok(true) => panic!("Fehler verschluckt"),
            Err(e) => {
                assert_eq!(e, "Fehler");
                break;
            }
        }
    }
    assert_eq!(m.anzahl(), 1);
}

#[test]
fn egui_klick_nach_ersatz_und_filter() {
    use kionov_ansicht3d::egui::{self, Event, PointerButton, RawInput};
    let mut m = neu();
    let mut v = StabViewer::default();
    v.cpu = true;
    v.blick = frontal(1.);
    let ctx = egui::Context::default();
    let pos = egui::pos2(50.5, 50.5);
    let mut klick = |m: &Bestand| {
        let mut a = StabAktion::default();
        for taste in [None, Some(true), Some(false)] {
            let mut events = vec![Event::PointerMoved(pos)];
            if let Some(pressed) = taste {
                events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                });
            }
            let size = egui::vec2(101., 101.);
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            a = v.zeigen(ui, m, size).unwrap();
                        });
                },
            );
        }
        assert!(a.geklickt && !a.gpu);
        a.treffer.map(|t| t.id)
    };
    m.setzen(Block::neu(1, vec![stab(13, 0.)]).unwrap())
        .unwrap();
    assert_eq!(klick(&m), Some(13));
    m.setzen(Block::neu(1, vec![stab(99, 0.)]).unwrap())
        .unwrap();
    assert_eq!(klick(&m), Some(99));
    m.sichtbar(1, false);
    assert_eq!(klick(&m), None);
}
