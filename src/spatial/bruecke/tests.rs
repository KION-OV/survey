use super::*;
use crate::atelier::{
    abgleich::Marke,
    messbuch::{Beleg, Methode, Werte},
};

fn geprueft() -> Modell {
    let mut m = messbuch::tests::wand();
    m.name = "Synthetische Messung".into();
    let ziele = [
        Ziel::Wand("W".into()),
        Ziel::Dicke("W".into()),
        Ziel::Lage("W".into()),
        Ziel::Oeffnung("W".into(), "F".into()),
    ];
    // Explizite Testablesungen. Keine Übernahme der Modellwerte als Messung.
    let reihen = [
        vec![4., 3.],
        vec![0.2],
        vec![1., 1.9, 0., 5., 1.9, 0.],
        vec![1., 0.85, 1.4, 1.3],
    ];
    for (n, (z, reihe)) in ziele.iter().zip(reihen).enumerate() {
        let b = Beleg {
            methode: Methode::Instrument,
            quelle: format!("Messung {n}"),
            kontrolle: format!("Kontrolle {n}"),
            grenze_mm: Some(10.),
            genauigkeit_mm: Some(1.),
            kontrollgenauigkeit_mm: Some(1.),
            ..Default::default()
        };
        let mut einzel = vec![];
        if n == 3 {
            einzel = vec![
                None,
                Some(Beleg {
                    quelle: "Band".into(),
                    kontrolle: "Sohlbank".into(),
                    methode: Methode::Feld,
                    ..b.clone()
                }),
                None,
                None,
            ];
        }
        let werte = reihe
            .into_iter()
            .map(|x| Werte {
                messung: Some(x),
                kontrolle: Some(x + 0.001),
            })
            .collect();
        m = messbuch::entwurf_einzeln(&m, z, b, einzel, werte, &vec![false; z.namen().len()])
            .unwrap();
    }
    m
}
fn bezug() -> Bezug {
    Bezug {
        beleg: "Synthetischer Netzbezug".into(),
        geschoss: "EG".into(),
        passpunkte: None,
    }
}
#[test]
fn messbuch_bis_ausgabe_und_geaenderte_quelle() {
    let m = geprueft();
    let p = Plan::beispiel();
    let s = Survey::default();
    let datei = std::env::temp_dir().join(format!("{}-synthetisch.survey.json", m.id));
    let mut stand = entwurf::Stand::default();
    stand.fach.sichten(std::iter::empty());
    stand.modell = Some(m.clone());
    entwurf::speichern(&datei, &m.plan(), &stand).unwrap();
    let erneut = aufmass(&datei, "W").unwrap();
    let v = s.zeichnen(&p, &datei, &erneut, "W", &bezug()).unwrap();
    assert_eq!(v.lage, [1., 1.9, 0., 0., 4., 3., 0.2]);
    let mut s = v.ergebnis;
    assert!(!s.items[0].accepted && !s.items[0].checked && !s.items[0].holes[0].confirmed);
    assert!(s.package(&p, true).is_err());
    let i = &mut s.items[0];
    review::turn(i);
    assert!(i.proof.reversed && i.holes[0].control.from_end);
    assert!((i.holes[0].rect[0] - 1.6).abs() < 1e-8);
    assert!((i.geom[1] - 2.1).abs() < 1e-8);
    i.holes[0].confirmed = true;
    i.checked = true;
    i.accepted = true;
    let neu: Survey = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    let paket = neu.package(&p, true).unwrap();
    let original = protokoll(&neu.items[0]);
    use crate::sprache::Sprache;
    for sprache in [Sprache::En, Sprache::It] {
        sprache.aktivieren();
        let anzeige = protokoll_fuer(&neu.items[0], sprache);
        // Quellennamen bleiben auch in der übersetzten Vorschau die des Messbuchs.
        for quelle in ["Messung 0", "Kontrolle 0", "Band"] {
            assert!(anzeige.contains(quelle));
        }
        assert_eq!(protokoll(&neu.items[0]), original);
        assert_eq!(neu.package(&p, true).unwrap(), paket);
    }
    Sprache::De.aktivieren();

    assert!(!paket.to_string().contains("synthetisch.survey.json"));
    assert_eq!(
        paket["items"][0]["source"]["quality"]["zeichnung"]["reihen"][3]["einzel"][1]["quelle"],
        "Band"
    );
    let mut falsch = neu.clone();
    falsch.items[0].holes[0].rect[1] += 0.0001;
    assert!(falsch.package(&p, true).unwrap_err().contains("Messbuch"));
    std::fs::remove_file(&datei).unwrap();
    assert!(neu.package(&p, true).is_err());
    let mut anders = stand.clone();
    anders.modell.as_mut().unwrap().name = "Neue Revision".into();
    entwurf::speichern(&datei, &m.plan(), &anders).unwrap();
    assert!(neu.package(&p, true).unwrap_err().contains("anderen Stand"));
    let v = neu
        .zeichnen(&p, &datei, anders.modell.as_ref().unwrap(), "W", &bezug())
        .unwrap();
    assert_eq!(v.ergebnis.items.len(), 1);
    assert_eq!(v.ergebnis.items[0].id, neu.items[0].id);
    assert!(!v.ergebnis.items[0].accepted);
    std::fs::remove_file(&datei).unwrap();
}
#[test]
fn lagekontrolle_dreht_und_prueft_unabhaengig() {
    let m = geprueft();
    let marken = [[0., 0., 0.], [8., 0., 0.], [0., 6., 0.], [3., 5., 2.]];
    let mut eingabe = Eingabe {
        geschosse: ["EG".into(), "EG".into()],
        punkte: marken
            .into_iter()
            .enumerate()
            .map(|(i, [x, y, z])| Marke {
                links: [10. - y, 20. + x, 3. + z],
                rechts: [x, y, z],
                kennung: format!("P{i}"),
                beleg: format!("Stand {i}"),
                kontrolle: i == 3,
            })
            .collect(),
        hoehen: [3., 0.],
        hoehenbeleg: "Höhe".into(),
        strecke: None,
        grenze_m: 0.01,
        radius_m: 1.,
    };
    let messen = |e: &Eingabe| {
        messobjekt(
            &m,
            "W",
            &Bezug {
                passpunkte: Some(e.clone()),
                ..bezug()
            },
        )
    };
    let (_, i) = messen(&eingabe).unwrap();
    assert!((i.geom[0] - 8.1).abs() < 1e-8 && (i.geom[1] - 21.).abs() < 1e-8);
    assert!((i.geom[3] - 90.).abs() < 1e-8 && i.geom[2] == 3.);
    eingabe.punkte[3].links[1] += 0.02;
    assert!(messen(&eingabe).is_err());
    let mut defekt = m.clone();
    defekt.waende[0].oeffnungen[0].bruestung = None;
    assert!(messobjekt(&defekt, "W", &bezug()).is_err());
}
#[test]
fn messlauf_zu_geometrie_und_selektive_ruecknahme() {
    let m = Modell::neu();
    let mut s = Survey {
        level: "EG".into(),
        origin: "Synthetisch".into(),
        area: "Test".into(),
        witness: "Aufnahme".into(),
        consent: true,
        limit: 0.01,
        form: nachtrag::Form::aus_zeichnung(
            [1., 2., 0., 5., 2., 3.],
            [1., 2., 0., 5., 2., 0.],
            "M",
            "K",
        ),
        ..Default::default()
    };
    s.direct(s.form.detection(&s).unwrap()).unwrap();
    let i = &mut s.items[0];
    i.geom[6] = 0.2;
    i.proof.depth_ref = "Messschieber".into();
    i.holes.push(Hole {
        id: "Testfenster".into(),
        kind: "Fenster".into(),
        confirmed: true,
        rect: [1., 0.83, 1.2, 1.4],
        ..Default::default()
    });
    let mut a = Auswahl {
        objekt: i.id.clone(),
        geschoss: "EG".into(),
        bezug: "Höhenmarke und Netz".into(),
        bestaetigt: true,
        ..Default::default()
    };
    a.oeffnungen.insert("Testfenster".into(), String::new());
    let v = s.in_zeichnung(&m, &a).unwrap();
    let mut neu = v.modell;
    assert_eq!(neu.waende[0].a, [1., 2.1]);
    assert_eq!(neu.waende[0].oeffnungen[0].bruestung, Some(0.83));
    let (b, p) = s.messwerte(&neu, &Ziel::Lage(v.ziel.clone())).unwrap();
    assert_eq!(b.methode, Methode::Feld);
    assert_eq!(p[1].messung, Some(2.));
    let (b, p) = s
        .messwerte(
            &neu,
            &Ziel::Oeffnung(v.ziel.clone(), neu.waende[0].oeffnungen[0].id.clone()),
        )
        .unwrap();
    assert_eq!(b.methode, Methode::Rekonstruktion);
    assert_eq!(p[1].messung, Some(0.83));
    assert_eq!(p[1].kontrolle, None);
    assert!(s.in_zeichnung(&neu, &a).is_err());
    a.ziel = v.ziel;
    a.oeffnungen
        .insert("Testfenster".into(), neu.waende[0].oeffnungen[0].id.clone());
    s.items[0].holes[0].rect[1] = 0.91;
    let u = s.in_zeichnung(&neu, &a).unwrap().modell;
    assert_eq!(u.waende.len(), 1);
    assert_eq!(u.waende[0].oeffnungen[0].bruestung, Some(0.91));
    assert!(zurueck(&u, 0).is_err());
    let wieder: Modell = serde_json::from_slice(&serde_json::to_vec(&u).unwrap()).unwrap();
    assert_eq!(zurueck(&wieder, 1).unwrap().waende, neu.waende);
    let mut manuell = neu.clone();
    manuell.waende[0].fixiert = true;
    assert!(zurueck(&manuell, 0).is_err());
    neu.name = "Bleibt".into();
    let leer = zurueck(&neu, 0).unwrap();
    assert!(leer.waende.is_empty());
    assert_eq!(leer.name, "Bleibt");
}

