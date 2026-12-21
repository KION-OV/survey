//! Ausschließlich synthetische Modellkoordinaten, keine Bild- oder Projektdateien.
use super::*;
use crate::atelier::messbuch::{self, Beleg, Methode, Werte, Ziel};

/// Links = R(90°) · rechts + (10, -2, 2). Die rechte Wand läuft
/// entgegengesetzt. Die getrennte Kontrolle weicht um 3 und 4 mm ab.
fn fall() -> (Modell, Modell, Eingabe) {
    let mut a = Modell::neu();
    a.id = "links".into();
    a.name = "Grundriss".into();
    a.ebenen[0].hoehe = Some(3.);
    a.waende.push(Wand {
        id: "W".into(),
        a: [0., 0.],
        b: [6., 0.],
        oeffnungen: vec![Oeffnung {
            id: "F".into(),
            art: "Fenster".into(),
            ab: 1.,
            breite: 1.2,
            bruestung: Some(0.8),
            quelle: "Skizze".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    let mut b = a.clone();
    b.id = "rechts".into();
    b.name = "Aufnahme".into();
    b.ebenen[0].z = Some(-1.996);
    b.waende[0].a = [2., 4.];
    b.waende[0].b = [2., 10.];
    b.waende[0].oeffnungen[0] = Oeffnung {
        id: "Q".into(),
        art: "Fenster".into(),
        ab: 3.6,
        breite: 1.4,
        bruestung: Some(0.9),
        hoehe: Some(1.2),
        quelle: "Bildfolge Q".into(),
        ..Default::default()
    };
    let mut punkte: Vec<_> = [[0., 0., 0.], [6., 0., 0.], [0., 4., 1.], [6., 4., 1.5]]
        .into_iter()
        .enumerate()
        .map(|(i, [x, y, z])| Marke {
            kennung: format!("P{i}"),
            beleg: format!("Protokoll {i}"),
            kontrolle: i == 3,
            links: [x, y, z],
            rechts: [y + 2., 10. - x, z - 2.],
        })
        .collect();
    punkte[3].rechts[0] += 0.003;
    punkte[3].rechts[2] += 0.004;
    let e = Eingabe {
        geschosse: ["EG".into(), "EG".into()],
        punkte,
        hoehen: [0., -2.],
        hoehenbeleg: "Höhenmarke am Treppenkern".into(),
        strecke: None,
        grenze_m: 0.01,
        radius_m: 0.25,
    };
    (a, b, e)
}

#[test]
fn kontrollpunkt_hat_keinen_einfluss_auf_drehung_massstab_oder_hoehe() {
    let (a, b, e) = fall();
    let p = berechnen(&a, &b, e.clone()).unwrap();
    assert!(p.sperre.is_none());
    assert!((p.einpassung.winkel.to_degrees() - 90.).abs() < 1e-8);
    assert!(p.einpassung.max_pass < 1e-9);
    assert!((p.einpassung.max_kontrolle - 0.005).abs() < 1e-9);
    assert_eq!(p.vergleich.paare.len(), 1);
    let merkmale = &p.merkmale[0];
    assert!(merkmale
        .iter()
        .any(|m| m.mass == Some(Mass::Breite) && m.konflikt));
    assert!(merkmale
        .iter()
        .any(|m| m.mass == Some(Mass::Hoehe) && m.werte == [None, Some(1.2)] && m.delta.is_none()));
    assert!(merkmale
        .iter()
        .any(|m| m.name == "Wanddicke" && m.werte == [None, None]));
    assert!((Mass::Bruestung.ziel(&p.vergleich.paare[0]).unwrap() - 0.904).abs() < 1e-9);

    let mut falsch = e.clone();
    falsch.punkte[3].rechts[2] += 0.1;
    let gesperrt = berechnen(&a, &b, falsch).unwrap();
    assert_eq!(gesperrt.einpassung.versatz, p.einpassung.versatz);
    assert_eq!(gesperrt.einpassung.winkel, p.einpassung.winkel);
    assert!(gesperrt
        .vorschlag(&a, &b, 0, Mass::Breite, "Skizze Q", true)
        .is_err());

    let mut relativ = b.clone();
    relativ.einheit = "relativ".into();
    let mut nachweis = e;
    for x in &mut nachweis.punkte {
        x.rechts = x.rechts.map(|v| v * 2.);
    }
    nachweis.hoehen[1] *= 2.;
    relativ.ebenen[0].z = Some(-3.992);
    relativ.ebenen[0].hoehe = Some(6.);
    relativ.waende[0].a = [4., 8.];
    relativ.waende[0].b = [4., 20.];
    let o = &mut relativ.waende[0].oeffnungen[0];
    o.ab = 7.2;
    o.breite = 2.8;
    o.hoehe = Some(2.4);
    o.bruestung = Some(1.8);
    assert!(berechnen(&a, &relativ, nachweis.clone()).is_err());
    nachweis.strecke = Some(Messstrecke {
        von: "P0".into(),
        bis: "P3".into(),
        laenge_m: 6.,
        beleg: "Bandmaß".into(),
    });
    assert!(berechnen(&a, &relativ, nachweis.clone()).is_err());
    nachweis.strecke.as_mut().unwrap().bis = "P1".into();
    let q = berechnen(&a, &relativ, nachweis).unwrap();
    assert_eq!(q.einpassung.faktoren, [1., 0.5]);
    assert!(q.sperre.is_none());
    assert_eq!(q.vergleich.paare[0].rechts.breite, 1.4);
    assert_eq!(relativ.waende[0].oeffnungen[0].breite, 2.8);
}

#[test]
fn spiegelung_wiederverwendung_und_mehrdeutige_fenster_bleiben_gesperrt() {
    let (a, mut b, e) = fall();
    let mut gespiegelt = e.clone();
    for p in &mut gespiegelt.punkte {
        p.rechts[0] *= -1.;
    }
    assert!(berechnen(&a, &b, gespiegelt).is_err());
    let mut gerade = e.clone();
    gerade.punkte[2].links = [3., 0., 1.];
    assert!(berechnen(&a, &b, gerade).is_err());
    let mut doppelt = e.clone();
    doppelt.punkte[3].rechts = e.punkte[0].rechts;
    assert!(berechnen(&a, &b, doppelt).is_err());
    let mut ohne = e.clone();
    ohne.punkte.pop();
    assert!(berechnen(&a, &b, ohne).is_err());
    let mut falsch = e.clone();
    falsch.punkte[3].beleg = "  PROTOKOLL  0 ".into();
    assert!(berechnen(&a, &b, falsch).is_err());
    let mut unklar = e.clone();
    unklar.hoehenbeleg.clear();
    assert!(berechnen(&a, &b, unklar).is_err());
    let mut zweite = b.waende[0].clone();
    zweite.id = "W2".into();
    zweite.oeffnungen[0].id = "Q2".into();
    zweite.a[0] += 0.08;
    zweite.b[0] += 0.08;
    b.waende.push(zweite);
    let p = berechnen(&a, &b, e).unwrap();
    assert!(p.vergleich.paare.is_empty());
    assert_eq!(p.vergleich.links[0].kandidaten, 2);
    assert!(p.vorschlag(&a, &b, 0, Mass::Hoehe, "Bild 4", true).is_err());
}

#[test]
fn einzelne_masse_mit_quelle_revision_und_selektiver_ruecknahme() {
    let (mut a, b, e) = fall();
    let vorher = a.clone();
    let original = b.clone();
    let p = berechnen(&a, &b, e.clone()).unwrap();
    assert!(p.vorschlag(&a, &b, 0, Mass::Hoehe, "", true).is_err());
    assert!(p
        .vorschlag(&a, &b, 0, Mass::Hoehe, "Bild 4", false)
        .is_err());
    let v = p.vorschlag(&a, &b, 0, Mass::Hoehe, "Bild 4", true).unwrap();
    assert_eq!(a, vorher);
    let mut anders = b.clone();
    anders.waende[0].oeffnungen[0].quelle = "Neuer Beleg".into();
    assert!(v.uebernehmen(&mut a, &anders).is_err());
    assert_eq!(a, vorher);
    p.vorschlag(&a, &b, 0, Mass::Hoehe, "Bild 4", true)
        .unwrap()
        .uebernehmen(&mut a, &b)
        .unwrap();
    assert!(!a.bezugspaare[0].aktuell(&a, &b));
    assert!(p
        .vorschlag(&a, &b, 0, Mass::Breite, "Bild 7", true)
        .is_err());
    let o = &a.waende[0].oeffnungen[0];
    assert_eq!(
        (o.ab, o.breite, o.hoehe, o.bruestung),
        (1., 1.2, Some(1.2), Some(0.8))
    );
    assert!(o.quelle.contains("Modellvorschlag") && o.quelle.ends_with("Skizze"));
    assert!(a.bezugspaare[0].beschreibung().contains("Bild 4"));
    assert_eq!(a.bezugspaare[0].revisionen()[1].len(), 64);
    assert!(a.messbuch.leer());
    let p = berechnen(&a, &b, e).unwrap();
    p.vorschlag(&a, &b, 0, Mass::Breite, "Bild 7", true)
        .unwrap()
        .uebernehmen(&mut a, &b)
        .unwrap();
    let mut geladen: Modell = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
    geladen.pruefen().unwrap();
    assert_eq!(a, geladen);
    ruecknahme(&geladen, &b, 0)
        .unwrap()
        .uebernehmen(&mut geladen, &b)
        .unwrap();
    let o = &geladen.waende[0].oeffnungen[0];
    assert_eq!((o.breite, o.hoehe), (1.4, None));
    assert!(o.quelle.contains("Breite") && !o.quelle.contains("Höhe"));
    assert!(ruecknahme(&geladen, &b, 0).is_err());
    let mut geaendert = geladen.clone();
    geaendert.waende[0].oeffnungen[0].breite = 1.3;
    geaendert.pruefen().unwrap();
    assert!(ruecknahme(&geaendert, &b, 1).is_err());
    geaendert.waende.clear();
    geaendert.pruefen().unwrap();
    ruecknahme(&geladen, &b, 1)
        .unwrap()
        .uebernehmen(&mut geladen, &b)
        .unwrap();
    assert_eq!(geladen.waende, vorher.waende);
    assert_eq!(b, original);
}

#[test]
fn quellenschutz_messbuch_fixierung_und_kollision() {
    let (mut a, mut b, e) = fall();
    let grund = berechnen(&a, &b, e.clone()).unwrap();
    let mut nur_bezug = a.clone();
    grund
        .merken(&a, &b)
        .unwrap()
        .uebernehmen(&mut nur_bezug, &b)
        .unwrap();
    assert_eq!(nur_bezug.waende, a.waende);
    assert!(nur_bezug.bezugspaare[0].aktuell(&nur_bezug, &b));
    assert!(grund.merken(&nur_bezug, &b).is_err());
    let pruefe = |a: &Modell, b: &Modell| {
        berechnen(a, b, e.clone())
            .unwrap()
            .vorschlag(a, b, 0, Mass::Breite, "Blatt Q", true)
    };
    let mut kopie = b.clone();
    kopie.id = a.id.clone();
    assert!(pruefe(&a, &kopie).is_err());
    let sha = "a".repeat(64);
    a.quellen.push(format!("Rundgang.mp4 · SHA256 {sha} · 1 s"));
    b.quellen
        .push(format!("Ausschnitt.mp4 · SHA256 {sha} · 3 s"));
    assert!(pruefe(&a, &b).is_err());
    b.quellen.clear();
    a.waende[0].fixiert = true;
    assert!(pruefe(&a, &b).is_err());
    a.waende[0].fixiert = false;
    let mut werte = vec![Werte::default(); 4];
    werte[2].messung = Some(1.2);
    let mit_beleg = messbuch::entwurf(
        &a,
        &Ziel::Oeffnung("W".into(), "F".into()),
        Beleg {
            methode: Methode::Feld,
            quelle: "Bandmaß".into(),
            ..Default::default()
        },
        werte,
        &[false; 4],
    )
    .unwrap();
    assert!(pruefe(&mit_beleg, &b).is_err());
    let p = berechnen(&mit_beleg, &b, e.clone()).unwrap();
    assert!(p
        .vorschlag(&mit_beleg, &b, 0, Mass::Hoehe, "Bild 4", true)
        .is_ok());
    a.waende[0].oeffnungen.push(Oeffnung {
        id: "Nachbar".into(),
        art: "Fenster".into(),
        ab: 2.25,
        breite: 0.4,
        ..Default::default()
    });
    assert!(pruefe(&a, &b).is_err());
    assert_eq!(a.waende[0].oeffnungen[0].breite, 1.2);
}
