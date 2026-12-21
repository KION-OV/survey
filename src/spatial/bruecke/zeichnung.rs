//! Geprüfte Messläufe im Arbeitsmodell weiterzeichnen. Eine Auswahl ist
//! an genau einen Messstand gebunden. Die Gegenrichtung vergibt keinen Prüfstatus.
use super::*;
use crate::atelier::{dist, messbuch::Import, Flaeche, Punkt};
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Auswahl {
    pub objekt: String,
    pub geschoss: String,
    pub staffel: String,
    pub ziel: String,
    pub bezug: String,
    /// Leer bedeutet neu anlegen, abwesend bedeutet nicht übernehmen.
    pub oeffnungen: BTreeMap<String, String>,
    pub achse: bool,
    pub masse: bool,
    pub sichtlinie: bool,
    pub platte_oben: bool,
    pub bestaetigt: bool,
    pub geaendert_bestaetigt: bool,
}
pub(crate) struct Eintrag {
    pub id: String,
    pub art: String,
    pub level: String,
    pub stand: String,
    pub geom: [f64; 7],
    pub quelle: String,
    pub hinweis: String,
    pub zuordnung: Option<Import>,
    pub loecher: Vec<(String, String, [f64; 4], bool)>,
}
pub(crate) struct Stand {
    pub modell: Modell,
    pub ziel: String,
    pub platte: bool,
    pub hinweise: Vec<String>,
    pub protokoll: Vec<String>,
}
fn stand(i: &Item) -> String {
    sha(&(
        &i.run,
        &i.level,
        &i.kind,
        i.geom,
        &i.holes,
        &i.source,
        &i.supplements,
        &i.proof,
        &i.witness,
    ))
}
fn quelle(i: &Item, r: &Run) -> String {
    format!(
        "Messlauf {} · {} · {} · {} · {}",
        &i.run[..i.run.len().min(12)],
        r.area,
        r.origin,
        i.id,
        r.witness
    )
}
fn achse(i: &Item) -> (Punkt, Punkt) {
    let [x, y, _, theta, w, _, t] = i.geom;
    let (s, c) = theta.to_radians().sin_cos();
    let a = [x - s * t * 0.5, y + c * t * 0.5];
    (a, [a[0] + c * w, a[1] + s * w])
}
fn letzte<'a>(m: &'a Modell, id: &str) -> Option<&'a Import> {
    m.messimporte
        .iter()
        .rev()
        .find(|r| !r.zurueckgenommen && r.objekt == id)
}
fn klaerung(i: &Item) -> bool {
    i.source.quality["sparse"] == true
        || i.source.quality["z"]["weak"] == true
        || i.source.quality["verticalEnds"]
            .as_array()
            .is_some_and(|ends| {
                ends.iter()
                    .any(|e| e["bins"].as_u64().unwrap_or_default() < 6)
            })
}
fn im_modell(m: &Modell, eintrag: &Import) -> Option<String> {
    if eintrag.platte {
        let mut v = m.flaechen.iter().filter(|v| v.name == eintrag.wand);
        let x = v.next()?;
        if v.next().is_some() {
            None
        } else {
            Some(sha(x))
        }
    } else {
        m.waende.iter().find(|w| w.id == eintrag.wand).map(sha)
    }
}
fn halte_anschluss(m: &Modell, alt: &Wand, neu: &Wand) -> Resultat<()> {
    for (a, b) in [(alt.a, neu.a), (alt.b, neu.b)] {
        if dist(a, b) > 1e-6
            && m.waende.iter().any(|w| {
                w.id != alt.id
                    && w.ebene == alt.ebene
                    && w.staffel == alt.staffel
                    && (dist(a, w.a) < 1e-6 || dist(a, w.b) < 1e-6)
            })
        {
            return Err("Diese Achsänderung würde einen Wandanschluss lösen. Den gemeinsamen Eckpunkt im Grundriss verschieben oder die Bestandsachse erhalten.".into());
        }
    }
    Ok(())
}
fn nutzbar(i: &Item, r: &Run) -> Resultat<()> {
    if i.old_base.is_some() || i.correcting || !i.pending.is_empty() {
        return Err("Zunächst Einpassung und Nachaufnahmen im Messlauf abschließen.".into());
    }
    if !matches!(i.kind.as_str(), "Wand" | "Decke")
        || i.geom.iter().any(|n| !n.is_finite() || n.abs() > 1e5)
        || i.geom[4] <= 0.
        || i.geom[5] <= 0.
        || i.geom[6] < 0.
    {
        return Err("Umriss des Messobjekts ist unvollständig.".into());
    }
    if i.geom[6] > 0. && i.proof.depth_ref.trim().is_empty() {
        return Err("Dicke im Messlauf belegen oder ausdrücklich offenlassen.".into());
    }
    if i.run != sha(r) || r.limit <= 0. || !r.limit.is_finite() {
        return Err("Bezug zum Messlauf fehlt oder wurde geändert.".into());
    }
    r.verify()?;
    if let Some(f) = &r.field {
        f.check_item(i, r.limit)?;
    }
    Ok(())
}
impl Survey {
    pub(crate) fn zeichnungsquellen(&self, m: &Modell) -> Vec<Eintrag> {
        self.items.iter().map(|i|{
            let link=letzte(m,&i.id);
            let mut hinweise=vec![];
            if let Some(r)=link{
                if r.stand!=stand(i){hinweise.push("Messstand geändert. Werte vergleichen.".to_owned());}
                if im_modell(m,r).as_deref()!=Some(r.stand_zeichnung.as_str()){
                    hinweise.push("Im Modell weiterbearbeitet. Geänderte Felder vor der Aktualisierung prüfen.".into());
                }
            }
            if i.geom[6]<=0.{hinweise.push("Dicke offen.".to_owned());}
            if klaerung(i){hinweise.push("Abschluss oder Rand unklar. Separat messen.".into());}
            if !i.proof.unresolved.is_empty(){hinweise.push(format!("{} Sichtlücken bleiben im Messlauf.",i.proof.unresolved.len()));}
            if !i.pending.is_empty(){hinweise.push("Nachaufnahme prüfen.".into());}
            Eintrag{id:i.id.clone(),art:i.kind.clone(),level:i.level.clone(),stand:stand(i),geom:i.geom,
                quelle:self.runs.get(&i.run).filter(|_|i.run.is_ascii()&&i.run.len()==64).map(|r|quelle(i,r)).unwrap_or_else(||"Messlauf fehlt".into()),
                hinweis:hinweise.join(" "),zuordnung:link.cloned(),
                loecher:i.holes.iter().map(|h|(h.id.clone(),h.kind.clone(),h.rect,h.confirmed)).collect()}
        }).collect()
    }
    pub(crate) fn in_zeichnung(&self, m: &Modell, a: &Auswahl) -> Resultat<Stand> {
        if m.einheit != "m" {
            return Err("Zuerst den metrischen Maßstab im Aufmaß belegen.".into());
        }
        if a.bezug.trim().is_empty() || a.bezug.len() > 1024 || !a.bestaetigt {
            return Err("Gemeinsames XYZ-System, Geschoss, Herkunft und Bearbeitungsrecht bestätigen und belegen.".into());
        }
        let mut treffer = self.items.iter().filter(|i| i.id == a.objekt);
        let i = treffer.next().ok_or("Messobjekt auswählen.")?;
        if treffer.next().is_some() {
            return Err("Mehrdeutige Objektkennung im Messlauf.".into());
        }
        let r = self
            .runs
            .get(&i.run)
            .ok_or("Der zugehörige Messlauf ist nicht mehr verfügbar.")?;
        nutzbar(i, r)?;
        nachweis_pruefen(self, i)?;
        for k in i.supplements.keys() {
            let lauf = self.runs.get(k).ok_or("Nachaufnahme fehlt.")?;
            if sha(lauf) != *k {
                return Err("Nachaufnahme geändert.".into());
            }
            lauf.verify()?;
        }
        let ebene = m
            .ebenen
            .iter()
            .position(|e| e.name == a.geschoss)
            .ok_or("Zielgeschoss auswählen.")?;
        if !a.staffel.is_empty() && !m.staffeln.iter().any(|s| s.name == a.staffel) {
            return Err("Gebäudeteil prüfen.".into());
        }
        let link = letzte(m, &i.id);
        if let Some(l) = link {
            if a.ziel != l.wand {
                return Err("Dieser Messlauf ist bereits zugeordnet. Vor dem Wechsel die alte Übernahme zurücknehmen.".into());
            }
            if im_modell(m, l).as_deref() != Some(l.stand_zeichnung.as_str())
                && !a.geaendert_bestaetigt
            {
                return Err("Geänderten Zeichnungsstand prüfen und die Ersetzung ausgewählter Werte ausdrücklich bestätigen.".into());
            }
        }
        let mut neu = m.clone();
        let mut info = Import {
            objekt: i.id.clone(),
            lauf: i.run.clone(),
            stand: stand(i),
            wand: a.ziel.clone(),
            oeffnungen: link.map(|l| l.oeffnungen.clone()).unwrap_or_default(),
            bezug: a.bezug.trim().into(),
            stand_zeichnung: String::new(),
            vorher: None,
            platte_vorher: None,
            platte: i.kind == "Decke",
            zurueckgenommen: false,
        };
        let mut protokoll = vec![];
        let mut hinweise=vec!["Als Zeichnungsentwurf. Die Messkontrollen im Messlauf bleiben erhalten. Im Messbuch jede Übernahme separat prüfen.".into()];
        if i.kind == "Decke" {
            platte(&mut neu, i, r, a, ebene, &mut info, &mut protokoll)?;
        } else {
            wand(
                &mut neu,
                i,
                r,
                a,
                ebene,
                &mut info,
                &mut protokoll,
                &mut hinweise,
            )?;
        }
        info.stand_zeichnung =
            im_modell(&neu, &info).ok_or("Die neue Zuordnung ist mehrdeutig.")?;
        if let Some(l) = link {
            if l.stand == info.stand
                && l.stand_zeichnung == info.stand_zeichnung
                && l.oeffnungen == info.oeffnungen
            {
                return Err("Dieser Messstand ist schon übernommen.".into());
            }
        }
        let ziel = info.wand.clone();
        let platte = info.platte;
        neu.messimporte.push(info);
        neu.pruefen()?;
        neu.schutz_oben(m)?;
        crate::atelier::zeichnung::massfolgen(m, &neu)?;
        Ok(Stand {
            modell: neu,
            ziel,
            platte,
            hinweise,
            protokoll,
        })
    }
}

