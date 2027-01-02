//! SURVEY liefert das gleiche Körpernetz wie Fassadenansicht und GLB.
//! Indizes gelten nur in diesem Bild. Eine Objektkennung aus dem Aufmaß
//! bleibt ein Fachbezug, auch wenn sie wie ein Token von PLAN aussieht.
use super::{Blatt, Dreieck, Modell, Punkt, Szene, DECKE, DETAIL, OEFFNUNG};
use crate::atelier::zeichnung::Bestandsteil;
use crate::modellblick::{self, objekt, Fenster, Inhalt, Wahl};
use ansicht3d::{Herkunft, Objekt};
use eframe::egui::Ui;
use std::collections::BTreeMap;

pub(super) enum Gruppe {
    Geschoss(usize, String),
    Teil(usize),
    Platte(usize),
    Treppe(usize),
    Dach(usize),
    Dachfenster(usize, usize),
}

#[derive(Clone, Copy, PartialEq)]
enum Ziel {
    Wand(usize, Option<usize>),
    Detail(usize),
    Bauteil(Bestandsteil),
    Geschoss(usize),
}

#[derive(Default)]
pub(crate) struct Aufmass {
    bild: Fenster<Ziel>,
    einzeln: bool,
    roh: bool,
}

// Große Katasterkoordinaten vor dem bestehenden lokalen Dreiecksnetz in f64
// verschieben. Relativmaße, Drehungen, Staffelversätze und Kopien bleiben gleich.
fn lokal(m: &Modell) -> (Modell, [f64; 3]) {
    let [x, y] = m
        .waende
        .first()
        .map(|w| w.a)
        .or_else(|| m.ebenen.iter().flat_map(|e| &e.kontur).next().copied())
        .or_else(|| m.flaechen.iter().flat_map(|f| &f.kontur).next().copied())
        .or_else(|| m.daecher.first().map(|d| d.a))
        .unwrap_or_default();
    let z = m.ebenen.iter().find_map(|e| e.z).unwrap_or_default();
    let mut neu = m.clone();
    let xy = |p: &mut Punkt| {
        p[0] -= x;
        p[1] -= y;
    };
    for w in &mut neu.waende {
        xy(&mut w.a);
        xy(&mut w.b);
    }
    for e in &mut neu.ebenen {
        e.kontur.iter_mut().for_each(xy);
        e.z = e.z.map(|v| v - z);
    }
    for t in neu.staffeln.iter_mut().flat_map(|s| &mut s.platten) {
        t.weg.iter_mut().chain(&mut t.anbau).for_each(xy);
    }
    for t in &mut neu.treppen {
        t.linie.iter_mut().for_each(xy);
    }
    for f in &mut neu.flaechen {
        f.kontur.iter_mut().for_each(xy);
        f.z -= z;
    }
    for f in &mut neu.teilgeschosse {
        f.kontur.iter_mut().for_each(xy);
        f.z -= z;
    }
    for d in &mut neu.daecher {
        xy(&mut d.a);
        xy(&mut d.b);
        d.traufe -= z;
        for o in &mut d.oeffnungen {
            xy(&mut o.a);
            xy(&mut o.b);
        }
    }
    if let Some(a) = &mut neu.ausbau {
        for d in &mut a.details {
            d.verschiebe([-x, -y, -z]);
        }
    }
    (neu, [x, y, z])
}

