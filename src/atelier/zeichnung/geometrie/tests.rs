use super::*;
use crate::atelier::{ausbau::Ausbau, kamerabild, Anschlag, Aufbau, Dachfenster, Ebene, Oeffnung};

fn entwurf() -> Modell {
    let mut m = Modell::neu();
    m.name = "Synthetische Zeichnung".into();
    m.ebenen[0].hoehe = Some(2.75);
    m.waende.push(Wand {
        id: "W".into(),
        a: [0., 0.],
        b: [6., 0.],
        oeffnungen: vec![
            Oeffnung {
                id: "T".into(),
                art: "Tür".into(),
                ab: 1.,
                breite: 1.,
                bruestung: Some(0.),
                hoehe: Some(2.25),
                anschlag: Some(Anschlag {
                    band_b: true,
                    umgekehrt: true,
                }),
                quelle: "Synthetischer Befund".into(),
                ..Default::default()
            },
            Oeffnung {
                id: "F".into(),
                art: "Fenster".into(),
                ab: 3.,
                breite: 1.5,
                bruestung: Some(0.75),
                hoehe: Some(1.5),
                ..Default::default()
            },
        ],
        ..Default::default()
    });
    m
}

fn setze(m: &Modell, ziel: Ziel, v: f64) -> Modell {
    ziel.vorschau(m, Wert::Zahl(v)).unwrap().unwrap()
}

#[test]
fn einzelne_kante_erhaelt_gegenkante_anschlag_und_beleg() {
    let m = entwurf();
    let alt = &m.waende[0].oeffnungen[0];
    let x = setze(&m, Ziel::Oeffnung(0, 0, Kante::Anfang), 0.875);
    let u = setze(&x, Ziel::Oeffnung(0, 0, Kante::Unterkante), 0.125);
    let t = &u.waende[0].oeffnungen[0];
    assert_eq!(t.ab + t.breite, 2.);
    assert_eq!(t.bruestung.unwrap() + t.hoehe.unwrap(), 2.25);
    assert_eq!(t.anschlag, alt.anschlag);
    assert_eq!(t.quelle, alt.quelle);
    assert_eq!(u.waende[0].oeffnungen[1], m.waende[0].oeffnungen[1]);
    assert_ne!(kamerabild::stand(&m), kamerabild::stand(&u));
    assert!(Ziel::Oeffnung(0, 0, Kante::Ende)
        .vorschau(&u, Wert::Zahl(3.125))
        .is_err());
    assert!(Ziel::Oeffnung(0, 1, Kante::Sturz)
        .vorschau(&u, Wert::Zahl(2.9))
        .is_err());
    assert!(Ziel::Oeffnung(0, 1, Kante::Breite)
        .vorschau(&u, Wert::Zahl(1.5))
        .unwrap()
        .is_none());
    let json = serde_json::to_string(&u).unwrap();
    let wieder: Modell = serde_json::from_str(&json).unwrap();
    wieder.pruefen().unwrap();
    assert_eq!(wieder, u);
    assert_eq!(wieder.hinweise.len(), 2);
    assert!(wieder.waende[0].dicke.is_none());
}

#[test]
fn gemeinsamer_knoten_erhaelt_spannweiten_und_schuetzt_nachbarn() {
    let mut m = entwurf();
    m.waende.push(Wand {
        id: "Querwand".into(),
        a: [0., 4.],
        b: [0., 0.],
        ..Default::default()
    });
    let ziel = Ziel::Ecke(0, false);
    let ort = Wert::Ort([-1., 0.]);
    let neu = ziel.vorschau(&m, ort).unwrap().unwrap();
    assert_eq!(neu.waende[0].a, neu.waende[1].b);
    assert_eq!(neu.waende[0].a, [-1., 0.]);
    for (a, b) in m.waende[0].oeffnungen.iter().zip(&neu.waende[0].oeffnungen) {
        assert_eq!(a.breite, b.breite);
        assert_eq!(a.anschlag, b.anschlag);
        assert_eq!(m.waende[0].punkt(a.ab), neu.waende[0].punkt(b.ab));
    }
    assert!(ziel.vorschau(&m, Wert::Ort([1.5, 0.])).is_err());
    assert!(Ziel::Laenge(0).vorschau(&m, Wert::Zahl(4.)).is_err());
    m.waende[1].fixiert = true;
    assert!(ziel.vorschau(&m, ort).is_err());
    assert_eq!(m.waende[0].a, [0., 0.]);
    m.waende[1].fixiert = false;
    m.waende.push(Wand {
        id: "T-Anschluss".into(),
        a: [2.5, 0.],
        b: [2.5, 4.],
        ..Default::default()
    });
    assert!(ziel.vorschau(&m, Wert::Ort([0., 0.25])).is_err());
    assert!(Ziel::Oeffnung(0, 0, Kante::Ende)
        .vorschau(&m, Wert::Zahl(2.75))
        .is_err());
}

