//! Das P27-Beispiel hat bereits rechtshändige Meterkoordinaten.
use super::*;
#[derive(Deserialize)]
struct Datei {
    base: Basis,
    #[serde(rename = "snapshotHash")]
    hash: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Basis {
    project_id: String,
    model_id: String,
    revision_id: String,
    length_unit: String,
    frame: String,
    structure: Struktur,
}
#[derive(Deserialize)]
struct Struktur {
    columns: Vec<Stab>,
    beams: Vec<Stab>,
    roof: Vec<Stab>,
    slabs: Vec<Platte>,
    walls: Vec<Wandzug>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stab {
    id: String,
    a: Punkt,
    b: Punkt,
    b_m: f64,
    h_m: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Platte {
    id: String,
    from: XY,
    to: XY,
    bottom_m: f64,
    top_m: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wandzug {
    id: String,
    a: Punkt,
    b: Punkt,
    top_m: f64,
    thickness_m: f64,
}
pub(super) fn erzeugen(json: &str) -> R<Arc<Gebaeude>> {
    let f: Datei =
        serde_json::from_str(json).map_err(|e| format!("P27 konnte nicht gelesen werden. {e}"))?;
    let b = f.base;
    if b.length_unit != "m" || b.frame != "local-XYZ-Zup" {
        return Err("Unbekannte Einheit oder Lage des P27-Modells.".into());
    }
    let mut modell = Gebaeude::neu(Stand {
        projekt: b.project_id,
        modell: b.model_id,
        revision: b.revision_id,
        pruefwert: f.hash,
    });
    let s = b.structure;
    for (gruppe, teile, farbe) in [
        ("Stützen", s.columns, [108, 146, 170]),
        ("Träger", s.beams, [132, 165, 182]),
        ("Dach", s.roof, [189, 135, 81]),
    ] {
        for v in teile {
            let mut o = objekt(&v.id, &v.id, gruppe);
            stab(&mut o, v.a, v.b, v.b_m, v.h_m, farbe)?;
            modell.push(
                o,
                usize::from(v.a[2] > if gruppe == "Stützen" { 0. } else { 4. }),
            )?;
        }
    }
    for w in s.walls {
        let mut o = objekt(&w.id, &w.id, "Wände");
        let [x, y, z] = w.a;
        let [u, v, _] = w.b;
        Wand {
            a: [x, y],
            b: [u, v],
            z,
            dicke: [w.thickness_m; 2],
            hoehe: [w.top_m - z; 2],
            bogen: 0.,
            neigung: 0.,
        }
        .zeichnen(&mut o, [188, 196, 205], &mut [])?;
        modell.push(o, usize::from(z > 4.))?;
    }
    for p in s.slabs {
        let mut o = objekt(&p.id, &p.id, "Decken");
        let [x, y] = p.from;
        let [u, v] = p.to;
        platte(
            &mut o,
            &[[x, y], [u, y], [u, v], [x, v]],
            &[],
            p.bottom_m,
            p.top_m,
            [198, 207, 212],
        )?;
        modell.push(o, usize::from(p.top_m > 4.))?;
    }
    modell.fertig()
}