fn zuordnen(m: &Modell, s: &Szene, t: &Dreieck) -> Result<(Objekt, Option<Ziel>), String> {
    let fehler = "Für einen Körper fehlt der Bezug zum Aufmaß.";
    let id = t.id;
    if id == DECKE {
        let k = (t.gruppe as usize).checked_sub(1).ok_or(fehler)?;
        let titel = s.bauteilnamen.get(k).ok_or(fehler)?.clone();
        let (art, bezug, ebene) = match s.gruppen.get(k).ok_or(fehler)? {
            Gruppe::Geschoss(i, teil) => (
                "Geschossplatten",
                format!("geschoss/{i}/{teil}/{k}"),
                Some(*i),
            ),
            Gruppe::Teil(i) => (
                "Geschossplatten",
                format!("teil/{i}"),
                Some(m.teilgeschosse[*i].ebene),
            ),
            Gruppe::Platte(i) => ("Platten", format!("platte/{i}"), Some(m.flaechen[*i].ebene)),
            Gruppe::Treppe(i) => ("Treppen", format!("treppe/{i}"), Some(m.treppen[*i].ebene)),
            Gruppe::Dach(i) => ("Dächer", format!("dach/{i}"), None),
            Gruppe::Dachfenster(i, j) => ("Dachfenster", format!("dach/{i}/oeffnung/{j}"), None),
        };
        let ziel = match s.gruppen.get(k).ok_or(fehler)? {
            Gruppe::Geschoss(..) => ebene.map(Ziel::Geschoss),
            Gruppe::Teil(i) => Some(Ziel::Bauteil(Bestandsteil::Teilgeschoss(*i))),
            Gruppe::Platte(i) => Some(Ziel::Bauteil(Bestandsteil::Platte(*i))),
            Gruppe::Treppe(i) => Some(Ziel::Bauteil(Bestandsteil::Treppe(*i))),
            Gruppe::Dach(i) => Some(Ziel::Bauteil(Bestandsteil::Dach(*i))),
            Gruppe::Dachfenster(i, j) => Some(Ziel::Bauteil(Bestandsteil::Dachfenster(*i, *j))),
        };
        return Ok((objekt(bezug, art, titel), ziel));
    }
    if id >= DETAIL {
        let i = id - DETAIL;
        let d = m
            .ausbau
            .as_ref()
            .and_then(|a| a.details.get(i))
            .ok_or(fehler)?;
        return Ok((
            objekt(
                format!("ausbau/{i}"),
                "Ausbaudetails",
                format!("{} · Darstellung", d.name),
            ),
            Some(Ziel::Detail(i)),
        ));
    }
    if id >= OEFFNUNG {
        let (i, j) = ((id - OEFFNUNG) / 1024, (id - OEFFNUNG) % 1024);
        return oeffnung(m, i, j);
    }
    let w = m.waende.get(id).ok_or(fehler)?;
    let tiefe = if w.dicke.is_some() {
        ""
    } else {
        " · Dicke offen"
    };
    Ok((
        objekt(
            format!("wand/{}", w.id),
            "Wände",
            format!("{} · {}{tiefe}", w.id, m.ebenen[w.ebene].name),
        ),
        Some(Ziel::Wand(id, None)),
    ))
}

fn oeffnung(m: &Modell, i: usize, j: usize) -> Result<(Objekt, Option<Ziel>), String> {
    let o = m
        .waende
        .get(i)
        .and_then(|w| w.oeffnungen.get(j))
        .ok_or("Öffnungsbezug fehlt.")?;
    Ok((
        objekt(
            format!("oeffnung/{}", o.id),
            "Öffnungen",
            format!("{} · {}", o.art, o.id),
        ),
        Some(Ziel::Wand(i, Some(j))),
    ))
}

