//! Fachlicher Abgleich vor dem PLAN-Eingang. Alle Koordinaten in Metern.
//! Dieselbe Prüfung liefert Vorschau, lokalen Änderungsbericht und Exportsperren.
use super::*;
use crate::plan::Bauteil;
use crate::sprache::{durch, satz, Sprache};

const EPS: f64 = 1e-8;

#[derive(Clone, Copy, Debug)]
pub(super) struct Achse {
    pub a: [f64; 2],
    pub b: [f64; 2],
}

fn abstand(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Achse {
    pub fn aufmass([x, y, _, winkel, breite, _, dicke]: [f64; 7]) -> Self {
        let (s, c) = winkel.to_radians().sin_cos();
        let a = [x - s * dicke / 2., y + c * dicke / 2.];
        Self {
            a,
            b: [a[0] + breite * c, a[1] + breite * s],
        }
    }

    pub fn plan(w: &Bauteil) -> Self {
        Self {
            a: [w.a.x, w.a.y],
            b: [w.b.x, w.b.y],
        }
    }

    // scanimport::insert prüft beide Richtungen mit streng weniger als 1 mm.
    pub fn gleich(self, other: Self) -> bool {
        (abstand(self.a, other.a) < 0.001 && abstand(self.b, other.b) < 0.001)
            || (abstand(self.a, other.b) < 0.001 && abstand(self.b, other.a) < 0.001)
    }

    // Kurze Treffer und kreuzende Wände sind keine hinreichenden Dubletten.
    // Beide Enden der tatsächlichen Überdeckung müssen im Toleranzband liegen.
    fn ueberlagert(self, other: Self, grenze: f64) -> bool {
        let l = abstand(self.a, self.b);
        let m = abstand(other.a, other.b);
        if l <= EPS || m <= EPS || !grenze.is_finite() || grenze <= 0. {
            return false;
        }
        let [dx, dy] = [(self.b[0] - self.a[0]) / l, (self.b[1] - self.a[1]) / l];
        let lokal = |[x, y]: [f64; 2]| {
            let (x, y) = (x - self.a[0], y - self.a[1]);
            (dx * x + dy * y, dx * y - dy * x)
        };
        let (u, a) = lokal(other.a);
        let (v, b) = lokal(other.b);
        let (links, rechts) = (u.min(v).max(0.), u.max(v).min(l));
        if rechts - links <= 0.8 * l.min(m) || (b - a).abs() > 0.035 * m || (v - u).abs() <= EPS {
            return false;
        }
        [links, rechts]
            .iter()
            .all(|s| (a + (b - a) * (s - u) / (v - u)).abs() <= grenze)
    }

    fn text(self) -> String {
        format!(
            "A ({:.4}, {:.4}) → B ({:.4}, {:.4}) m",
            self.a[0], self.a[1], self.b[0], self.b[1]
        )
    }
}

/// Die Mitte liegt auf der PLAN-Achse. Eine umgekehrte Anschlagrichtung
/// vertauscht a und b der Öffnung, niemals ihre Station.
pub(super) fn bestand(w: &Bauteil, o: &Bauteil, p: &Plan) -> Resultat<[f64; 4]> {
    let len = w.laenge();
    if len <= EPS || o.bezug.as_deref() != Some(w.token.as_str()) || w.geschoss != o.geschoss {
        return Err(format!("{} · Wandbezug fehlt.", o.token));
    }
    let dx = (w.b.x - w.a.x) / len;
    let dy = (w.b.y - w.a.y) / len;
    let mx = (o.a.x + o.b.x) / 2. - w.a.x;
    let my = (o.a.y + o.b.y) / 2. - w.a.y;
    let width = o.laenge();
    if [o.a, o.b]
        .iter()
        .any(|pt| ((pt.y - w.a.y) * dx - (pt.x - w.a.x) * dy).abs() > 0.001)
    {
        return Err(format!(
            "{} · Laibung liegt außerhalb der PLAN-Achse.",
            o.token
        ));
    }
    let sill = p
        .laibungen
        .get(&o.token)
        .and_then(|v| v.1)
        .filter(|s| s.is_finite() && *s >= 0.)
        .ok_or_else(|| format!("{} · Brüstung im PLAN-Stand offen.", o.token))?;
    let rect = [mx * dx + my * dy - width / 2., sill, width, o.hoehe];
    if !passt(rect, w.laenge(), w.hoehe) || (o.art == "Tür" && sill != 0.) {
        return Err(format!("{} · Vorhandene Öffnung in PLAN prüfen.", o.token));
    }
    Ok(rect)
}

fn passt([x, z, b, h]: [f64; 4], breite: f64, hoehe: f64) -> bool {
    [x, z, b, h].iter().all(|n| n.is_finite())
        && x >= -EPS
        && z >= 0.
        && b > 0.
        && h > 0.
        && x + b <= breite + EPS
        && z + h <= hoehe + EPS
}

pub(super) fn schnitt(a: [f64; 4], b: [f64; 4]) -> bool {
    (0..2).all(|n| a[n].max(b[n]) + EPS < (a[n] + a[n + 2]).min(b[n] + b[n + 2]))
}

pub(super) fn masse(r: [f64; 4]) -> String {
    masse_fuer(r, Sprache::De)
}
pub(super) fn masse_fuer(r: [f64; 4], sprache: Sprache) -> String {
    satz!(
        sprache,
        "Station {:.4} · links {:.4} · Brüstung {:.4} · {:.4} × {:.4} m",
        r[0] + r[2] / 2.,
        r[0],
        r[1],
        r[2],
        r[3]
    )
}

pub(super) fn differenz(alt: [f64; 4], neu: [f64; 4]) -> String {
    differenz_fuer(alt, neu, Sprache::De)
}
pub(super) fn differenz_fuer(alt: [f64; 4], neu: [f64; 4], sprache: Sprache) -> String {
    let [l, s, b, h] = std::array::from_fn(|k| (neu[k] - alt[k]) * 1000.);
    satz!(
        sprache,
        "Δ links {l:+.2} · Brüstung {s:+.2} · Breite {b:+.2} · Höhe {h:+.2} mm"
    )
}

pub(super) fn wandtext_fuer(g: [f64; 7], sprache: Sprache) -> String {
    let d = if g[6] > 0. {
        format!("{:.4} m", g[6])
    } else {
        durch("offen", sprache).into()
    };
    let achse = if g[6] > 0. {
        Achse::aufmass(g).text()
    } else {
        durch("Achse offen", sprache).into()
    };
    satz!(
        sprache,
        "{achse} · Fuß {:+.4} · Länge {:.4} · Höhe {:.4} m · Dicke {d}",
        g[2],
        g[4],
        g[5]
    )
}

#[derive(Default)]
pub(super) struct Vergleich {
    pub zeilen: Vec<String>,
    pub fehler: Vec<String>,
    pub aenderung: bool,
}

impl Vergleich {
    pub fn zeigen(&self, ui: &mut Ui) {
        for s in &self.zeilen {
            ui.label(s.as_str());
        }
        for s in &self.fehler {
            ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(s));
        }
        if self.fehler.is_empty() && !self.aenderung {
            ui.label(crate::sprache::t(
                "Die CAD-Geometrie stimmt mit PLAN überein.",
            ));
        }
    }
}