fn wand(
    m: &mut Modell,
    i: &Item,
    r: &Run,
    a: &Auswahl,
    ebene: usize,
    info: &mut Import,
    protokoll: &mut Vec<String>,
    hinweise: &mut Vec<String>,
) -> Resultat<()> {
    let [_, _, z, _, l, h, t] = i.geom;
    let (mut va, mut vb) = achse(i);
    let fuss = m.ebenen[ebene]
        .z
        .ok_or("Fußbodenhöhe im Zielgeschoss offen.")?
        + m.dz(&a.staffel);
    if (fuss - z).abs() > 0.001 {
        return Err(format!("Höhenversatz {:+.1} mm. Vor der Übernahme Geschoss, Gebäudeteil oder Messbezug korrigieren.",(z-fuss)*1000.));
    }
    if klaerung(i)
        && (!i.checked
            || i.witness.trim().is_empty()
            || i.proof.reference.trim().is_empty()
            || review::proof(i).is_err())
    {
        return Err("Abschluss oder Rand der Fläche ist unklar. Wandfuß und Wandkopf mit eigener Kontrolle im Messlauf belegen. Die Höhe bleibt offen.".into());
    }
    let quelle = quelle(i, r);
    let neu = a.ziel.is_empty();
    let mut rueckwaerts = false;
    let achse_neu = neu || a.achse;
    let mut w = if neu {
        info.wand = m.id_frei("W");
        Wand {
            id: info.wand.clone(),
            ebene,
            staffel: a.staffel.clone(),
            ..Default::default()
        }
    } else {
        let alt = m
            .waende
            .iter()
            .find(|w| w.id == a.ziel)
            .ok_or("Zielwand nicht mehr vorhanden.")?;
        if alt.ebene != ebene || alt.staffel != a.staffel || alt.fixiert {
            return Err(
                "Zielwand fixiert oder auf einem anderen Geschoss oder Gebäudeteil.".into(),
            );
        }
        let u = [
            (alt.b[0] - alt.a[0]) / alt.laenge(),
            (alt.b[1] - alt.a[1]) / alt.laenge(),
        ];
        let cos = (u[0] * (vb[0] - va[0]) + u[1] * (vb[1] - va[1])) / l;
        if cos.abs() < 0.99 {
            return Err(
                "Messwand läuft nicht parallel zur Zielwand. Ausrichtung der Einpassung prüfen."
                    .into(),
            );
        }
        if cos < 0. {
            std::mem::swap(&mut va, &mut vb);
            rueckwaerts = true;
        }
        let d1 = dist(alt.a, va);
        let d2 = dist(alt.b, vb);
        protokoll.push(format!(
            "Achsabstand der Endpunkte A {:.1} mm und B {:.1} mm · {}",
            d1 * 1000.,
            d2 * 1000.,
            if rueckwaerts {
                "Gegenrichtung, Stationen gespiegelt"
            } else {
                "gleichsinnig"
            }
        ));
        let spanne = (alt.station(vb).min(alt.laenge()) - alt.station(va).max(0.)).max(0.);
        let abstand = |p: Punkt| dist(alt.punkt(alt.station(p)), p);
        let grenze = r.limit + (t.max(alt.dicke.unwrap_or_default())) * 0.5;
        if spanne <= r.limit || abstand(va).max(abstand(vb)) > grenze {
            return Err(
                "Die Achsen überdecken sich nicht ausreichend. Lage und Wandzuordnung prüfen."
                    .into(),
            );
        }
        info.vorher = Some(alt.clone());
        alt.clone()
    };
    if achse_neu {
        if t == 0. {
            if !a.sichtlinie || w.dicke.is_some() {
                return Err("Achse bei offener Wanddicke unbekannt. Nur als sichtbare Vorderkante neu zeichnen oder die vorhandene Achse beibehalten.".into());
            }
            hinweise.push("Als gemessene Vorderkante ohne Wanddicke. Vor einer räumlichen Übernahme Lage der Achse aus dem Dickenbeleg ergänzen.".into());
            w.offen.retain(|v| !v.starts_with("Messlauf · Vorderkante"));
            w.offen.push(
                "Messlauf · Vorderkante gezeichnet. Vor der Abnahme Wandachse und Dicke belegen."
                    .into(),
            );
        } else if !neu && !a.masse && w.dicke != Some(t) {
            return Err("Die neue Achslage gehört zur gemessenen Dicke. Achse erhalten oder Dicke gemeinsam übernehmen.".into());
        } else {
            w.offen.retain(|v| !v.starts_with("Messlauf · Vorderkante"));
        }
        w.a = va;
        w.b = vb;
        protokoll.push(format!(
            "{} · A ({:.3}, {:.3}) bis B ({:.3}, {:.3}) m",
            if t > 0. { "Achse" } else { "Vorderkante" },
            va[0],
            va[1],
            vb[0],
            vb[1]
        ));
        if let Some(alt) = &info.vorher {
            halte_anschluss(m, alt, &w)?;
        }
    }
    if neu || a.masse {
        if !neu
            && !a.achse
            && w.offen
                .iter()
                .any(|s| s.starts_with("Messlauf · Vorderkante"))
            && t > 0.
        {
            return Err("Bisher ist nur die Vorderkante eingetragen. Mit der Dicke auch die Achse übernehmen.".into());
        }
        if !neu && m.wandfuge(&w).is_some() {
            return Err("Wandhöhe hängt am Anschluss. Fuge zuerst im Modell klären.".into());
        }
        if t > 0. {
            w.dicke = Some(t);
        }
        w.hoehe = Some(h);
        protokoll.push(format!(
            "Höhe {h:.3} m · Dicke {}",
            if t > 0. {
                format!("{t:.3} m")
            } else if w.dicke.is_some() {
                "aus Bestand beibehalten".into()
            } else {
                "offen".into()
            }
        ));
    }
    if neu {
        w.quelle = quelle.clone();
    }
    let mut andere = BTreeSet::new();
    if a.oeffnungen
        .keys()
        .any(|key| !i.holes.iter().any(|o| o.id == *key))
    {
        return Err("Gewählte Öffnung ist im Messlauf nicht mehr vorhanden.".into());
    }
    for loch in &i.holes {
        let Some(ziel) = a.oeffnungen.get(&loch.id) else {
            continue;
        };
        if info.oeffnungen.get(&loch.id).is_some_and(|alt| alt != ziel) {
            return Err(format!("{} ist bereits mit einer anderen Öffnung verbunden. Übernahme zuerst zurücknehmen.",loch.id));
        }
        let [ab, b, hb, hh] = loch.rect;
        if ab < 0.
            || b < 0.
            || hb <= 0.
            || hh <= 0.
            || !loch.rect.iter().all(|v| v.is_finite())
            || ab + hb > l + 1e-7
            || b + hh > h + 1e-7
        {
            return Err(format!("{} · Laibungen, Höhe oder Brüstung fehlen. Vor der Übernahme im Messlauf korrigieren.",loch.id));
        }
        let mut o = if ziel.is_empty() {
            let mut j = w.oeffnungen.len() + 1;
            let name = loop {
                let key = format!("{}-Ö{j}", w.id);
                if !m
                    .waende
                    .iter()
                    .chain(std::iter::once(&w))
                    .any(|w| w.id == key || w.oeffnungen.iter().any(|o| o.id == key))
                    && !m.messbuch.reserviert(&key)
                    && !m
                        .messimporte
                        .iter()
                        .any(|e| e.oeffnungen.values().any(|v| v == &key))
                    && !m.reserviert(&key)
                {
                    break key;
                }
                j += 1;
            };
            Oeffnung {
                id: name,
                art: loch.kind.clone(),
                quelle: if loch.evidence.trim().is_empty() {
                    quelle.clone()
                } else {
                    format!("{quelle} · {}", loch.evidence)
                },
                ..Default::default()
            }
        } else {
            let o = w
                .oeffnungen
                .iter()
                .find(|o| o.id == *ziel)
                .ok_or("Zielöffnung nicht mehr auf der Wand.")?;
            if !o.weiter_in.is_empty()
                || !matches!(loch.kind.as_str(), "Öffnung" | "Fenster" | "Tür")
                || !(loch.kind == "Öffnung" || o.art == loch.kind)
            {
                return Err(
                    "Geschossübergreifende Öffnung oder anderer Öffnungstyp. Bezug einzeln prüfen."
                        .into(),
                );
            }
            if !andere.insert(ziel.clone())
                || info
                    .oeffnungen
                    .iter()
                    .any(|(key, v)| v == ziel && key != &loch.id)
            {
                return Err("Einer Zielöffnung wurde mehr als eine Messung zugewiesen.".into());
            }
            o.clone()
        };
        let vorher = [
            o.ab,
            o.bruestung.unwrap_or_default(),
            o.breite,
            o.hoehe.unwrap_or_default(),
        ];
        let station = if rueckwaerts { l - ab - hb } else { ab };
        o.ab = if achse_neu {
            station.max(0.)
        } else {
            w.station(va) + station
        };
        o.breite = hb;
        o.bruestung = Some(b);
        o.hoehe = Some(hh);
        if !loch.confirmed {
            if !ziel.is_empty() {
                return Err(
                    "Eine bestehende Öffnung erst nach Prüfung des Randes im Messlauf ändern."
                        .into(),
                );
            }
            o.offen
                .push("Rand und Brüstung am Original und vor Ort prüfen.".into());
        }
        let rect = [o.ab, b, hb, hh];
        info.oeffnungen.insert(loch.id.clone(), o.id.clone());
        if ziel.is_empty() {
            protokoll.push(format!("{} neu · {}", o.id, rueckgabe::masse(rect)));
            w.oeffnungen.push(o);
        } else {
            let slot = w
                .oeffnungen
                .iter_mut()
                .find(|o| o.id == *ziel)
                .ok_or("Zielöffnung fehlt.")?;
            let meldung = if slot.bruestung.is_some() && slot.hoehe.is_some() {
                rueckgabe::differenz(vorher, rect)
            } else {
                format!("Offene Maße ergänzen · {}", rueckgabe::masse(rect))
            };
            protokoll.push(format!("{} aktualisieren · {meldung}", o.id));
            *slot = o;
        }
    }
    if !i.proof.unresolved.is_empty() {
        hinweise.push(format!(
            "{} Sichtlücken nicht als Öffnung übernommen. Nachaufnahme am Messobjekt prüfen.",
            i.proof.unresolved.len()
        ));
    }
    if w.oeffnungen.len() > a.oeffnungen.len() {
        hinweise.push("Nicht ausgewählte vorhandene Öffnungen bleiben an ihrer bisherigen Wandstation erhalten.".into());
    }
    for anderes in m
        .waende
        .iter()
        .filter(|v| v.id != w.id && v.ebene == w.ebene && v.staffel == w.staffel)
    {
        let punkt = |p: Punkt| dist(p, w.punkt(w.station(p)));
        let a = w.station(anderes.a);
        let b = w.station(anderes.b);
        let laenge = a.max(b).min(w.laenge()) - a.min(b).max(0.);
        if punkt(anderes.a).max(punkt(anderes.b)) <= r.limit
            && laenge > 0.8 * anderes.laenge().min(w.laenge())
        {
            return Err(format!(
                "Mehrfachkante mit {} · Bestehende Wand als Ziel wählen.",
                anderes.id
            ));
        }
    }
    if let Some(alt) = &info.vorher {
        if *alt == w && letzte(m, &i.id).is_some_and(|e| e.stand == info.stand) {
            return Err("Dieser Messstand ist schon übernommen.".into());
        }
        if *alt == w && protokoll.len() <= 1 {
            return Err("Achse, Maße oder mindestens eine Öffnung auswählen.".into());
        }
        let slot = m
            .waende
            .iter_mut()
            .find(|v| v.id == alt.id)
            .ok_or("Wand fehlt.")?;
        *slot = w;
    } else {
        m.waende.push(w);
    }
    Ok(())
}

