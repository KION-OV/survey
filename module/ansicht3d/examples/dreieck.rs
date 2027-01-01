//! Die kleinste vollständige Szene ohne Fenster.
//! SPDX-License-Identifier: AGPL-3.0-only
use kionov_ansicht3d::{Bezug, Blick, Kennung, Objekt, Paket, Quelle, Stand};

fn main() -> Result<(), String> {
    let mut paket = Paket::default();
    paket.staende.insert(
        "demo".into(),
        Stand {
            projekt: "Farben".into(),
            modell: "Dreieck".into(),
            revision: "1".into(),
            pruefwert: "synthetisch-1".into(),
        },
    );
    let mut form = Objekt::neu(Kennung {
        id: "rot".into(),
        gruppe: "rot".into(),
        titel: "Rot".into(),
        layer: "Formen".into(),
        bezuege: vec![Bezug {
            stand: "demo".into(),
            quelle: Quelle::Fach {
                modul: "Palette".into(),
                objekt: "rot".into(),
            },
        }],
    });
    form.dreiecke
        .push(([[-1., 0., -1.], [1., 0., -1.], [0., 0., 1.]], [220, 46, 26]));
    paket.objekte.push(form);
    let modell = paket.bauen(&Default::default())?;
    let blick = Blick {
        yaw: 0.,
        pitch: 0.,
        ..Default::default()
    };
    let bild = modell.rendern(blick, [301, 201], None)?;
    let (objekt, ort) = bild.auswahl([150, 100]).ok_or("Kein Treffer im Zentrum")?;
    assert_eq!(objekt.id, "rot");
    assert_eq!(ort, [0.; 3]);
    println!("{} bei {:?} m", objekt.titel, ort);
    Ok(())
}
