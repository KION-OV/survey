//! Gemeinsame, vollständig synthetische Szene der Gesamtkoordination.
use kionov_ansicht3d::*;
use std::collections::BTreeSet;

fn quelle() -> Paket {
    serde_json::from_str(include_str!("Pruefszene.json")).unwrap()
}
fn treffer(p: &Paket, aus: &[&str], schnitt: Schnitt, x: f64, h: f64) -> Option<(Kennung, Punkt)> {
    let m = p
        .bauen(&aus.iter().map(|x| x.to_string()).collect())
        .unwrap();
    let z = m.szene();
    let blick = Blick {
        yaw: 0.,
        pitch: 0.,
        ..Default::default()
    };
    let c = egui::Context::default();
    let b = Bild::bauen(
        &c,
        &z,
        blick,
        Darstellung {
            size: [620, 345],
            ss: 1,
            wahl: None,
            glas: None,
            schnitt,
            gpu: false,
        },
        |_| {},
    );
    let pos = b
        .cam
        .screen(welt([650000. + x, 5150000., 440. + h], z.mitte))
        .to_vec2();
    let (id, _, ort) = treffer::Index::neu(&z).punkt(&z, &b, pos, schnitt, true);
    assert_eq!(b.hit(pos), id, "CPU-Tiefenpuffer und Strahl");
    m.kennung(id).cloned().zip(ort)
}
#[test]
fn gemeinsame_pruefszene() {
    let p = quelle();
    p.pruefen().unwrap();
    let (fenster, q) = treffer(&p, &[], None, 0.87, 1.52).unwrap();
    assert_eq!(fenster.layer, "BP.Variante-B");
    assert_eq!(fenster.bezuege.len(), 2);
    assert!((q[1] - 5150000.113).abs() < 1e-6);
    let (basis, r) = treffer(&p, &["BP.Variante-B"], None, 0.87, 1.52).unwrap();
    assert_eq!(basis.layer, "PLAN.Fenster");
    assert_eq!(basis.gruppe, fenster.gruppe);
    assert!((r[1] - q[1] - 0.012).abs() < 1e-6);
    let (seite, _) = treffer(&p, &[], None, 4.6, 1.5).unwrap();
    assert_eq!(seite.id, "F-22");
    let (wand, _) = treffer(&p, &[], None, 3.2, 1.5).unwrap();
    assert_eq!(wand.id, "W-07");
    let (zone, _) = treffer(&p, &["BP.Variante-B", "PLAN.Fenster"], None, 0.87, 1.52).unwrap();
    assert_eq!(zone.id, "Z-01");
    assert!(treffer(
        &p,
        &["BP.Variante-B", "PLAN.Fenster", "BP.Zone"],
        None,
        0.87,
        1.52
    )
    .is_none());
    let (sturz, _) = treffer(&p, &[], None, 0.89, 2.9).unwrap();
    assert_eq!(sturz.id, "ST-03");
    assert_eq!(sturz.bezuege.len(), 3);
    assert_eq!(
        treffer(&p, &[], Some((1, 5150000.12, true)), 0.87, 1.52)
            .unwrap()
            .0,
        basis
    );
    assert!(treffer(&p, &[], Some((0, 650002., false)), 4.6, 1.5).is_none());
    let mut neu = p.staende.clone();
    neu.get_mut("plan").unwrap().revision = "R18".into();
    assert!(p.abgleichen(&neu).is_err());
    let mut v = p.clone();
    v.objekte.push(v.objekte[0].clone());
    assert!(v.bauen(&BTreeSet::new()).is_err());
    let mut fehlt = p.clone();
    fehlt.staende.remove("bp");
    assert!(fehlt.pruefen().is_err());
    let mut falsch = p.clone();
    falsch.objekte[0].dreiecke[0].0[1][0] = f64::NAN;
    assert!(falsch.pruefen().is_err());
}
#[test]
fn cad_und_normalisierte_bauphysik_haben_dieselbe_lage() {
    let cad = Herkunft::PlanYAbwaerts;
    let original = [[1., 2., 3.], [4., 2., 3.], [1., 4., 3.]];
    let ziel = cad.dreieck(original);
    assert_eq!(ziel, [[1., -2., 3.], [1., -4., 3.], [4., -2., 3.]]);
    assert_eq!(ziel, Herkunft::ZOben.dreieck(ziel));
    let p = std::f32::consts::FRAC_PI_2;
    let a = Camera::quelle(&[], 0., p, 300, 300, cad);
    let b = Camera::new(&[], 0., p, 300, 300);
    let u = a.screen(V(1., 2., 0.));
    assert_eq!(u, b.screen(V(1., -2., 0.)));
    assert!(b.screen(V(1., 2., 0.)).y < b.screen(V(1., 0., 0.)).y);
    let q = a.schnitt(u, 2, 0., [0.; 3]).unwrap();
    assert!((q[1] - 2.).abs() < 1e-5);
}