fn platte(
    m: &mut Modell,
    i: &Item,
    r: &Run,
    a: &Auswahl,
    ebene: usize,
    info: &mut Import,
    protokoll: &mut Vec<String>,
) -> Resultat<()> {
    if !a.oeffnungen.is_empty() || !i.holes.is_empty() {
        return Err(
            "Deckenaussparungen separat prüfen. Keine Vereinfachung zu einer geschlossenen Platte."
                .into(),
        );
    }
    let [x, y, z, theta, l, h, t] = i.geom;
    if !a.platte_oben && t <= 0. {
        return Err("Von der gemessenen Unterkante zur Oberkante fehlt die Dicke.".into());
    }
    let ok = if a.platte_oben { z } else { z + t };
    let (s, c) = theta.to_radians().sin_cos();
    let kontur = vec![
        [x, y],
        [x + l * c, y + l * s],
        [x + l * c - h * s, y + l * s + h * c],
        [x - h * s, y + h * c],
    ];
    let neu = a.ziel.is_empty();
    if neu {
        info.wand = format!("Platte {}", i.id);
    }
    for f in &m.flaechen {
        if (!neu && f.name == info.wand) || f.ebene != ebene || f.staffel != a.staffel {
            continue;
        }
        if f.name == info.wand
            || ((f.z + m.dz(&f.staffel) - ok).abs() <= r.limit
                && kontur
                    .iter()
                    .all(|p| f.kontur.iter().any(|q| dist(*p, *q) <= r.limit)))
        {
            return Err(format!(
                "Deckungsgleiche Fläche {} vorhanden. Zuordnung prüfen.",
                f.name
            ));
        }
    }
    let platte = Flaeche {
        name: info.wand.clone(),
        ebene,
        staffel: a.staffel.clone(),
        kontur,
        z: ok - m.dz(&a.staffel),
        dicke: (t > 0.).then_some(t),
        quelle: quelle(i, r),
    };
    if neu {
        m.flaechen.push(platte);
    } else {
        let ziel = m
            .flaechen
            .iter_mut()
            .find(|f| f.name == info.wand)
            .ok_or("Frühere Platte nicht mehr vorhanden.")?;
        if ziel.ebene != ebene
            || ziel.staffel != a.staffel
            || ziel.dicke.is_some() && t <= 0.
            || ziel.kontur.len() != 4
            || !m
                .messimporte
                .iter()
                .any(|q| q.objekt == i.id && !q.zurueckgenommen && q.platte && q.wand == a.ziel)
        {
            return Err("Diese Fläche lässt sich nicht verlustfrei durch den Umriss des Messlaufs ersetzen.".into());
        }
        info.platte_vorher = Some(ziel.clone());
        *ziel = platte;
    }
    protokoll.push(format!(
        "{} · Oberkante {ok:.3} m · Spannweiten {l:.3} × {h:.3} m",
        info.wand
    ));
    Ok(())
}

