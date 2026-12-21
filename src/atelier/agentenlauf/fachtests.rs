//! Nur synthetische Strukturen. Keine Medien, Anmeldung oder Modellverbindung.
use super::*;
use kontrolle::{Art, Mass, Pruefung};
use messbuch::{Beleg, Methode, Werte, Ziel};

fn haus() -> Modell {
    let mut m = Modell::neu();
    m.ebenen[0].hoehe = Some(3.);
    m.waende.push(Wand {
        id: "Nord".into(),
        a: [0., 0.],
        b: [6., 0.],
        quelle: "Synthetische Zeichnung".into(),
        oeffnungen: vec![Oeffnung {
            id: "Fenster-A".into(),
            art: "Fenster".into(),
            ab: 1.,
            breite: 1.2,
            hoehe: Some(1.4),
            quelle: "Bild #1".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    m.quellen
        .push(format!("Test.png · SHA256 {}", "a".repeat(64)));
    m
}

#[test]
fn messdaten_bleiben_lokal_auch_bei_vollmodell_und_fehlerbezug() {
    let mut m = haus();
    m = messbuch::entwurf(
        &m,
        &Ziel::Dicke("Nord".into()),
        Beleg {
            methode: Methode::Feld,
            quelle: "PrivaterFeldzettel".into(),
            kontrolle: "SeparateKontrolle".into(),
            genauigkeit_mm: Some(1.),
            kontrollgenauigkeit_mm: Some(1.),
            grenze_mm: Some(8.),
            ..Default::default()
        },
        vec![Werte {
            messung: Some(0.23),
            kontrolle: Some(0.231),
        }],
        &[true],
    )
    .unwrap();
    let vorlage = json!({"modell":haus()});
    // Die geprüfte Dicke und der räumliche Bezug dürfen nicht entfallen.
    assert!(anwenden(&vorlage, &m, &[], "Test").is_err());
    let umbau =
        json!({"umbau":{"aendern":[{"ids":["Nord"],"wert":{"b":[6.1,0.]},"beleg":"Probe"}]}});
    assert!(anwenden(&umbau, &m, &[], "Test").is_err());
    let mut daten = json!(m);
    daten["messbuch"] = json!({"unbekannt":true});
    daten["messimporte"] = Value::Null;
    daten["bezugspaare"] = json!(["fremd"]);
    daten["waende"][0]["quelle"] = json!("Zusatz");
    daten["waende"][0]["oeffnungen"][0]["quelle"] = json!("Bild #12");
    let neu = anwenden(&json!({"modell":daten}), &m, &[], "Test")
        .unwrap()
        .unwrap();
    assert_eq!(neu.messbuch, m.messbuch);
    assert!(neu.waende[0].quelle.starts_with("Synthetische Zeichnung"));
    assert_eq!(neu.waende[0].oeffnungen[0].quelle, "Bild #1 · Bild #12");
    assert!(Pruefung::neu(&m, &neu)
        .befunde
        .iter()
        .any(|b| b.id == "Fenster-A" && b.grund.contains("#12")));
    // Für den reinen Kopier- und Filtertest genügen lokale Kennzeichnungen.
    let mut paar = abgleich::Bezugspaar::default();
    paar.eingabe.hoehenbeleg = "PrivaterBezug".into();
    m.bezugspaare.push(paar);
    m.messimporte.push(
        serde_json::from_value(json!({
            "objekt":"PrivaterImport","lauf":"1".repeat(64),"stand":"2".repeat(64),"wand":"Nord",
            "oeffnungen":{},"bezug":"lokal","stand_zeichnung":"3".repeat(64)
        }))
        .unwrap(),
    );
    let stand = schutz::uebertragung(&m);
    let mut user = json!({"stand":stand,"zu_korrigieren":[{"vorschlag":{"modell":m}}]});
    schutz::ohne_messdaten(&mut user);
    let text = user.to_string();
    for feld in [
        "messbuch",
        "messimporte",
        "bezugspaare",
        "PrivaterFeldzettel",
        "PrivaterBezug",
        "PrivaterImport",
    ] {
        assert!(!text.contains(feld), "{feld}");
    }
    let erhalten = schutz::vollmodell(&user["stand"], &m).unwrap();
    assert_eq!(erhalten, m);
}

#[test]
fn nur_echte_achsueberdeckung_und_vertauschte_station_beanstanden() {
    let m = haus();
    let mut v = m.clone();
    let mut zweite = Wand {
        id: "Zweite".into(),
        a: [7., 0.],
        b: [3., 0.],
        ..Default::default()
    };
    v.waende.push(zweite.clone());
    let pruefe = |v: &Modell| {
        Pruefung::neu(&m, v)
            .befunde
            .into_iter()
            .filter(|b| b.art == Art::Widerspruch)
            .map(|b| b.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(pruefe(&v), vec!["Zweite"]);
    zweite.b = [6., 0.];
    v.waende[1] = zweite;
    assert!(
        pruefe(&v).is_empty(),
        "Ein gemeinsames Ende ist keine Doppelwand"
    );
    v.ebenen.push(Ebene {
        name: "OG".into(),
        z: Some(3.),
        hoehe: Some(2.8),
        ..Default::default()
    });
    v.waende[1].b = [2., 0.];
    v.waende[1].ebene = 1;
    assert!(pruefe(&v).is_empty(), "Übereinanderliegende Geschosse");
    v.waende[0].drehen();
    assert!(pruefe(&v).is_empty(), "Station korrekt gespiegelt");
    v.waende[0].oeffnungen[0].ab = 1.;
    assert_eq!(pruefe(&v), vec!["Fenster-A"]);
}

#[test]
fn folgeauftrag_schuetzt_nachbarteile_und_darf_offene_masse_nicht_bestaetigen() {
    let m = haus();
    let mut v = m.clone();
    v.waende[0].oeffnungen[0].bruestung = Some(0.8);
    schutz::nur_ziel(&m, &v, "Fenster-A").unwrap();
    v.waende[0].dicke = Some(0.31);
    assert!(schutz::nur_ziel(&m, &v, "Fenster-A").is_err());
    assert!(schutz::nur_ziel(&m, &v, "Nord").is_err());
    let offen = Mass::Bruestung.offen_lassen(&m, &v, "Fenster-A").unwrap();
    assert_eq!(offen.waende[0].oeffnungen[0].bruestung, None);
    assert_eq!(offen.waende[0].dicke, Some(0.31));
    assert_eq!(offen.quellen, m.quellen);
    assert!(Mass::Oeffnungshoehe
        .offen_lassen(&m, &v, "Fenster-A")
        .is_err());
    let p = Pruefung::neu(&m, &offen);
    assert!(p.sperre.is_none());
    assert!(p
        .befunde
        .iter()
        .any(|b| b.id == "Nord" && b.grund.contains("Dicke")));
    let mut fix = m.clone();
    fix.waende[0].fixiert = true;
    let mut anders = fix.clone();
    anders.ebenen[0].hoehe = Some(3.2);
    assert!(Pruefung::neu(&fix, &anders).sperre.is_some());
}
