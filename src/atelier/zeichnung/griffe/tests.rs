use super::*;

fn muster() -> (Blatt, Modell) {
    let mut m = Modell::neu();
    m.ebenen[0].hoehe = Some(3.);
    m.waende.push(Wand {
        id: "Schnitt".into(),
        a: [0., 0.],
        b: [6., 0.],
        oeffnungen: vec![Oeffnung {
            id: "Feld".into(),
            art: "Fenster".into(),
            ab: 1.,
            breite: 2.,
            bruestung: Some(1.),
            hoehe: Some(1.),
            ..Default::default()
        }],
        ..Default::default()
    });
    let mut b = Blatt::default();
    b.ansicht(Sicht::Schnitt);
    b.wahl(Some(0), Some(0));
    (b, m)
}

#[test]
fn letzte_eingabe_entscheidet_auch_nach_gueltiger_vorschau() {
    let (b, m) = muster();
    let mut a = Aktion::neu(&b, &m, Ziel::Oeffnung(0, 0, Kante::Sturz), None);
    a.feld[0] = "2275 mm".into();
    a.aktualisieren(a.lesen());
    let o = &a.vorschau.as_ref().unwrap().waende[0].oeffnungen[0];
    assert_eq!(o.bruestung, Some(1.));
    assert!((o.hoehe.unwrap() - 1.275).abs() < 1e-12);
    for text in ["0,75", "", "2,2,2", "0"] {
        a.feld[0] = text.into();
        a.aktualisieren(a.lesen());
        assert!(a.fehler.is_some());
        assert!(a.vorschau.is_none());
    }
    assert_eq!(m.waende[0].oeffnungen[0].hoehe, Some(1.));
    assert!(m.hinweise.is_empty());
}

#[test]
fn bildrichtung_und_perspektive_bilden_den_weg_auf_die_richtige_achse_ab() {
    let (b, m) = muster();
    let mut g = Griffe::neu(true, false);
    g.schnitt(
        &b,
        &m.waende[0],
        (0, 0),
        Rect::EVERYTHING,
        pos2(310., 180.),
        pos2(110., 80.),
        100.,
    );
    let links = g
        .ziele
        .iter()
        .find(|g| g.ziel == Ziel::Oeffnung(0, 0, Kante::Ende))
        .unwrap();
    assert_eq!(links.ort, pos2(110., 130.));
    assert_eq!(
        links
            .spur
            .ziehen(Wert::Zahl(3.), vec2(-25., 0.), &b, &m, Modifiers::NONE),
        Ok(Wert::Zahl(3.25))
    );
    let perspektive = Spur::Linie {
        v: vec2(0., -60.),
        tiefe: 0.25,
    };
    let wert = perspektive
        .ziehen(Wert::Zahl(1.), vec2(0., -80.), &b, &m, Modifiers::NONE)
        .unwrap();
    assert_eq!(wert, Wert::Zahl(2.));
}

fn bild(c: &Context, b: &mut Blatt, m: &mut Modell, events: Vec<Event>) {
    let _ = c.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600., 400.))),
            focused: true,
            events,
            ..Default::default()
        },
        |c| {
            CentralPanel::default()
                .frame(Frame::NONE)
                .show(c, |ui| b.show(ui, m, true));
        },
    );
}

#[test]
fn schnittgriff_aendert_das_modell_erst_beim_loslassen() {
    let c = Context::default();
    crate::design::style(&c);
    let (mut b, mut m) = muster();
    let basis = m.clone();
    // Bei dieser Wand liegt die zweite Laibung genau in der Bildmitte.
    let p = pos2(300., 200.);
    let q = p + vec2(43., 0.);
    let taste = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for abbrechen in [true, false] {
        bild(&c, &mut b, &mut m, vec![Event::PointerMoved(p)]);
        bild(&c, &mut b, &mut m, vec![taste(p, true)]);
        bild(&c, &mut b, &mut m, vec![Event::PointerMoved(q)]);
        bild(&c, &mut b, &mut m, vec![]);
        assert!(b
            .bearbeiten
            .aktion
            .as_ref()
            .is_some_and(|a| a.vorschau.is_some()));
        assert_eq!(b.pan, Vec2::ZERO);
        assert_eq!(m, basis);
        if abbrechen {
            assert!(b.geometrie_abbrechen(&c));
        }
        bild(&c, &mut b, &mut m, vec![taste(q, false)]);
        assert!(b.bearbeiten.aktion.is_none());
        if abbrechen {
            assert_eq!(m, basis);
        }
    }
    assert!((m.waende[0].oeffnungen[0].breite - 2.5).abs() < 1e-6);
    assert_eq!(m.hinweise.len(), 1);
}
