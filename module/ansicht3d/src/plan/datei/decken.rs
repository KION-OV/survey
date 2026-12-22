use super::*;
#[derive(Deserialize)]
pub(super) struct Treppe {
    lower: usize,
    start: P,
    end: P,
    width: f64,
    rises: usize,
    covered: usize,
    margin: f64,
    #[serde(default)]
    art: Form,
}
#[derive(Deserialize, Default)]
struct Form {
    #[serde(default)]
    knicke: Vec<P>,
}

fn lauf(g: &mut Gebaeude, s: &Treppe, z: &[f64], slots: &BTreeMap<String, String>) -> R<Vec<XY>> {
    if s.lower >= z.len().saturating_sub(1)
        || !(3..=128).contains(&s.rises)
        || s.covered > s.rises - 2
        || s.width <= 0.
        || s.margin < 0.
    {
        return Err("Treppenmaße oder Geschossbezug fehlen.".into());
    }
    if !s.art.knicke.is_empty() {
        return Err(
            "Die genaue Treppenöffnung eines abgewinkelten Laufs ist nur in PLAN verfügbar.".into(),
        );
    }
    let dx = s.end.x - s.start.x;
    let dy = s.end.y - s.start.y;
    let laenge = dx.hypot(dy);
    if laenge < 1e-6 {
        return Err("Die Treppenachse fehlt.".into());
    }
    let n = [-dy / laenge, dx / laenge];
    let h = (z[s.lower + 1] - z[s.lower]) / s.rises as f64;
    let ort = |i: usize, b: f64| -> XY {
        let t = i as f64 / (s.rises - 1) as f64;
        [s.start.x + t * dx + n[0] * b, s.start.y + t * dy + n[1] * b]
    };
    let slot = format!("stair/{}", s.lower);
    if let Some(token) = slots.get(&slot) {
        let mut o = objekt(
            token,
            &format!("Treppe ab Ebene {}", s.lower + 1),
            "Treppen",
        );
        let b = s.width / 2.;
        for i in 0..s.rises - 1 {
            let oben = z[s.lower] + (i + 1) as f64 * h;
            // Die Trittfläche ist maßgebend. Der Aufbau wird nicht erfunden.
            let ort3 = |i, b, z| {
                let [x, y] = ort(i, b);
                [x, y, z]
            };
            flaeche(
                &mut o,
                [
                    ort3(i, -b, oben),
                    ort3(i + 1, -b, oben),
                    ort3(i + 1, b, oben),
                    ort3(i, b, oben),
                ],
                [190, 150, 106],
            );
            flaeche(
                &mut o,
                [
                    ort3(i, -b, oben - h),
                    ort3(i, -b, oben),
                    ort3(i, b, oben),
                    ort3(i, b, oben - h),
                ],
                [153, 110, 73],
            );
        }
        g.cad(o, s.lower)?;
    } else {
        g.hinweise.push(format!(
            "Die PLAN-Kennung der Treppe über Ebene {} fehlt.",
            s.lower + 1
        ));
    }
    let b = s.width / 2. + s.margin;
    let [x, y] = ort(s.covered, -b);
    let [u, v] = ort(s.rises - 1, b);
    Ok(vec![[x, y], [u, y], [u, v], [x, v]])
}

pub(super) fn einsetzen(
    g: &mut Gebaeude,
    h: &Haus,
    z: &[f64],
    slots: &BTreeMap<String, String>,
) -> R<()> {
    let mut loecher = vec![Vec::new(); z.len()];
    let mut offen = BTreeSet::new();
    for t in &h.stairs {
        match lauf(g, t, z, slots) {
            Ok(loch) => loecher[t.lower + 1].push(loch),
            Err(e) => {
                offen.insert(t.lower.saturating_add(1));
                g.hinweise.push(format!("Treppe und Decke · {e}"));
            }
        }
    }
    let n = z.len() - 1;
    let decken = h
        .levels
        .iter()
        .enumerate()
        .map(|(i, f)| (&f.plate, i, z[i], format!("slab/{i}"), "Decken"));
    let dach = z[n] + h.levels[n].clear + h.roof.slab + h.roof.finish;
    for (p, i, oben, slot, gruppe) in decken.chain(std::iter::once((
        &h.roof,
        n,
        dach,
        "roof-slab".into(),
        "Dach",
    ))) {
        let dach = slot == "roof-slab";
        if !dach && offen.contains(&i) {
            continue;
        }
        let Some(token) = slots.get(&slot) else {
            g.hinweise
                .push(format!("Die PLAN-Kennung für {slot} fehlt."));
            continue;
        };
        let mut o = objekt(
            token,
            &if dach {
                "Dachplatte".to_owned()
            } else {
                format!("Decke · Ebene {}", i + 1)
            },
            gruppe,
        );
        let ring = p.outline.iter().map(|p| p.xy()).collect::<Vec<_>>();
        let ausschnitte = if dach { &[][..] } else { &loecher[i][..] };
        let unterseite = oben - p.finish - p.slab;
        let beton = oben - p.finish;
        if let Err(e) = platte(
            &mut o,
            &ring,
            ausschnitte,
            unterseite,
            beton,
            [160, 174, 185],
        ) {
            g.hinweise.push(format!("{slot} · {e}"));
            continue;
        }
        g.cad(o, i)?;
        if p.finish > 0. {
            let slot = if dach {
                "roof".to_owned()
            } else {
                format!("floor/{i}")
            };
            if let Some(key) = slots.get(&slot) {
                let mut o = objekt(
                    key,
                    if dach {
                        "Dachaufbau"
                    } else {
                        "Fußbodenaufbau"
                    },
                    if dach { "Dach" } else { "Fußböden" },
                );
                platte(&mut o, &ring, ausschnitte, beton, oben, [218, 211, 198])?;
                g.cad(o, i)?;
            } else {
                g.hinweise
                    .push(format!("Der Schichtbezug für {slot} fehlt."))
            }
        }
    }
    Ok(())
}