fn inhalt(m: &Modell, ebene: Option<usize>, roh: bool) -> Result<Inhalt<Ziel>, String> {
    if m.einheit != "m" {
        return Err("Für die metrische 3D-Ansicht fehlt der Maßstab.".into());
    }
    m.pruefen()?;
    let (daten, ursprung) = lokal(m);
    let mut s = Szene::kamera(0., 1., 0., 1.);
    s.messansicht = true;
    s.ohne_wandannahmen = true;
    s.keller = true;
    s.roh = roh;
    let mut blatt = Blatt::default();
    blatt.ebene = ebene.unwrap_or_default();
    s.geometrie(&daten, &blatt, ebene.is_some(), false, false);
    if s.dreiecke.len() > 360_000 {
        return Err(
            "Für das Gesamtmodell sind es zu viele Flächen. Ein Geschoss oder „Baukörper“ wählen."
                .into(),
        );
    }
    let mut inhalt = Inhalt::default();
    let mut index = BTreeMap::new();
    let cad = Herkunft::PlanYAbwaerts;
    for t in &s.dreiecke {
        let n = match index.entry((t.id, t.gruppe)) {
            std::collections::btree_map::Entry::Vacant(k) => {
                let n = inhalt.teile.len();
                inhalt.teile.push(zuordnen(m, &s, t)?);
                *k.insert(n)
            }
            std::collections::btree_map::Entry::Occupied(k) => *k.get(),
        };
        let welt = t
            .welt
            .map(|p| std::array::from_fn(|i| f64::from(p[i]) + ursprung[i]));
        inhalt.teile[n]
            .0
            .dreiecke
            .push((cad.dreieck(welt), [t.roh.r(), t.roh.g(), t.roh.b()]));
    }
    // Freie Durchgänge und das reine Aufmaß bleiben anklickbar. Die Linien
    // bezeichnen die vorhandene Öffnung und füllen sie nicht mit einem Paneel.
    for (i, w) in m.waende.iter().enumerate() {
        if ebene.is_some_and(|k| k != w.ebene) {
            continue;
        }
        let Some((z, h)) = m.wandfuss(w).zip(m.wandhoehe(w)) else {
            continue;
        };
        for (j, o) in w.oeffnungen.iter().enumerate() {
            if index.contains_key(&(OEFFNUNG + i * 1024 + j, 0)) {
                continue;
            }
            let Some((u, g)) = o.bruestung.zip(o.hoehe) else {
                continue;
            };
            let oben = if ebene.is_some() {
                (u + g).min(h)
            } else {
                u + g
            };
            if oben <= u {
                continue;
            }
            let (mut rahmen, ziel) = oeffnung(m, i, j)?;
            let pt = |x, y| {
                let [a, b] = w.punkt(x);
                cad.punkt([a, b, z + y])
            };
            let p = [
                pt(o.ab, u),
                pt(o.ab + o.breite, u),
                pt(o.ab + o.breite, oben),
                pt(o.ab, oben),
            ];
            for k in 0..4 {
                rahmen
                    .linien
                    .push(([p[k], p[(k + 1) % 4]], [36, 106, 119], 1.5));
            }
            inhalt.teile.push((rahmen, ziel));
        }
    }
    // Reine Aussparungen haben keine Glasfläche. Ihre gemessenen Kanten
    // bleiben am geneigten Dach einzeln anwählbar, ohne eine Füllung zu erfinden.
    if ebene.is_none() {
        for (i, d) in m.dachlagen().iter().enumerate() {
            let seiten = d.seiten();
            for (j, o) in d
                .oeffnungen
                .iter()
                .enumerate()
                .filter(|(_, o)| matches!(o.art.as_str(), "Gaube" | "Aussparung"))
            {
                let Some(seite) = seiten.iter().find(|s| s.enthaelt(o)) else {
                    continue;
                };
                let mut rand = objekt(
                    format!("dach/{i}/oeffnung/{j}"),
                    "Dachaussparungen",
                    format!("{} {} · Dach {}", o.art, j + 1, i + 1),
                );
                let ecken = crate::atelier::rechteck(o.a, o.b);
                let pt = |p: Punkt| cad.punkt([p[0], p[1], seite.hoehe(d, p)]);
                for (&a, &b) in ecken.iter().zip(ecken.iter().cycle().skip(1)) {
                    rand.linien.push(([pt(a), pt(b)], [36, 106, 119], 1.5));
                }
                inhalt
                    .teile
                    .push((rand, Some(Ziel::Bauteil(Bestandsteil::Dachfenster(i, j)))));
            }
        }
    }
    if inhalt.teile.is_empty() {
        return Err(
            "Keine darstellbaren Körper. Grundkanten, Geschosshöhen und Wandabschlüsse prüfen."
                .into(),
        );
    }
    if s.offen > 0 {
        inhalt.hinweise.push(format!(
            "{} offene Höhen oder Konturen. Betroffene Bauteile oder Öffnungen fehlen im Bild.",
            s.offen
        ));
    }
    let offen = m
        .waende
        .iter()
        .filter(|w| w.dicke.is_none() && ebene.is_none_or(|k| k == w.ebene))
        .count();
    if offen > 0 {
        inhalt.hinweise.push(format!(
            "{offen} Wände ohne Dicke erscheinen als Flächen auf der Achse."
        ));
    }
    if !roh {
        inhalt.hinweise.push("Rahmen, Füllungen und Ausbaudetails dienen der Darstellung. Für die freien Öffnungen „Baukörper“ wählen.".into());
    }
    inhalt.hinweise.push(
        "Die Messfunktion liest Modellabstände. Das Messbuch führt unabhängige Kontrollen.".into(),
    );
    inhalt.winkel = m.ausbau.as_ref().and_then(|a| a.blick).map(|[a, e]| {
        [
            -(a as f32).to_radians(),
            (e as f32).to_radians().clamp(0.03, 1.55),
        ]
    });
    Ok(inhalt)
}

