//! Zusammenhängende Bedienwege mit synthetischen Modellen. Die Zeigerziele
//! stammen aus dem letzten Zeichenlauf und nicht aus festen Pixelkoordinaten.
use super::{tests::test_frame, *};
use crate::atelier::{
    messbuch,
    zeichnung::{Sicht, Werkzeug},
};

fn taste(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}
fn bild(c: &Context, a: &mut App, events: Vec<Event>) {
    test_frame(c, a, 1440., 900., events);
}
fn klick(c: &Context, a: &mut App, ziel: (&str, &str)) {
    let rect = c
        .data_mut(|d| d.get_temp::<Rect>(Id::new(ziel)))
        .unwrap_or_else(|| panic!("Bedienelement fehlt · {ziel:?}"));
    assert!(rect.is_positive(), "{ziel:?} außerhalb der Arbeitsfläche");
    let pos = rect.center();
    for pressed in [true, false] {
        bild(
            c,
            a,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    bild(c, a, vec![]);
}
fn aufmass(c: &Context) -> App {
    let mut m = messbuch::tests::wand();
    m.waende[0].oeffnungen[0].breite = 1.4000007;
    let mut app = App::neu(c, m.plan(), false, None);
    app.lade_modell(m);
    app
}
const STRG: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    alt: false,
    mac_cmd: false,
    shift: false,
};
const BEREICHSTASTE: Modifiers = Modifiers { alt: true, ..STRG };

#[test]
fn projektbaum_tabelle_messbuch_und_zurueck() {
    let c = Context::default();
    let mut a = aufmass(&c);
    bild(&c, &mut a, vec![]);
    bild(&c, &mut a, vec![taste(Key::T, BEREICHSTASTE)]);
    bild(&c, &mut a, vec![]);
    assert!(a.ordnung.tabelle);
    assert_eq!(a.platz.blatt.werkzeug, Werkzeug::Auswahl);
    klick(&c, &mut a, ("Tabelle", "W"));
    assert_eq!(a.aktuelle_wahl().as_deref(), Some("W"));
    klick(&c, &mut a, ("Baum", "Fenster  ·  1"));
    klick(&c, &mut a, ("Baum", "F  ·  W"));
    assert_eq!((a.platz.blatt.wand, a.platz.blatt.loch), (Some(0), Some(0)));
    bild(&c, &mut a, vec![taste(Key::ArrowLeft, Modifiers::ALT)]);
    assert_eq!(a.aktuelle_wahl().as_deref(), Some("W"));
    klick(&c, &mut a, ("Tabelle", "F"));
    bild(&c, &mut a, vec![taste(Key::ArrowDown, Modifiers::NONE)]);
    assert_eq!(a.aktuelle_wahl().as_deref(), Some("W"));
    bild(&c, &mut a, vec![taste(Key::ArrowUp, Modifiers::NONE)]);
    assert_eq!(a.aktuelle_wahl().as_deref(), Some("F"));
    klick(&c, &mut a, ("Prüfstand", "Belege"));
    assert_eq!(a.seite, Seite::Pruefung);
    assert_eq!(
        a.messplatz.gewaehlt(),
        Some(&messbuch::Ziel::Oeffnung("W".into(), "F".into()))
    );
    bild(&c, &mut a, vec![taste(Key::Num1, BEREICHSTASTE)]);
    assert_eq!(a.seite, Seite::Modell);
    bild(&c, &mut a, vec![taste(Key::D, BEREICHSTASTE)]);
    assert!(a.ordnung.detail);
    a.ordnung.drei = true;
    for (w, h) in [(1440., 900.), (1280., 720.), (980., 680.), (720., 620.)] {
        for _ in 0..2 {
            test_frame(&c, &mut a, w, h, vec![]);
        }
        assert_eq!(a.aktuelle_wahl().as_deref(), Some("F"));
    }
    assert!(!a.offen());
    assert!(a.historie.is_empty());
    a.weg(Seite::Projekt);
    a.anfordern(Aktion::Atelierhaus, &c);
    assert!(a.ordnung.drei && a.platz.blatt.sicht == Sicht::Grundriss);
    assert!(a.platz.panel == Panel::Eigenschaften);
    let mut w = a
        .stand
        .modell
        .as_ref()
        .unwrap()
        .waende
        .iter()
        .find(|w| w.id == "W12")
        .unwrap()
        .clone();
    let strecken = |w: &crate::atelier::Wand| {
        w.oeffnungen
            .iter()
            .find(|o| o.id == "F120")
            .unwrap()
            .masskette(w.laenge())
            .unwrap()
            .map(|x| (x * 1000.).round() as i32)
    };
    assert_eq!(strecken(&w), [1240, 1520, 11240]);
    w.drehen();
    assert_eq!(strecken(&w), [11240, 1520, 1240]);
    a.ordnung.drei = false;
    assert!(a.objekt_zeigen("F120"));
    for _ in 0..3 {
        bild(&c, &mut a, vec![]);
    }
    klick(&c, &mut a, ("Wanddetail", "F121"));
    assert_eq!(a.aktuelle_wahl().as_deref(), Some("F121"));
    assert!(!a.offen());
    a.anfordern(Aktion::Neu, &c);
    assert!(a.aktuelle_wahl().is_none());
    a.vorheriges_objekt();
    assert!(a.aktuelle_wahl().is_none());
}

#[test]
fn eigenschaft_fokus_escape_uebernehmen_und_ruecknahme() {
    let c = Context::default();
    let mut a = aufmass(&c);
    assert!(a.objekt_zeigen("F"));
    for _ in 0..3 {
        bild(&c, &mut a, vec![]);
    }
    klick(&c, &mut a, ("Zahlfeld", "Breite"));
    bild(&c, &mut a, vec![taste(Key::Enter, Modifiers::NONE)]);
    assert!(!a.offen(), "Bloßes Fokussieren rundet kein Bestandsmaß");
    let breite = |a: &App| a.stand.modell.as_ref().unwrap().waende[0].oeffnungen[0].breite;
    for key in [Key::Escape, Key::Enter] {
        klick(&c, &mut a, ("Zahlfeld", "Breite"));
        bild(
            &c,
            &mut a,
            vec![taste(Key::A, STRG), Event::Text("1,55".into())],
        );
        bild(&c, &mut a, vec![taste(key, Modifiers::NONE)]);
        if key == Key::Escape {
            assert!(
                a.platz.panel == Panel::Eigenschaften,
                "Esc verwirft zuerst die Eingabe"
            );
            assert_eq!(breite(&a), 1.4000007);
            assert!(!a.offen());
        }
    }
    assert_eq!(breite(&a), 1.55, "{:?}", a.hinweis);
    assert_eq!(a.historie.len(), 1);
    bild(&c, &mut a, vec![taste(Key::Z, STRG)]);
    assert_eq!(breite(&a), 1.4000007);
    bild(&c, &mut a, vec![taste(Key::Y, STRG)]);
    assert_eq!(breite(&a), 1.55);
    assert_eq!(a.aktuelle_wahl().as_deref(), Some("F"));
    bild(&c, &mut a, vec![taste(Key::N, STRG)]);
    assert!(a.bestaetigung.is_some());
    bild(&c, &mut a, vec![taste(Key::Escape, Modifiers::NONE)]);
    assert!(a.bestaetigung.is_none());
    assert_eq!(breite(&a), 1.55);

    let ordner =
        std::env::temp_dir().join(format!("{}-eingabe", a.stand.modell.as_ref().unwrap().id));
    std::fs::create_dir(&ordner).unwrap();
    let datei = ordner.join("Stand.survey.json");
    a.datei(Datei::Speichern, &datei, &c);
    assert!(!a.offen());
    for (text, erwartet) in [
        ("1,62", 1.62),
        ("1520 mm", 1.52),
        ("falsch", 1.52),
        ("12,5", 1.52),
    ] {
        bild(&c, &mut a, vec![]);
        klick(&c, &mut a, ("Zahlfeld", "Breite"));
        bild(
            &c,
            &mut a,
            vec![taste(Key::A, STRG), Event::Text(text.into())],
        );
        bild(&c, &mut a, vec![taste(Key::S, STRG)]);
        assert_eq!(breite(&a), erwartet, "{:?}", a.hinweis);
        assert_eq!(
            a.hinweis.as_ref().unwrap().1,
            matches!(text, "falsch" | "12,5")
        );
        let stand = entwurf::eigen(&datei).unwrap().unwrap().1;
        assert_eq!(
            stand.modell.unwrap().waende[0].oeffnungen[0].breite,
            erwartet
        );
    }
    bild(&c, &mut a, vec![]);
    klick(&c, &mut a, ("Zahlfeld", "Breite"));
    bild(
        &c,
        &mut a,
        vec![taste(Key::A, STRG), Event::Text("1,64".into())],
    );
    bild(&c, &mut a, vec![taste(Key::N, STRG)]);
    assert!(a.bestaetigung.is_some() && a.offen());
    assert_eq!(breite(&a), 1.64);
    std::fs::remove_dir_all(&ordner).unwrap();
}

#[test]
fn suchfolge_planbezug_und_mobiler_einstieg() {
    let c = Context::default();
    let mut a = App::neu(&c, Plan::beispiel(), true, None);
    let quelle = a.plan.bezug.clone();
    a.plan_3d();
    bild(&c, &mut a, vec![]);
    bild(&c, &mut a, vec![taste(Key::K, STRG)]);
    assert!(a.suche.offen);
    a.suche.wort = "UZ-04".into();
    bild(&c, &mut a, vec![taste(Key::ArrowDown, Modifiers::NONE)]);
    assert_eq!(a.suche.treffer, 1);
    bild(&c, &mut a, vec![taste(Key::ArrowUp, Modifiers::NONE)]);
    bild(&c, &mut a, vec![taste(Key::Enter, Modifiers::NONE)]);
    assert!(!a.suche.offen);
    assert_eq!(a.wahl.as_deref(), Some("UZ-04"));
    assert!(a.ansicht.raum);
    a.werkzeug(Werkzeug::Wand);
    assert_eq!(a.platz.blatt.werkzeug, Werkzeug::Auswahl);
    assert!(!a.offen() && a.plan.bezug == quelle);
    a.anfordern(Aktion::Neu, &c);
    a.weg(Seite::Start);
    test_frame(&c, &mut a, 720., 620., vec![]);
    let _ = c.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(720., 620.))),
            dropped_files: vec![DroppedFile {
                path: Some("synthetisch.kaufnahme".into()),
                ..Default::default()
            }],
            ..Default::default()
        },
        |c| a.zeichnen(c),
    );
    assert_eq!(a.seite, Seite::Arbeit);
    assert!(a.mobil.offen && a.mobil.datei_gewaehlt());
    assert!(!a.mobil.beschaeftigt() && !a.offen());
    bild(&c, &mut a, vec![taste(Key::Escape, Modifiers::NONE)]);
    assert!(!a.mobil.datei_gewaehlt() && !a.offen());
    assert_eq!(a.seite, Seite::Arbeit);
    a.mobil
        .vorbereiten("zweites-synthetisches-projekt.kaufnahme".into())
        .unwrap();
    a.anfordern(Aktion::Neu, &c);
    assert!(!a.mobil.datei_gewaehlt());
    assert_eq!(a.platz.blatt.sicht, Sicht::Grundriss);
}

