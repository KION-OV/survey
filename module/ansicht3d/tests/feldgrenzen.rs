//! Die räumliche Vorprüfung darf keine Kollisionspaare an Gruppengrenzen verlieren.
//! SPDX-License-Identifier: AGPL-3.0-only
use kionov_ansicht3d::{staebe::*, Punkt};

fn s(id: u32, a: Punkt, b: Punkt) -> Stab {
    Stab {
        id,
        achse: [a, b],
        radius: 0.025,
        farbe: [40, 50, 80],
    }
}
fn paare(r: Pruefbericht) -> Vec<(u32, u32, f64)> {
    r.kollisionen
        .into_iter()
        .map(|b| (b.stab, b.gegenueber, b.abstand))
        .collect()
}

#[test]
fn ueberstaende_und_geschosse() {
    let mut m = Bestand::neu([-100.; 3], [100.; 3]).unwrap();
    let a = s(1, [-50., 0., 0.], [50., 0., 0.]);
    let b = s(2, [49., 0., -5.], [49., 0., 3.]);
    let c = s(3, [0., -1., 0.06], [0., 1., 0.06]);
    let d = s(4, [12., 0., 2.], [20., 0., 2.]);
    let e = s(5, [-30., 0., 0.], [-30., 0., 1.]);
    m.setzen(Block::neu(1, vec![a, b, c]).unwrap()).unwrap();
    m.setzen(Block::neu(2, vec![d, e]).unwrap()).unwrap();
    m.sichtbar(2, false);
    m.isolieren(Some(4)).unwrap();
    let gruppen = [vec![3, 4], vec![2], vec![], vec![5], vec![1]];
    let r = m.pruefen_felder(&gruppen, 0.).unwrap();
    assert_eq!(
        r.kollisionen
            .iter()
            .map(|p| (p.stab, p.gegenueber))
            .collect::<Vec<_>>(),
        [(1, 2), (1, 5)]
    );
    let r = m.pruefen_felder(&gruppen, 0.02).unwrap();
    assert_eq!(r.kollisionen.len(), 3);
    assert_eq!(
        paare(r),
        paare(m.pruefen(&[1, 2, 3, 4, 5], 0.02, None).unwrap())
    );
    assert!(m.pruefen_felder(&[vec![1, 2], vec![1]], 0.).is_err());
    assert!(m.pruefen_felder(&[vec![999]], 0.).is_err());
    assert!(m.pruefen_felder(&[], f64::NAN).is_err());
    assert!(m.pruefen_felder(&[], 0.).unwrap().kollisionen.is_empty());
}
#[test]
fn gebogener_stab_gibt_pro_paar_nur_einen_befund() {
    let mut m = Bestand::neu([-3.; 3], [3.; 3]).unwrap();
    let u = Biegestab {
        id: 7,
        punkte: vec![[-1., 0., 1.], [-1., 0., 0.], [1., 0., 0.], [1., 0., 1.]],
        radius: 0.02,
        biegeradius: 0.2,
        farbe: [1, 2, 3],
    };
    m.setzen(Block::gebogen(1, vec![u]).unwrap()).unwrap();
    let p = 0.2 * (1. - 0.5f64.sqrt());
    m.setzen(
        Block::neu(
            2,
            vec![
                s(1, [-2., 0., 0.5], [2., 0., 0.5]),
                s(3, [1. - p, -1., p], [1. - p, 1., p]),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let a = m.pruefen_felder(&[vec![7], vec![1, 3]], 0.).unwrap();
    assert_eq!(a.kollisionen.len(), 2);
    assert_eq!(paare(a), paare(m.pruefen(&[1, 3, 7], 0., None).unwrap()));
}
#[test]
fn aufteilung_und_reihenfolge_aendern_keine_paare() {
    let mut m = Bestand::neu([-10.; 3], [10.; 3]).unwrap();
    let mut zufall = 17u32;
    let mut punkt = || {
        std::array::from_fn(|_| {
            zufall = zufall.wrapping_mul(1664525).wrapping_add(1013904223);
            f64::from(zufall) / f64::from(u32::MAX) * 2. - 1.
        })
    };
    let ids: Vec<u32> = (1..=230).collect();
    m.setzen(Block::neu(4, ids.iter().map(|&id| s(id, punkt(), punkt())).collect()).unwrap())
        .unwrap();
    let refwerte = paare(m.pruefen(&ids, 0.01, None).unwrap());
    assert!(refwerte.len() > 100);
    for zahl in [1, 2, 13, 31] {
        let mut gruppen = vec![vec![]; zahl];
        for &id in ids.iter().rev() {
            gruppen[id as usize % zahl].push(id)
        }
        let ergebnis = paare(m.pruefen_felder(&gruppen, 0.01).unwrap());
        assert_eq!(refwerte.len(), ergebnis.len());
        for (a, b) in refwerte.iter().zip(ergebnis) {
            assert_eq!((a.0, a.1), (b.0, b.1));
            assert!((a.2 - b.2).abs() < 1e-10);
        }
    }
}