pub(crate) fn zurueck(m: &Modell, index: usize) -> Resultat<Modell> {
    let i = m
        .messimporte
        .get(index)
        .ok_or("Zuordnung nicht mehr vorhanden.")?;
    if i.zurueckgenommen
        || m.messimporte[index + 1..]
            .iter()
            .any(|e| !e.zurueckgenommen && e.wand == i.wand && e.platte == i.platte)
    {
        return Err("Zunächst spätere Übernahmen am selben Bauteil zurücknehmen.".into());
    }
    if im_modell(m, i).as_deref() != Some(i.stand_zeichnung.as_str()) {
        return Err("Das Bauteil wurde weiterbearbeitet. Die Rücknahme würde spätere Änderungen überschreiben.".into());
    }
    let mut neu = m.clone();
    if i.platte {
        let k = m
            .flaechen
            .iter()
            .position(|v| v.name == i.wand)
            .ok_or("Platte fehlt.")?;
        if let Some(frueher) = &i.platte_vorher {
            neu.flaechen[k] = frueher.clone();
        } else {
            neu.flaechen.remove(k);
        }
    } else {
        let k = m
            .waende
            .iter()
            .position(|w| w.id == i.wand)
            .ok_or("Wand fehlt.")?;
        if m.waende[k].fixiert {
            return Err("Die Wand ist fixiert.".into());
        }
        if let Some(alt) = &i.vorher {
            halte_anschluss(m, &m.waende[k], alt)?;
            neu.waende[k] = alt.clone();
        } else {
            neu.waende.remove(k);
        }
    }
    neu.messimporte[index].zurueckgenommen = true;
    neu.pruefen()?;
    neu.schutz_oben(m)?;
    crate::atelier::zeichnung::massfolgen(m, &neu)?;
    Ok(neu)
}