fn quelle(m: &Modell, geschoss: Option<usize>, modus: bool) -> Result<ansicht3d::Stand, String> {
    // Prüfsumme über alle Körper und Darstellungsparameter. Aufnahmeinhalte,
    // das Kartenraster und die Kamerabewegung sind kein Teil dieses Netzes.
    modellblick::stand(
        &m.id,
        "survey/aufmass",
        "Aufmaß · Arbeitsstand",
        &(
            &m.lauf,
            &m.einheit,
            &m.hauptteil,
            &m.ebenen,
            &m.staffeln,
            &m.wandfugen,
            &m.waende,
            &m.daecher,
            &m.treppen,
            &m.flaechen,
            &m.teilgeschosse,
            &m.ausbau,
            geschoss,
            modus,
        ),
    )
}

pub(crate) fn pruefen(m: &Modell) -> Result<serde_json::Value, String> {
    inhalt(m, None, false)?.pruefen(quelle(m, None, false)?)
}

impl Aufmass {
    #[cfg(test)]
    pub(crate) fn ansicht_test(&self) -> &ansicht3d::Ansicht {
        self.bild.ansicht_test()
    }
    pub(crate) fn abbrechen(&mut self) -> bool {
        self.bild.abbrechen()
    }
    pub(crate) fn einpassen(&mut self) {
        self.bild.einpassen();
    }
    pub(crate) fn zoom(&mut self, faktor: f32) {
        self.bild.zoom(faktor);
    }
    pub(crate) fn zeigen(ui: &mut Ui, b: &mut Blatt, m: &Modell) {
        let wahl = b
            .wand
            .map(|i| Ziel::Wand(i, b.loch))
            .or_else(|| b.detail.map(Ziel::Detail))
            .or_else(|| b.bestand.map(Ziel::Bauteil));
        let Self { bild, einzeln, roh } = &mut b.gemeinsam;
        let geschoss = einzeln.then_some(b.ebene);
        let modus = *roh;
        let stand = quelle(m, geschoss, modus);
        let h = ui.available_height();
        let ergebnis = stand.and_then(|s| {
            bild.zeigen(
                ui,
                s,
                || inhalt(m, geschoss, modus),
                wahl,
                h,
                |ui| {
                    ui.menu_button(
                        if *einzeln {
                            crate::sprache::t("Geschoss")
                        } else {
                            crate::sprache::t("Gesamtmodell")
                        },
                        |ui| {
                            for (wert, name) in
                                [(false, "Gesamtes Modell"), (true, "Nur aktives Geschoss")]
                            {
                                if ui.selectable_value(einzeln, wert, name).clicked() {
                                    bildwechsel(ui);
                                }
                            }
                            ui.separator();
                            if ui
                                .checkbox(roh, crate::sprache::t("Baukörper ohne Ausbau"))
                                .changed()
                            {
                                bildwechsel(ui);
                            }
                        },
                    );
                },
            )
        });
        if modus != *roh || geschoss != einzeln.then_some(b.ebene) {
            bild.einpassen();
            return;
        }
        match ergebnis {
            Ok(Wahl::Objekt(z)) => {
                match z {
                    Ziel::Wand(i, j) => {
                        b.wahl(Some(i), j);
                        b.ebene = m.waende[i].ebene;
                    }
                    Ziel::Detail(i) => {
                        b.wahl(None, None);
                        b.detail = Some(i);
                        if let Some(k) = m.ausbau.as_ref().and_then(|a| a.details[i].ebene) {
                            b.ebene = k;
                        }
                    }
                    Ziel::Bauteil(teil) => b.bestand_waehlen(teil, m),
                    Ziel::Geschoss(k) => {
                        b.wahl(None, None);
                        b.ebene = k;
                    }
                }
                if ui.input(|i| {
                    i.pointer
                        .button_double_clicked(eframe::egui::PointerButton::Primary)
                }) {
                    b.eigenschaften = true;
                }
            }
            Ok(Wahl::Leer) => b.wahl(None, None),
            Ok(Wahl::Unveraendert) => {}
            Err(e) => {
                ui.label(e);
                if ui.button(crate::sprache::t("Fachansicht öffnen")).clicked() {
                    b.fachansicht = true;
                }
            }
        }
    }
}