// Alle Mess- und Exportnachweise behalten die Sprache des Vertrags. Nur
// die unmittelbar angezeigte Vorschau verwendet die Sprache des Fensters.
pub(super) fn vergleich(i: &Item, p: &Plan) -> Vergleich {
    vergleich_fuer(i, p, Sprache::De)
}
pub(super) fn vergleich_anzeigen(ui: &mut Ui, i: &Item, p: &Plan) {
    vergleich_fuer(i, p, crate::sprache::aktiv()).zeigen(ui);
}
fn vergleich_fuer(i: &Item, p: &Plan, sprache: Sprache) -> Vergleich {
    let mut res = Vergleich::default();
    let [_, _, _, _, l, h, d] = i.geom;
    if i.kind != "Wand" {
        res.fehler
            .push("PLAN übernimmt in diesem Auftrag nur Wände.".into());
        return res;
    }
    if i.target.is_empty() {
        res.zeilen
            .push(satz!(sprache, "{} · Neue Wand · {}", i.level, i.id));
        res.aenderung = true;
    } else {
        res.zeilen.push(satz!(
            sprache,
            "{} · {} → PLAN-Wand {}",
            i.level,
            i.id,
            i.target
        ));
    }
    res.zeilen.push(satz!(
        sprache,
        "Entwurf · {} · {}",
        wandtext_fuer(i.geom, sprache),
        if i.proof.reversed {
            durch("gewendet, Stationen gespiegelt", sprache)
        } else {
            durch("Messrichtung", sprache)
        }
    ));
    if d <= 0. || l <= 0. || h <= 0. || !i.geom.iter().all(|n| n.is_finite()) {
        res.fehler.push(
            "Wandmaße einschließlich Dicke belegen. Ohne Dicke ist der Achsvergleich offen.".into(),
        );
    }
    if !i.target.is_empty() && p.formen.contains_key(&i.target) {
        res.fehler
            .push("BIM-10 · Profilwand nur im Profilvergleich prüfen.".into());
        return res;
    }
    let alt = review::wall(i, p);
    if alt.is_none() && !i.target.is_empty() {
        res.fehler
            .push(format!("Ziel {} fehlt im gewählten Geschoss.", i.target));
    }
    let achse = Achse::aufmass(i.geom);
    if let Some(w) = alt {
        let vor = Achse::plan(w);
        res.zeilen.push(satz!(
            sprache,
            "PLAN · {} · Länge {:.4} · Höhe {:.4} · Dicke {:.4} m",
            vor.text(),
            w.laenge(),
            w.hoehe,
            w.dicke
        ));
        if d > 0. {
            let da = abstand(achse.a, vor.a);
            let db = abstand(achse.b, vor.b);
            let delta = [l - w.laenge(), h - w.hoehe, d - w.dicke];
            res.zeilen.push(satz!(sprache,"Achse Δ {:.3}° · Weg A {:.2} · B {:.2} mm · Δ Länge {:+.2} · Höhe {:+.2} · Dicke {:+.2} mm",
                review::axis_angle(i,w),da*1000.,db*1000.,delta[0]*1000.,delta[1]*1000.,delta[2]*1000.));
            // Die Z-Abweichung wird geprüft, PLAN setzt den Fuß selbst am Geschoss.
            res.aenderung = da > EPS || db > EPS || delta.iter().any(|d| d.abs() > EPS);
        }
        if w.laenge() <= EPS || review::axis_angle(i, w).abs() >= 90. {
            res.fehler.push(
                "Wandrichtung abgleichen. Eine gegenläufige Achse verschiebt die Stationen.".into(),
            );
        }
    }
    if d > 0. {
        for w in p.teile.iter().filter(|w| {
            w.art == "Wand" && w.token != i.target && p.ebenen.get(w.geschoss) == Some(&i.level)
        }) {
            let andere = Achse::plan(w);
            if achse.gleich(andere) || achse.ueberlagert(andere, i.proof.tolerance) {
                res.fehler.push(format!("Mögliche Dublette mit PLAN-Wand {}. Bezug und Messlage prüfen. Keine automatische Zuordnung.",w.token));
            }
        }
    }
    let mut belegt = Vec::new();
    let mut ziele = BTreeSet::new();
    for o in &i.holes {
        let id = &o.id;
        let art = &o.kind;
        if !matches!(art.as_str(), "Fenster" | "Tür")
            || !o.confirmed
            || o.evidence.trim().is_empty()
            || !passt(o.rect, l, h)
            || o.rect[0] < 0.
            || (art == "Tür" && o.rect[1] != 0.)
        {
            res.fehler.push(format!("{id} · Typ, Sichtbeleg, Grenzen und Bestätigung prüfen. Türen müssen am Fuß beginnen."));
        }
        let ziel = if o.target.is_empty() {
            durch("neu", sprache)
        } else {
            o.target.as_str()
        };
        res.zeilen.push(format!(
            "{} {id} → {ziel} · {}",
            durch(art, sprache),
            masse_fuer(o.rect, sprache)
        ));
        if o.target.is_empty() {
            res.aenderung = true;
        } else if !ziele.insert(o.target.as_str()) {
            res.fehler
                .push(format!("{id} · Ziel {} ist doppelt belegt.", o.target));
        } else if let Some((w, t)) =
            alt.zip(review::children(p, &i.target).find(|t| t.token == o.target && t.art == *art))
        {
            match bestand(w, t, p) {
                Ok(r) => {
                    res.zeilen.push(format!(
                        "PLAN {} · {} · {}",
                        t.token,
                        masse_fuer(r, sprache),
                        differenz_fuer(r, o.rect, sprache)
                    ));
                    res.aenderung |= (0..4).any(|k| (o.rect[k] - r[k]).abs() > EPS);
                }
                Err(e) => res.fehler.push(e),
            }
        } else {
            res.fehler.push(format!(
                "{id} · Ziel {} fehlt, gehört zu einer anderen Wand oder ist vom falschen Typ.",
                o.target
            ));
        }
        belegt.push((id.clone(), o.rect));
    }
    if let Some(w) = alt {
        for o in review::children(p, &i.target).filter(|o| !ziele.contains(o.token.as_str())) {
            match bestand(w, o, p) {
                Err(e) => res.fehler.push(e),
                Ok(r) => {
                    let station = r[0] + r[2] / 2.;
                    let (s, c) = i.geom[3].to_radians().sin_cos();
                    let lage = if d > 0. {
                        satz!(
                            sprache,
                            " · neue Mitte ({:.4}, {:.4}) m",
                            achse.a[0] + station * c,
                            achse.a[1] + station * s
                        )
                    } else {
                        String::new()
                    };
                    res.zeilen.push(satz!(
                        sprache,
                        "{} · bleibt an der bisherigen Station · {}{lage}",
                        format!("{} · {}", durch(&o.art, sprache), o.token),
                        masse_fuer(r, sprache)
                    ));
                    if !passt(r, l, h) {
                        res.fehler.push(format!("{} passt nach der Änderung nicht mehr in die Wand. Wandmaß prüfen oder die Öffnung ausdrücklich zuordnen.",o.label()));
                    }
                    belegt.push((o.token.clone(), r));
                }
            }
        }
    }
    for (n, (id, a)) in belegt.iter().enumerate() {
        for (anderes, b) in &belegt[..n] {
            if schnitt(*a, *b) {
                res.fehler.push(format!("Öffnungen {id} und {anderes} überlagern sich. Bestehende Öffnungen bleiben ohne Zuordnung erhalten."));
            }
        }
    }
    res
}