#[test]
fn projektwechsel_lokale_auswahl_und_anordnung() {
    use crate::atelier::zeichnung::Bestandsteil;
    let c = Context::default();
    let (plan, s) = entwurf::atelierhaus().unwrap();
    let mut a = App::neu(&c, plan, false, None);
    a.startansicht(Some(s), Sicht::Grundriss, None, true);
    bild(&c, &mut a, vec![]);
    bild(&c, &mut a, vec![taste(Key::K, STRG)]);
    a.suche.wort = "Platte Balkon".to_owned();
    bild(&c, &mut a, vec![taste(Key::Enter, Modifiers::NONE)]);
    assert_eq!(a.platz.blatt.bestandsteil(), Some(Bestandsteil::Platte(0)));
    assert_eq!(a.platz.blatt.ebene, 1);
    a.weg(Seite::Pruefung);
    assert_eq!(a.messplatz.gewaehlt(), Some(&messbuch::Ziel::Platte(0)));
    a.weg(Seite::Modell);
    a.platz.blatt.ansicht(Sicht::Grundriss);
    a.platz.blatt.teilen = true;
    a.ordnung.tabelle = true;
    a.ordnung.frei = [true, true];
    a.ordnung.trennung_x = 0.62;
    a.ordnung.eigenschaften_links = true;
    a.anordnung_merken();
    a.ordnung = Default::default();
    a.anordnung_anwenden(&c);
    a.ordnung =
        serde_json::from_slice(&serde_json::to_vec(a.gemerkt.as_ref().unwrap()).unwrap()).unwrap();
    a.anordnung_anwenden(&c);
    bild(&c, &mut a, vec![]);
    assert_eq!(a.platz.blatt.bestandsteil(), Some(Bestandsteil::Platte(0)));
    assert!(!a.offen());
    let vorher = a.stand.clone();
    a.stand.modell.as_mut().unwrap().flaechen.clear();
    a.merke(vorher, "Platte entfernen");
    assert!(a.platz.blatt.bestandsteil().is_none());
    a.rueck(false);
    assert!(a.platz.blatt.bestandsteil().is_none());
    assert!(!a.offen());
}