fn bildwechsel(ui: &mut Ui) {
    ui.close_menu();
    ui.ctx().request_repaint();
}

#[test]
fn lage_und_hoehen_ohne_ersatzwerte() {
    let mut m = Modell::neu();
    m.waende.push(crate::atelier::Wand {
        id: "Mitte".into(),
        a: [81_700.013, 96_431.018],
        b: [81_704.013, 96_431.018],
        hoehe: Some(2.84),
        ..Default::default()
    });
    m.ebenen[0].z = Some(514.329);
    let bild = inhalt(&m, None, false).unwrap();
    let o = &bild.teile[0].0;
    assert!(matches!(
        o.kennung.bezuege[0].quelle,
        ansicht3d::Quelle::Fach { .. }
    ));
    assert!(o
        .dreiecke
        .iter()
        .flat_map(|(p, _)| p)
        .all(|p| p[1] == -96_431.018));
    assert!(o
        .dreiecke
        .iter()
        .flat_map(|(p, _)| p)
        .any(|p| p[0] == 81_704.013 && (p[2] - 517.169).abs() < 0.00001));
    m.ebenen[0].z = None;
    assert!(pruefen(&m).is_err());
    m.ebenen[0].z = Some(0.);
    m.einheit = "relativ".into();
    assert!(pruefen(&m).is_err());

    let mut m = crate::entwurf::atelierhaus().unwrap().1.modell.unwrap();
    m.daecher[0].oeffnungen[1].art = "Aussparung".into();
    let bild = inhalt(&m, None, false).unwrap();
    let ausschnitt = |nr| {
        bild.teile
            .iter()
            .find(|(_, z)| *z == Some(Ziel::Bauteil(Bestandsteil::Dachfenster(0, nr))))
            .map(|(o, _)| o)
            .unwrap()
    };
    assert!(!ausschnitt(0).dreiecke.is_empty());
    assert!(ausschnitt(1).dreiecke.is_empty());
    assert_eq!(ausschnitt(1).linien.len(), 4);
    assert_ne!(ausschnitt(0).kennung.id, ausschnitt(1).kennung.id);
    assert!(pruefen(&m).is_ok());
}