#[test]
fn interaktive_fachansicht_misst_und_verwirft_alte_treffer() {
    use egui::{vec2, CentralPanel, Event, Frame, PointerButton, Pos2, RawInput, Rect};
    assert!(Paket::default().pruefen().is_err());
    let mut p = quelle();
    let m = p.bauen(&BTreeSet::new()).unwrap();
    let ctx = egui::Context::default();
    let mut v = Viewer::default();
    v.cpu = true;
    v.messen = true;
    v.blick.yaw = 0.;
    v.blick.pitch = 0.;
    let groesse = vec2(620., 346.);
    let z = m.szene();
    let kamera = v.blick.kamera(&z, [1240, 692]);
    let mut klicken = |x, h| {
        let stelle = welt([650000. + x, 5150000., 440. + h], z.mitte);
        let pos = (kamera.screen(stelle).to_vec2() * 0.5).to_pos2();
        let mut a = Aktion::default();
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
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, groesse)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        a = v.zeigen(ui, &m, groesse);
                    });
                },
            );
        }
        assert!(a.geklickt);
        a.treffer.expect("Treffer im Fenster")
    };
    let a = klicken(0.87, 1.52);
    let b = klicken(4.6, 1.5);
    assert_eq!(a.kennung.layer, "BP.Variante-B");
    assert_eq!(a.staende.len(), 2);
    assert_eq!(b.kennung.id, "F-22");
    let [dx, dy, dz, abstand] = v.messung().unwrap();
    assert!((dx - 3.73).abs() < 0.015 && (dy - 0.012).abs() < 1e-5 && (dz + 0.02).abs() < 0.015);
    assert!(
        (abstand
            - b.punkt_m
                .into_iter()
                .zip(a.punkt_m)
                .map(|(x, y)| (x - y).powi(2))
                .sum::<f64>()
                .sqrt())
        .abs()
            < 1e-8
    );
    assert_eq!(a.pruefen(&m, &v).unwrap(), &a.kennung);
    let mut scene = Ansicht::neu(p.clone(), &p.staende).unwrap();
    let quelle = a
        .kennung
        .bezuege
        .iter()
        .find(|q| q.stand == "plan")
        .unwrap();
    assert!(scene.objekte(quelle).count() >= 2);
    assert!(scene
        .filtern(BTreeSet::from(["BP.Variante-B".into()]))
        .unwrap());
    assert!(scene.objekte(quelle).all(|k| k.layer != "BP.Variante-B"));
    assert!(scene.filtern(BTreeSet::from(["Unbekannt".into()])).is_err());
    assert!(scene.aufloesen(&a, &p.staende).is_err());
    assert!(v.auf_gruppe(&m, &a.kennung.gruppe));
    assert!(a.pruefen(&m, &v).is_err());
    assert!(!v.auf_gruppe(&m, "kein Bauteil"));
    v.schnitt = Some((2, 441., false));
    p.staende.get_mut("plan").unwrap().revision = "R18".into();
    v.aktualisieren(&p.bauen(&BTreeSet::new()).unwrap());
    assert!(v.messung().is_none() && v.schnitt.is_none() && v.gruppe.is_none());
}

#[test]
fn startblick_zeigt_die_wand_auch_schraeg_und_mit_cad_y() {
    let (a, b) = (0.68_f64.sin(), 0.68_f64.cos());
    let p = |x: f64, z: f64| [650000. - a * x, 5150000. + b * x, z];
    let [u, v, w, q] = [p(0., 0.), p(3., 0.), p(3., 3.), p(0., 3.)];
    for quelle in [Herkunft::ZOben, Herkunft::PlanYAbwaerts] {
        let f = [
            (quelle.dreieck([u, v, w]), [0; 3], 1),
            (quelle.dreieck([u, w, q]), [0; 3], 1),
        ];
        let obj = vec![Kennung {
            id: "F".into(),
            gruppe: "B".into(),
            layer: "Wand".into(),
            titel: "Wand".into(),
            bezuege: vec![],
        }];
        let z = Szene {
            mitte: quelle.punkt(p(1.5, 1.5)),
            herkunft: quelle,
            mass: 4.25,
            rahmen: &[],
            flaechen: &f,
            linien: &[],
            marken: &[],
            obj: &obj,
            fachfarben: false,
            direktfarbe: false,
        };
        let mut blick = Blick::default();
        let sichtbar = |b: Blick| {
            let c = Camera::quelle(&[], b.yaw, b.pitch, 500, 500, quelle);
            c.right.dot(welt(quelle.punkt(v), quelle.punkt(u))).abs()
        };
        assert!(sichtbar(blick) < 1e-4);
        blick.startwinkel(&z);
        assert!(sichtbar(blick) > 2.8);
        assert!(blick.breitseite(&z, Some("B")));
        assert!((sichtbar(blick) - 3.).abs() < 1e-5);
        let gesetzt = blick;
        blick.startwinkel(&z);
        assert_eq!(blick, gesetzt);
        assert!(!blick.breitseite(&z, Some("unbekannt")));
        assert_eq!(blick, gesetzt);
    }
}