#[test]
fn masse_am_zeiger_bleiben_entwurf_bis_zur_bestaetigung() {
    let c = Context::default();
    let m = crate::atelier::Modell::neu();
    let mut a = App::neu(&c, m.plan(), false, None);
    a.lade_modell(m);
    let key = |k| taste(k, Modifiers::NONE);
    let text = |s: &str| Event::Text(s.to_owned());
    let eingabe = |a: &mut App, ev| bild(&c, a, vec![ev]);
    bild(&c, &mut a, vec![]);
    eingabe(&mut a, key(Key::W));
    let mitte = c
        .data_mut(|d| d.get_temp::<Rect>(Id::new("Zeichenfeld")))
        .unwrap()
        .center();
    eingabe(&mut a, Event::PointerMoved(mitte));
    eingabe(&mut a, text("=3;450 cm"));
    eingabe(&mut a, key(Key::Enter));
    assert_eq!(a.platz.blatt.anker, Some([3., 4.5]));
    assert!(!a.offen());
    eingabe(&mut a, text("5<"));
    eingabe(&mut a, key(Key::Enter));
    assert!(!a.offen() && a.platz.blatt.mass_offen());
    eingabe(&mut a, taste(Key::N, STRG));
    assert!(a.hinweis.as_ref().is_some_and(|(_, err)| *err));
    assert_eq!(a.platz.blatt.anker, Some([3., 4.5]));
    eingabe(&mut a, key(Key::Escape));
    assert!(!a.platz.blatt.mass_offen());
    eingabe(&mut a, text("6"));
    bild(&c, &mut a, vec![key(Key::M), text("m")]);
    assert_eq!(a.platz.blatt.werkzeug, Werkzeug::Wand);
    eingabe(&mut a, key(Key::Tab));
    eingabe(&mut a, text("0°"));
    eingabe(&mut a, key(Key::Tab));
    eingabe(&mut a, text("2850 mm"));
    assert!(!a.offen());
    eingabe(&mut a, key(Key::Enter));
    let w = a
        .stand
        .modell
        .as_ref()
        .unwrap()
        .waende
        .first()
        .unwrap_or_else(|| {
            panic!(
                "Keine Wand · {:?} · Fokus {:?} · Eingabe {:?}",
                a.hinweis,
                c.memory(|m| m.focused()),
                a.platz.blatt.zeichentest()
            )
        });
    assert_eq!(
        (w.a, w.b, w.hoehe, w.dicke),
        ([3., 4.5], [9., 4.5], Some(2.85), None)
    );
    let id = w.id.clone();
    eingabe(&mut a, key(Key::F));
    bild(&c, &mut a, vec![]);
    let wandmitte = || {
        c.data_mut(|d| d.get_temp::<Pos2>(Id::new(("Wandmitte", &id))))
            .unwrap()
    };
    eingabe(&mut a, Event::PointerMoved(wandmitte()));
    eingabe(&mut a, text("154 cm"));
    eingabe(&mut a, key(Key::Escape));
    assert_eq!(a.platz.blatt.werkzeug, Werkzeug::Fenster);
    for mitte in ["215 cm", "2,05", "20"] {
        eingabe(&mut a, Event::PointerMoved(wandmitte()));
        eingabe(&mut a, text("1,5"));
        eingabe(&mut a, key(Key::Tab));
        eingabe(&mut a, text(mitte));
        eingabe(&mut a, key(Key::Enter));
        let m = a.stand.modell.as_ref().unwrap();
        assert_eq!(
            m.waende[0].oeffnungen.len(),
            1,
            "{mitte} · {:?} · Zeiger {:?} · Eingabe {:?} · Fokus {:?}",
            a.hinweis,
            a.platz.blatt.maus,
            a.platz.blatt.zeichentest(),
            c.memory(|m| m.focused())
        );
        let o = &m.waende[0].oeffnungen[0];
        assert!((o.ab - 1.4).abs() < 1e-8);
        assert_eq!((o.breite, o.hoehe, o.bruestung), (1.5, None, None));
        assert_eq!(a.historie.len(), 2);
        if mitte != "215 cm" {
            assert!(
                a.platz.blatt.zeichentest().2.is_some(),
                "Konflikt muss sichtbar sein"
            );
            eingabe(&mut a, key(Key::Escape));
        }
    }
    eingabe(&mut a, taste(Key::Z, STRG));
    assert!(a.stand.modell.as_ref().unwrap().waende[0]
        .oeffnungen
        .is_empty());
    eingabe(&mut a, taste(Key::Y, STRG));
    assert_eq!(
        a.stand.modell.as_ref().unwrap().waende[0].oeffnungen.len(),
        1
    );
}