#[test]
fn durchgang_gegenlaeufige_obere_wand_bleibt_geschuetzt() {
    let mut m = entwurf();
    m.ebenen.push(Ebene {
        name: "OG".into(),
        z: Some(3.),
        hoehe: Some(2.5),
        ..Default::default()
    });
    m.waende.push(Wand {
        id: "Oben".into(),
        ebene: 1,
        a: [6., 0.],
        b: [0., 0.],
        ..Default::default()
    });
    let t = &mut m.waende[0].oeffnungen[0];
    t.weiter_in = "Oben".into();
    t.bruestung = Some(1.5);
    let sturz = Ziel::Oeffnung(0, 0, Kante::Sturz);
    let neu = setze(&m, sturz, 4.);
    let f = neu.fortsetzungen().unwrap()[&1][0];
    assert_eq!((f.von, f.bis, f.hoehe), (4., 5., 1.));
    assert_eq!(neu.waende[0].oeffnungen[0].weiter_in, "Oben");
    assert!(sturz.vorschau(&m, Wert::Zahl(3.)).is_err());
    m.waende[1].fixiert = true;
    assert!(sturz.vorschau(&m, Wert::Zahl(4.)).is_err());
    assert!(Ziel::Fuss(1).vorschau(&m, Wert::Zahl(3.2)).is_err());
}

#[test]
fn first_aus_tatsaechlichem_lauf_und_abstand_zur_platte() {
    let mut m = entwurf();
    m.daecher.push(Dach {
        a: [-1., -1.],
        b: [7., 5.],
        art: "Sattel X".into(),
        traufe: 3.,
        prozent: 50.,
        dicke: Some(0.2),
        oeffnungen: vec![Dachfenster {
            a: [1., 0.5],
            b: [2., 1.5],
            ..Default::default()
        }],
        ..Default::default()
    });
    let neu = setze(&m, Ziel::First(0), 5.25);
    assert_eq!(neu.daecher[0].prozent, 75.);
    assert_eq!(neu.daecher[0].oeffnungen, m.daecher[0].oeffnungen);
    assert_eq!(neu.daecher[0].traufe, 3.);
    assert_eq!(
        Ziel::First(0).wert(&setze(&neu, Ziel::Traufe(0), 4.)),
        Some(Wert::Zahl(6.25))
    );
    assert!(Ziel::First(0).vorschau(&neu, Wert::Zahl(2.9)).is_err());
    m.ausbau = Some(Ausbau {
        ans_dach: vec!["W".into()],
        ..Default::default()
    });
    let w = &m.waende[0];
    assert!(m.dachbindung(w));
    assert!((m.wandabschluss(w, w.a).unwrap() - 3.3).abs() < 1e-8);
    let mut offen = m.clone();
    offen.daecher[0].dicke = None;
    assert!(offen.wandabschluss(w, w.a).is_none());
    assert!(Ziel::Traufe(0).vorschau(&m, Wert::Zahl(1.75)).is_err());
    m.waende[0].fixiert = true;
    assert!(Ziel::First(0).vorschau(&m, Wert::Zahl(4.75)).is_err());
    assert!(Ziel::Licht(0).vorschau(&m, Wert::Zahl(2.8)).is_err());
    m.waende[0].fixiert = false;
    m.ebenen.push(Ebene {
        name: "OG".into(),
        z: Some(3.1),
        aufbau: Some(Aufbau {
            roh: 0.2,
            aufbau: 0.1,
            quelle: "Synthetisch".into(),
            ..Default::default()
        }),
        ..Default::default()
    });
    assert!(Ziel::Fuss(1).vorschau(&m, Wert::Zahl(3.)).is_err());
    let neu = setze(&m, Ziel::Licht(0), 2.8);
    assert_eq!(neu.waende[0].hoehe, None);
    assert_eq!(neu.wandhoehe(&neu.waende[0]), Some(2.8));
}

#[test]
fn keine_annahme_bei_offener_unterkante_oder_relativem_massstab() {
    let mut m = entwurf();
    m.waende[0].oeffnungen[1].bruestung = None;
    let sturz = Ziel::Oeffnung(0, 1, Kante::Sturz);
    assert!(sturz.wert(&m).is_none());
    assert!(sturz.vorschau(&m, Wert::Zahl(2.)).is_err());
    let neu = setze(&m, Ziel::Oeffnung(0, 1, Kante::Breite), 1.25);
    assert!(neu.waende[0].oeffnungen[1].bruestung.is_none());
    assert_eq!(eingabe(" 125,75 cm ", "m"), Ok(1.2575));
    assert_eq!(eingabe("875mm", "m"), Ok(0.875));
    assert!(eingabe("1,2 m", "relativ").is_err());
    assert!(eingabe("NaN", "m").is_err());
    assert!(eingabe("", "m").is_err());
}