#[test]
fn bildmasse_und_aufmass_bleiben_getrennt() {
    use crate::atelier::{
        bildbezug::{Bildbezug, Fassade, Passpunkt},
        messbuch::{bildmass::Bildmass, Status},
    };
    let mut m = geprueft();
    let z = Ziel::Oeffnung("W".into(), "F".into());
    let mut blatt = Bildbezug {
        bild: 1,
        ebene: 0,
        fassade: None,
        punkte: Vec::new(),
    };
    for [u, v] in [
        [0.10, 0.10],
        [0.90, 0.10],
        [0.90, 0.90],
        [0.10, 0.90],
        [0.35, 0.55],
    ] {
        let kontrolle = u == 0.35;
        blatt.punkte.push(Passpunkt {
            uv: [u, v],
            xy: [u * 8., 4. * v + if kontrolle { 0.002 } else { 0. }],
            kontrolle,
        });
    }
    m.quellen
        .push(format!("Grundriss.png · SHA256 {}", "a".repeat(64)));
    m.bildbezuege.push(blatt.clone());
    let ab = Bildmass::ablesen(&m, &blatt, z.clone(), 2, [[0.25, 0.5], [0.435, 0.501]]).unwrap();
    assert!(!ab.ausserhalb && (ab.wert - 1.48).abs() < 1e-8 && (ab.quer - 0.004).abs() < 1e-8);
    assert!((ab.kontrolle.unwrap() - 0.002).abs() < 1e-8);
    assert!(Bildmass::ablesen(&m, &blatt, z.clone(), 1, ab.uv).is_err());
    assert!(
        Bildmass::ablesen(&m, &blatt, z.clone(), 2, [[0.07, 0.5], [0.21, 0.5]])
            .unwrap()
            .ausserhalb
    );
    ab.clone().eintragen(&mut m).unwrap();
    assert!(ab.clone().eintragen(&mut m).is_err());
    assert_eq!(
        Index::neu(&m).ergebnis(&z).unwrap().status[2],
        Status::Konflikt
    );
    assert_eq!(m.waende[0].oeffnungen[0].breite, 1.4);
    assert!(messobjekt(&m, "W", &bezug()).is_err());
    assert!(ab.zurueckstellen(&m, 0, " ").is_err());
    let m = ab.zurueckstellen(&m, 0, "Plan vor dem Umbau").unwrap();
    let m: Modell = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
    let (_, i) = messobjekt(&m, "W", &bezug()).unwrap();
    assert!(protokoll(&i).contains("Plan vor dem Umbau"));
    let neu = m.messbuch.bildmasse[0].zurueckstellen(&m, 0, "").unwrap();
    assert!(messobjekt(&neu, "W", &bezug()).is_err());
    let mut fassade = blatt;
    fassade.fassade = Some(Fassade {
        a: [5., 2.],
        b: [1., 2.],
        bezug: "W".into(),
        staffel: String::new(),
    });
    fassade.bild = 2;
    for p in &mut fassade.punkte {
        p.xy[1] -= 3.;
    }
    let mut m = m;
    m.bildbezuege.push(fassade.clone());
    m.quellen
        .push(format!("Rundgang.mp4 · SHA256 {} · 3.25 s", "b".repeat(64)));
    let uk = Bildmass::ablesen(&m, &fassade, z.clone(), 1, [[0.30, 0.75], [0.30, 0.5375]]).unwrap();
    assert!((uk.wert - 0.85).abs() < 1e-8);
    assert_eq!(uk.zeit.as_deref(), Some("3.25 s"));
    assert!(Bildmass::ablesen(&m, &fassade, Ziel::Dicke("W".into()), 0, uk.uv).is_err());
    uk.eintragen(&mut m).unwrap();
    assert!(messobjekt(&m, "W", &bezug()).is_ok());
    m.bildbezuege[1].punkte[0].xy[1] += 0.01;
    assert_eq!(
        Index::neu(&m).ergebnis(&z).unwrap().status[1],
        Status::Veraendert
    );
    assert!(messobjekt(&m, "W", &bezug()).is_err());
}