// Nur auf ausdrücklichen Abruf. Ohne Unsicherheiten des Instruments und
// ohne getrennten Kontrollbeleg gibt es aus der Zeichnung keinen Prüfstatus.
impl Survey {
    pub(crate) fn messwerte(
        &self,
        m: &Modell,
        z: &Ziel,
    ) -> Resultat<(messbuch::Beleg, Vec<messbuch::Werte>)> {
        use messbuch::{Methode, Werte};
        let name = z
            .wand()
            .ok_or("Dieses Maß hat keinen zugeordneten Wandlauf.")?;
        let w = m
            .waende
            .iter()
            .find(|w| w.id == name)
            .ok_or("Wand nicht mehr vorhanden.")?;
        let a = m
            .messimporte
            .iter()
            .rev()
            .find(|a| !a.zurueckgenommen && !a.platte && a.wand == name)
            .ok_or("Der Wand ist kein Messlauf zugeordnet.")?;
        let i = self
            .items
            .iter()
            .find(|i| i.id == a.objekt)
            .ok_or("Das Messobjekt wurde inzwischen zurückgenommen.")?;
        let r = self.runs.get(&i.run).ok_or("Messlauf fehlt.")?;
        if a.stand != stand(i) || im_modell(m, a).as_deref() != Some(a.stand_zeichnung.as_str()) {
            return Err(
                "Messlauf oder Zeichnung geändert. Vor dem Laden unter Übergabe neu vergleichen."
                    .into(),
            );
        }
        nutzbar(i, r)?;
        nachweis_pruefen(self, i)?;
        let mut b = messbuch::Beleg {
            methode: Methode::Rekonstruktion,
            quelle: format!("{} · {}", i.id, i.run),
            grenze_mm: Some(r.limit * 1000.),
            notiz: format!("{} · {}", a.bezug, r.witness),
            ..Default::default()
        };
        let mut output = vec![Werte::default(); z.namen().len()];
        match z {
            Ziel::Wand(_) => {
                if let Some(f) = &r.field {
                    b.quelle = f.kennung().to_owned();
                    b.methode = Methode::Feld;
                }
                b.kontrolle = i.proof.reference.clone();
                for (n, v) in output.iter_mut().enumerate() {
                    v.messung = Some(i.source.geom[4 + n]);
                    if !b.kontrolle.trim().is_empty() && i.proof.measured[n] > 0. {
                        v.kontrolle = Some(i.proof.measured[n]);
                    }
                }
            }
            Ziel::Dicke(_) => {
                if i.geom[6] <= 0. || i.proof.depth_ref.trim().is_empty() {
                    return Err("Die Dicke ist nicht belegt.".into());
                }
                b.quelle = i.proof.depth_ref.clone();
                b.kontrolle = i.proof.depth_control.clone();
                output[0].messung = Some(i.geom[6]);
                if !b.kontrolle.trim().is_empty() && i.proof.measured[2] > 0. {
                    output[0].kontrolle = Some(i.proof.measured[2]);
                }
            }
            Ziel::Lage(_) => {
                let f = r.field.as_ref().ok_or(
                    "Bei eingepassten Aufnahmen die Endpunkte separat im Gelände kontrollieren.",
                )?;
                let (ma, ko, ref1, ref2) = f.lagewerte()?;
                let (a, bis) = achse(i);
                if i.proof.reversed
                    || (w.b[0] - w.a[0]) * (bis[0] - a[0]) + (w.b[1] - w.a[1]) * (bis[1] - a[1])
                        <= 0.
                {
                    return Err("Die gemessene Vorderkante liegt in Gegenrichtung. Seiten und Endpunkte separat prüfen.".into());
                }
                b.quelle = ref1.into();
                b.kontrolle = ref2.into();
                b.methode = Methode::Feld;
                for k in 0..6 {
                    output[k] = Werte {
                        messung: Some(ma[k]),
                        kontrolle: Some(ko[k]),
                    };
                }
            }
            Ziel::Oeffnung(_, id) => {
                let quelle = a
                    .oeffnungen
                    .iter()
                    .find_map(|(k, v)| (v == id).then_some(k))
                    .ok_or("Diese Öffnung ist keinem Messobjekt zugeordnet.")?;
                let h = i
                    .holes
                    .iter()
                    .find(|v| v.id == *quelle)
                    .ok_or("Die gemessene Öffnung fehlt.")?;
                if !h.evidence.trim().is_empty() {
                    b.quelle = h.evidence.clone();
                }
                b.kontrolle = h.control.reference.clone();
                let (start, ende) = achse(i);
                let vorwaerts = w.station(ende) > w.station(start);
                let umrechnen = |ab: f64, breite: f64| {
                    if vorwaerts {
                        w.station(start) + ab
                    } else {
                        w.station(start) - ab - breite
                    }
                };
                for (k, v) in output.iter_mut().enumerate() {
                    v.messung = Some(if k == 0 {
                        umrechnen(h.rect[0], h.rect[2])
                    } else {
                        h.rect[k]
                    });
                    if !b.kontrolle.trim().is_empty() {
                        v.kontrolle = h.control.measured[k];
                    }
                }
                if let Some(ab) = output[0].kontrolle {
                    output[0].kontrolle = h.control.measured[2].and_then(|breite| {
                        if h.control.from_end && i.proof.measured[0] <= 0. {
                            return None;
                        }
                        let station = if h.control.from_end {
                            i.proof.measured[0] - ab - breite
                        } else {
                            ab
                        };
                        Some(umrechnen(station, breite))
                    });
                }
            }
            _ => return Err("Keine passende Messreihe.".into()),
        }
        if i.proof.tolerance > 0. {
            b.grenze_mm = Some((r.limit.min(i.proof.tolerance)) * 1000.);
        }
        Ok((b, output))
    }
}