impl Survey {
    pub(super) fn plan_pruefung(&self, p: &Plan, req: &Value, fokus: &Focus) -> Resultat<String> {
        use std::fmt::Write as _;
        let mut anzahl = 0;
        let mut wirksam = false;
        let mut vorher = Vec::<(&str, &str, Achse)>::new();
        let mut ids = BTreeSet::new();
        let mut bericht = String::new();
        for i in self.items.iter().filter(|i| i.accepted) {
            anzahl += 1;
            if anzahl > 10_000 {
                return Err("PLAN akzeptiert höchstens 10 000 Wände je Auftrag.".into());
            }
            fokus.cad(p, i, req)?;
            i.plan_ready(p)?;
            for id in std::iter::once(&i.id).chain(i.holes.iter().map(|o| &o.id)) {
                if id.trim().is_empty() || !ids.insert(id.as_str()) {
                    return Err(format!("{} · Leere oder doppelte Objektkennung.", i.id));
                }
            }
            let teil = self.plan_teil(i)?;
            let achse = Achse::aufmass(teil.geom);
            if let Some((_, id, _)) = vorher
                .iter()
                .find(|(ebene, _, a)| *ebene == i.level.as_str() && achse.gleich(*a))
            {
                return Err(format!(
                    "{} und {id} · dieselbe Wandachse in der Auswahl.",
                    i.id
                ));
            }
            vorher.push((&i.level, &i.id, achse));
            let v = vergleich(&teil, p);
            if let Some(f) = v.fehler.first() {
                return Err(format!("{} · {f}", i.id));
            }
            wirksam |= v.aenderung;
            let _ = writeln!(bericht, "\n{}", v.zeilen.join("\n"));
            for o in &i.holes {
                if let Some(z) = self.zurueckgestellt.get(&o.id) {
                    let _ = writeln!(bericht, "{} · lokal zurückgestellt · {}", o.id, z.grund);
                }
            }
        }
        if anzahl == 0 {
            return Err("Geprüfte Wände auswählen.".into());
        }
        if !wirksam {
            return Err("Alle Wand- und Öffnungsmaße stimmen mit PLAN überein. Kein CAD-Änderungsvorschlag.".into());
        }
        Ok(bericht)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Pt;

    #[test]
    fn achse_bestand_und_nicht_genannte_oeffnungen() {
        let mut p = Plan::beispiel();
        p.teile.clear();
        p.hoehen
            .geschosse
            .resize_with(p.ebenen.len(), Default::default);
        p.hoehen.geschosse[0].storey = Some("stock".into());
        for (id, art, a, b, hoehe, parent) in [
            ("W", "Wand", 0., 6., 3., None),
            ("F", "Fenster", 5., 4., 1.4, Some("W")),
        ] {
            p.teile.push(Bauteil {
                token: id.into(),
                art: art.into(),
                geschoss: 0,
                a: Pt { x: 1., y: a },
                b: Pt { x: 1., y: b },
                hoehe,
                dicke: 0.2,
                bezug: parent.map(str::to_owned),
            });
        }
        p.laibungen.insert("F".into(), (2, Some(0.9)));
        let mut i = Item {
            id: "S".into(),
            level: p.ebenen[0].clone(),
            kind: "Wand".into(),
            accepted: true,
            geom: [1.1, 0., 0., 90., 6., 3., 0.2],
            ..Default::default()
        };
        i.proof.tolerance = 0.005;
        assert!(vergleich(&i, &p)
            .fehler
            .iter()
            .any(|e| e.contains("Dublette")));
        let mut gedreht = i.clone();
        review::turn(&mut gedreht);
        assert!(vergleich(&gedreht, &p)
            .fehler
            .iter()
            .any(|e| e.contains("Dublette")));
        i.target = "W".into();
        let same = vergleich(&i, &p);
        assert!(same.fehler.is_empty() && !same.aenderung);
        assert!(same.zeilen.iter().any(|s| s.contains("4.5000")));
        Sprache::En.aktivieren();
        let v = vergleich_fuer(&i, &p, crate::sprache::aktiv());
        assert_eq!(v.aenderung, same.aenderung);
        assert_eq!(v.fehler, same.fehler);
        assert!(v
            .zeilen
            .iter()
            .any(|s| s.contains("4.5000") && s.contains("0.9000")));
        assert_eq!(vergleich(&i, &p).zeilen, same.zeilen);
        Sprache::De.aktivieren();

        i.geom[4] = 4.9;
        assert!(vergleich(&i, &p)
            .fehler
            .iter()
            .any(|e| e.contains("passt nach")));
        i.geom[4] = 6.;
        i.holes.push(Hole {
            id: "Ö".into(),
            kind: "Fenster".into(),
            rect: [4.1, 0.9, 1., 1.4],
            confirmed: true,
            evidence: "Synthetische Messung".into(),
            ..Default::default()
        });
        assert!(vergleich(&i, &p)
            .fehler
            .iter()
            .any(|e| e.contains("überlagern")));
        i.holes[0].target = "F".into();
        // Verdeckte Brüstung, Öffnungsachse von 5 m nach 4 m.
        let mut verdeckt = i.clone();
        verdeckt.holes[0].target.clear();
        assert!(verdeckt.plan_window(0, &p, "W").is_err());
        verdeckt = verdeckt.plan_window(0, &p, "F").unwrap().0;
        let mut nachbar = i.holes[0].clone();
        nachbar.id = "Nachbar".into();
        nachbar.target.clear();
        nachbar.rect[0] = 1.;
        verdeckt.holes.push(nachbar.clone());
        verdeckt.holes[0].rect[1] = 0.;
        verdeckt.holes[0].confirmed = false;
        verdeckt.holes[0].control.from_end = true;
        verdeckt.holes[0].control.measured[0] = Some(0.9);
        verdeckt.holes[0].sill = Some(Default::default());
        let mobil = mobil::Mobil::default();
        assert!(verdeckt.sill_preview(0, &mobil, None, &p).is_err());
        let read = |id: &str, mm| feld::Reading {
            source: id.into(),
            mm: Some(mm),
            sigma: Some(1.),
            mobile: None,
        };
        verdeckt.holes[0].sill = Some(feld::Pair {
            value: read("L1", 900.),
            control: read("L2", 902.),
        });
        let (mut measured, _) = verdeckt.sill_preview(0, &mobil, None, &p).unwrap();
        assert_eq!(measured.holes[0].rect, i.holes[0].rect);
        assert_eq!(measured.holes[0].target, "F");
        assert_eq!(measured.geom, i.geom);
        assert_eq!(measured.holes[1], nachbar);
        assert_eq!(measured.holes[0].control.measured[0], Some(0.9));
        assert!(!measured.accepted && !measured.holes[0].confirmed);
        assert!(!vergleich(&measured, &p).fehler.is_empty());
        measured.holes[0]
            .sill_check(measured.proof.tolerance)
            .unwrap();
        measured.holes[0].confirmed = true;
        assert!(vergleich(&measured, &p).fehler.is_empty());

        // Nur das nachgemessene Fenster und seine Wand gehen in die synthetische Teilmenge.
        let mut pkg: Value = serde_json::from_slice(include_bytes!(
            "../../beispiele/Synthetisch/survey.candidates.json"
        ))
        .unwrap();
        let w = &mut pkg["result"]["payload"]["items"][0];
        w["geom"] = json!(measured.geom);
        w["target"] = json!(measured.target);
        w["level"] = json!(measured.level);
        let window = &measured.holes[0];
        w["holes"][0]["rect"] = json!(window.rect);
        w["holes"][0]["target"] = json!(window.target);
        w["holes"][0]["confirmed"] = json!(window.confirmed);
        w["holes"][0]["sill"] = json!(window.sill);
        let issued = protokoll::Ausgabe::aus_paket(&pkg, "Test").unwrap();
        let mut receipt: Value = serde_json::from_slice(include_bytes!(
            "../../beispiele/Synthetisch/survey.receipt.json"
        ))
        .unwrap();
        receipt["candidateHash"] = json!(issued.inhalt);
        receipt["objects"][0]["token"] = json!(measured.target);
        receipt["objects"][1]["token"] = json!(window.target);
        let mut saved = Plan::beispiel();
        saved.teile = std::mem::take(&mut p.teile);
        saved.laibungen = p.laibungen.clone();
        saved.bezug.projekt_id = "Test".into();
        saved.raumkennung = "Modell".into();
        saved.bezug.digest = "e".repeat(64);
        saved.teile[1].a.y = 5.1;
        saved.teile[1].b.y = 4.1;
        let mut history = Survey::default();
        for (rev, state) in [("R2", "applied"), ("R3", "changed"), ("R4", "undone")] {
            saved.bezug.revision = rev.into();
            receipt["currentRevisionId"] = json!(rev);
            receipt["currentSnapshotHash"] = json!(planauftrag::snapshot(
                "Test",
                "Modell",
                rev,
                &saved.bezug.digest
            ));
            if state == "changed" {
                saved.laibungen.insert("F".into(), (2, Some(0.94)));
                assert!(history
                    .zuordnen(&issued, &serde_json::to_vec(&receipt).unwrap(), &saved)
                    .is_err());
            }
            if state == "undone" {
                saved.teile[1].a.y = 5.;
                saved.teile[1].b.y = 4.;
                saved.laibungen = p.laibungen.clone();
            }
            receipt["objects"][1]["state"] = json!(state);
            let bytes = serde_json::to_vec(&receipt).unwrap();
            history.zuordnen(&issued, &bytes, &saved).unwrap();
            history.zuordnen(&issued, &bytes, &saved).unwrap();
        }
        p.teile = saved.teile;
        assert_eq!(history.empfang.len(), 3);
        assert_eq!(measured.holes[1], nachbar);
        review::turn(&mut measured);
        assert!((measured.holes[0].rect[0] - 0.9).abs() < 1e-8);
        assert!(!measured.holes[0].control.from_end);
        assert_eq!(measured.holes[0].rect[1], 0.9);
        let v = vergleich(&i, &p);
        assert!(v.fehler.is_empty() && v.aenderung);
        assert!(v.zeilen.iter().any(|s| s.contains("+100.00")));
        let name = json!({"focus":[i.level]});
        let token = json!({"focus":["stock"]});
        assert!(Focus::resolve(&p, &name)
            .unwrap()
            .cad(&p, &i, &name)
            .is_err());
        let focus = Focus::resolve(&p, &token).unwrap();
        let mut s = Survey {
            items: vec![i],
            ..Default::default()
        };
        assert!(s.plan_pruefung(&p, &token, &focus).is_ok());
        s.items[0].holes[0].rect[0] = 4.;
        assert!(s.plan_pruefung(&p, &token, &focus).is_err());
        p.laibungen.clear();
        assert!(vergleich(&s.items[0], &p)
            .fehler
            .iter()
            .any(|e| e.contains("offen")));
    }
}