/// Gleiches Fachobjekt vor und nach Wechseln von Texten, Suche, Messbuch
/// und Modellansicht. Die eingegebenen Werte sind ausschließlich Testdaten.
#[test]
fn anzeigesprache_und_fachwerte_bleiben_getrennt() {
    use crate::sprache::Sprache;
    let c = Context::default();
    let (p, s) = crate::entwurf::atelierhaus().unwrap();
    let mut a = App::neu(&c, p, false, None);
    a.startansicht(Some(s), Sicht::Grundriss, None, false);
    let quelle = serde_json::to_vec(a.stand.modell.as_ref().unwrap()).unwrap();
    let z = messbuch::Ziel::Oeffnung("W12".into(), "F120".into());
    let titel = z.titel();
    for (sprache, begriff, fenster, zahl, w, h) in [
        (
            Sprache::It,
            "Finestra",
            "F120 · Apertura in W12",
            "1.234,56",
            1440.,
            900.,
        ),
        (
            Sprache::En,
            "Window",
            "F120 · Opening in W12",
            "1,234.56",
            1280.,
            720.,
        ),
        (
            Sprache::De,
            "Fenster",
            "F120 · Öffnung in W12",
            "1.234,56",
            720.,
            620.,
        ),
    ] {
        sprache.aktivieren();
        assert_eq!(z.anzeige(), fenster);
        assert_eq!(z.titel(), titel);
        assert_eq!(crate::anzeige::zahl(1234.56, 2), zahl);
        a.weg(Seite::Modell);
        test_frame(&c, &mut a, w, h, vec![]);
        a.suchstart(&c);
        a.suche.wort = format!("{begriff} F120");
        test_frame(&c, &mut a, w, h, vec![]);
        test_frame(&c, &mut a, w, h, vec![taste(Key::Enter, Modifiers::NONE)]);
        assert_eq!(a.aktuelle_wahl().as_deref(), Some("F120"), "{sprache:?}");
        a.weg(Seite::Pruefung);
        for _ in 0..2 {
            test_frame(&c, &mut a, w, h, vec![]);
        }
        assert_eq!(a.messplatz.gewaehlt(), Some(&z));
        for seite in [Seite::Arbeit, Seite::Uebergabe, Seite::Modell] {
            a.weg(seite);
            for _ in 0..2 {
                test_frame(&c, &mut a, w, h, vec![]);
            }
        }
        assert_eq!(a.aktuelle_wahl().as_deref(), Some("F120"));
        assert_eq!(
            serde_json::to_vec(a.stand.modell.as_ref().unwrap()).unwrap(),
            quelle
        );
        assert!(!a.offen());
    }
}
