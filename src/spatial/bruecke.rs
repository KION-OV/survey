//! Verbindung von Arbeitsmodell, räumlichen Messläufen und Bestandsauftrag.
//! Ein vom Arbeitsmodell abgeleitetes Bauteil bleibt bis zur gesonderten
//! Bestätigung im räumlichen Aufmaß von der Rückgabe ausgeschlossen.
use super::*;
use crate::{
    atelier::{
        abgleich::Eingabe,
        messbuch::{self, Index, Reihe, Ziel},
        Modell, Oeffnung, Wand,
    },
    entwurf,
};
use std::path::Path;
#[cfg(test)]
mod tests;
mod zeichnung;
pub(crate) use zeichnung::{zurueck, Auswahl, Eintrag, Stand};
pub(crate) fn quelle_pruefen(p: &Plan) -> Resultat<()> {
    current(p)
}
pub(super) fn zeichnungsbeleg(i: &Item) -> bool {
    i.source.quality.get("zeichnung").is_some() || i.id.starts_with("Z-")
}
pub(super) fn protokoll(i: &Item) -> String {
    protokoll_fuer(i, crate::sprache::Sprache::De)
}

fn protokoll_fuer(i: &Item, sprache: crate::sprache::Sprache) -> String {
    use crate::sprache::{durch, satz};
    let wort = |s: &'static str| durch(s, sprache);
    use std::fmt::Write;
    let Ok(d) = daten(i) else {
        return String::new();
    };
    let mut text = satz!(
        sprache,
        "Aufmaß {} · Wand {} · Stand {}",
        d.projekt,
        d.wand,
        d.stand
    );
    text.push('\n');
    let _ = writeln!(
        text,
        "{}",
        satz!(
            sprache,
            "Lagebezug {} · {}",
            d.bezug.beleg,
            d.transformation
        )
    );
    for r in &d.reihen {
        let _ = writeln!(text, "{}", r.ziel.titel_fuer(sprache));
        for (k, (p, wert)) in r.werte.iter().zip(&r.zeichnung).enumerate() {
            let (Some(a), Some(b), Some(c)) = (wert, p.messung, p.kontrolle) else {
                continue;
            };
            let beleg = r.fuer(k);
            let f = |v: Option<f64>| {
                v.map(|u| format!("{u:.2}"))
                    .unwrap_or_else(|| wort("offen").into())
            };
            let _=writeln!(text,"{}",satz!(sprache,"{} · Zeichnung {:.4} m · {} {} {:.4} m ± {} mm · Kontrolle {} {:.4} m ± {} mm · Δ Zeichnung {:+.2} / {:+.2} mm · Grenze {} mm",
                wort(r.ziel.namen().get(k).copied().unwrap_or("Maß")),a,wort(beleg.methode.text()),beleg.quelle,b,f(beleg.genauigkeit_mm),beleg.kontrolle,c,f(beleg.kontrollgenauigkeit_mm),(a-b)*1000.,(a-c)*1000.,f(beleg.grenze_mm)));
        }
    }
    for b in &d.bildmasse {
        let diff = d
            .reihen
            .iter()
            .find(|r| r.ziel == b.ziel)
            .and_then(|r| r.zeichnung.get(b.feld))
            .copied()
            .flatten()
            .map_or_else(
                || wort("offen").into(),
                |x| format!("{:+.2} mm", (b.wert - x) * 1000.),
            );
        let status = if b.zurueckgestellt.is_empty() {
            wort("Hinweis").to_string()
        } else {
            satz!(sprache, "zurückgestellt · {}", b.zurueckgestellt)
        };
        let lage = if b.ausserhalb {
            wort(" · außerhalb der Passpunkte")
        } else {
            ""
        };
        let objekt = b.ziel.objekt().unwrap_or_else(|| wort("Bauteil"));
        let name = format!(
            "{} · {}",
            objekt,
            wort(b.ziel.namen().get(b.feld).copied().unwrap_or("Maß"))
        );
        let _=writeln!(text,"{}",satz!(sprache,"Bild {} · {} · Ablesung {:.4} m · Bild minus Modell {} · {}{} · keine unabhängige Messung",b.bild,name,b.wert,diff,status,lage));
    }
    text
}
pub(super) fn zeichnungsobjekt(ui: &mut Ui, p: &Plan, i: &mut Item) {
    use crate::sprache::{aktiv, t};
    ui.label(t("Mit dem Messbuch verknüpft. Änderungen an Maßen und Kontrollen im eigenen Aufmaß vornehmen und die gespeicherte Zeichnung unter Übergabe erneut zuordnen."));
    ui.collapsing(t("Zeichnung, Messbelege und Abweichungen"), |ui| {
        ui.label(protokoll_fuer(i, aktiv()));
    });
    if i.old_base.is_some() {
        ui.colored_label(
            crate::design::WARNUNG,
            t("Neue PLAN-Revision. Koordinaten und Ziele neu zuordnen."),
        );
        i.accepted = false;
        return;
    }
    let vor = i.clone();
    ui.add_enabled_ui(!i.locked, |ui| {
        review::target_ui(ui, i, p);
    });
    ui.label(rueckgabe::wandtext_fuer(i.geom, aktiv()));
    review::height(ui, i, p);
    for h in &mut i.holes {
        ui.push_id(&h.id.clone(), |ui| {
            ui.separator();
            ui.strong(format!(
                "{} · {}",
                t(&h.kind),
                rueckgabe::masse_fuer(h.rect, aktiv())
            ));
            ui.label(crate::sprache::satz!(
                "Messung {} · Kontrolle {}",
                h.evidence,
                h.control.reference
            ));
            ui.checkbox(&mut h.locked, t("Zuordnung fixieren"));
            ui.add_enabled_ui(!h.locked && !i.locked, |ui| {
                review::oeffnungsziel(ui, h, &i.target, p);
                ui.checkbox(&mut h.confirmed, t("Rand und Bezug geprüft"));
            });
        });
    }
    if i.target != vor.target || i.geom != vor.geom || i.holes != vor.holes {
        i.changed();
    }
    ui.checkbox(
        &mut i.checked,
        crate::sprache::t("Abmessungen, Lage und Sperren geprüft"),
    );
    match i.valid(p, false) {
        Ok(()) => {
            ui.checkbox(&mut i.accepted, crate::sprache::t("Für Übergabe auswählen"));
        }
        Err(e) => {
            i.accepted = false;
            ui.label(crate::sprache::meldung(e));
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bezug {
    pub geschoss: String,
    pub beleg: String,
    pub passpunkte: Option<Eingabe>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Nachweis {
    projekt: String,
    stand: String,
    wand: String,
    bezug: Bezug,
    transformation: Value,
    reihen: Vec<Reihe>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bildmasse: Vec<messbuch::bildmass::Bildmass>,
}
#[derive(Clone, Debug)]
struct Einpassung {
    winkel: f64,
    versatz: [f64; 3],
    kontrolle: f64,
    bericht: Value,
}
impl Einpassung {
    fn neu(m: &Modell, w: &Wand, b: &Bezug) -> Resultat<Self> {
        if b.geschoss.trim().is_empty() || b.beleg.trim().is_empty() || b.beleg.len() > 1024 {
            return Err("Zielgeschoss und Beleg für den Koordinatenbezug angeben.".into());
        }
        let Some(p) = &b.passpunkte else {
            return Ok(Self {
                winkel: 0.,
                versatz: [0.; 3],
                kontrolle: 0.,
                bericht: json!({"type":"sameFrame","evidence":b.beleg}),
            });
        };
        if p.geschosse[0] != b.geschoss
            || p.geschosse[1] != m.ebenen[w.ebene].name
            || p.strecke.is_some()
        {
            return Err("Geschosspaar prüfen. Links ist PLAN, rechts das metrische Aufmaß.".into());
        }
        let v = p.rechnen(["m", "m"])?;
        if !v.eingehalten(p.grenze_m) {
            return Err(format!("Einpassung außerhalb der Grenze. Maximaler Passfehler {:.2} mm, Kontrollabweichung {:.2} mm.",v.max_pass*1000.,v.max_kontrolle*1000.));
        }
        Ok(Self {
            winkel: v.winkel,
            versatz: v.versatz,
            kontrolle: v.max_kontrolle.max(v.max_pass),
            bericht: json!({"type":"rigidZUp","angleDeg":v.winkel.to_degrees(),"offsetM":v.versatz,
                "passRmsM":v.rms_pass,"maxCheckM":v.max_kontrolle,"residualsM":v.rest,"scale":1.}),
        })
    }
    fn paar(&self, [x, y, z, u, v, t]: [f64; 6]) -> [f64; 6] {
        let (s, c) = self.winkel.sin_cos();
        let [a, b, d] = self.versatz;
        [
            c * x - s * y + a,
            s * x + c * y + b,
            z + d,
            c * u - s * v + a,
            s * u + c * v + b,
            t + d,
        ]
    }
}
fn werte<const N: usize>(r: &Reihe, kontrolle: bool) -> Resultat<[f64; N]> {
    let mut x = [0.; N];
    if r.werte.len() != N {
        return Err("Die Messreihe hat eine andere Anzahl Maße.".into());
    }
    for (i, p) in r.werte.iter().enumerate() {
        x[i] = if kontrolle { p.kontrolle } else { p.messung }
            .ok_or("Messung oder Kontrolle fehlt.")?;
    }
    Ok(x)
}
fn lagefehler(a: [f64; 6], b: [f64; 6]) -> f64 {
    [0, 3]
        .map(|n| {
            (a[n] - b[n])
                .hypot(a[n + 1] - b[n + 1])
                .hypot(a[n + 2] - b[n + 2])
        })
        .into_iter()
        .fold(0., f64::max)
}
fn id(m: &Modell, w: &Wand) -> String {
    format!("Z-{}", &sha(&(&m.id, &w.id))[..24])
}
fn pruefgrenze(r: &Reihe) -> Resultat<f64> {
    let mut grenze = f64::INFINITY;
    for k in 0..r.werte.len() {
        let g = r
            .fuer(k)
            .grenze_mm
            .filter(|v| v.is_finite() && *v > 0.)
            .ok_or("Prüfgrenze fehlt.")?;
        grenze = grenze.min(g * 0.001);
    }
    Ok(grenze)
}
fn lageunsicherheit(lage: &Reihe, kontrolle: bool) -> Resultat<f64> {
    let mut max = 0_f64;
    for j in [0, 3] {
        let mut u = 0_f64;
        for k in j..j + 3 {
            let b = lage.fuer(k);
            let mm = if kontrolle {
                b.kontrollgenauigkeit_mm
            } else {
                b.genauigkeit_mm
            }
            .ok_or("Unsicherheit der Lage fehlt.")?;
            u = u.hypot(mm * 0.001);
        }
        max = max.max(u);
    }
    Ok(max)
}
fn norm(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn messobjekt(m: &Modell, name: &str, b: &Bezug) -> Resultat<(Run, Item)> {
    m.pruefen()?;
    if m.einheit != "m" {
        return Err("Das Aufmaß braucht einen nachgewiesenen metrischen Maßstab.".into());
    }
    let idx = Index::neu(m);
    let w = idx.wand(name).ok_or("Wand im Aufmaß fehlt.")?;
    if m.dachbindung(w) {
        return Err("Der Wandkopf folgt einem Dach. Das Profil im Soll-Ist-Abgleich prüfen. Es lässt sich nicht durch eine rechteckige Wand ersetzen.".into());
    }
    if m.waende
        .iter()
        .any(|a| a.oeffnungen.iter().any(|o| o.weiter_in == w.id))
    {
        return Err(
            "Geschossübergreifende Öffnung im Wandfuß. Zusammenhängend in der Raumstudie prüfen."
                .into(),
        );
    }
    let wand = idx.gesichert(&Ziel::Wand(name.to_owned()))?;
    let dicke = idx.gesichert(&Ziel::Dicke(name.to_owned()))?;
    let lage = idx.gesichert(&Ziel::Lage(name.to_owned()))?;
    let [x, y, u, v] = messbuch::vorderkante(w).ok_or("Dicke nicht belegt.")?;
    let z = m.wandfuss(w).ok_or("Wandfuß offen.")?;
    let h = m.wandhoehe(w).ok_or("Wandabschluss offen.")?;
    let t = w.dicke.ok_or("Wanddicke offen.")?;
    let pass = Einpassung::neu(m, w, b)?;
    let soll = pass.paar([x, y, z, u, v, z]);
    let mess = pass.paar(werte(lage, false)?);
    let kontroll = pass.paar(werte(lage, true)?);
    let limit = pruefgrenze(lage)?;
    let [u1, u2] = [
        lageunsicherheit(lage, false)?,
        lageunsicherheit(lage, true)?,
    ];
    let fehler = (lagefehler(mess, soll) + u1)
        .max(lagefehler(kontroll, soll) + u2)
        .max(lagefehler(mess, kontroll) + u1 + u2);
    if fehler + pass.kontrolle > limit + 1e-9 {
        return Err(format!("Räumliche Lage samt Unsicherheiten und Einpassung {:.2} mm übersteigt {:.2} mm. Endpunkte erneut aufnehmen.",(fehler+pass.kontrolle)*1000.,limit*1000.));
    }
    let [laenge, hoehe] = werte(wand, false)?;
    let [kl, kh] = werte(wand, true)?;
    let [kt] = werte(dicke, true)?;
    let dist = |a: [f64; 6]| (a[3] - a[0]).hypot(a[4] - a[1]);
    if (dist(mess) - laenge).abs().max((dist(kontroll) - kl).abs())
        > pruefgrenze(wand)?.min(limit) + 1e-9
    {
        return Err("Direkt gemessene Wandlänge und räumliche Vorderkante widersprechen sich. Beide Messungen prüfen.".into());
    }
    let form = nachtrag::Form::aus_zeichnung(
        [mess[0], mess[1], mess[2], mess[3], mess[4], hoehe],
        kontroll,
        &lage.kennung(false),
        &lage.kennung(true),
    );
    let mut reihen = vec![wand.clone(), dicke.clone(), lage.clone()];
    let objekt = id(m, w);
    let mut holes = Vec::new();
    for o in &w.oeffnungen {
        if !matches!(o.art.as_str(), "Fenster" | "Tür") || !o.weiter_in.is_empty() {
            return Err(format!("{} · Nur eindeutig zugeordnete Fenster und Türen innerhalb einer Wand zurückgeben. Sonderform separat prüfen.",o.id));
        }
        let r = idx.gesichert(&Ziel::Oeffnung(name.to_owned(), o.id.clone()))?;
        let kontrollwerte = werte::<4>(r, true)?;
        holes.push(Hole {
            id: format!("{objekt}/O{}", &sha(&o.id)[..16]),
            kind: o.art.clone(),
            evidence: r.kennung(false),
            rect: [
                o.ab,
                o.bruestung.ok_or("Brüstung offen.")?,
                o.breite,
                o.hoehe.ok_or("Öffnungshöhe offen.")?,
            ],
            control: messung::Opening {
                reference: r.kennung(true),
                from_end: false,
                measured: kontrollwerte.map(Some),
            },
            ..Default::default()
        });
        reihen.push(r.clone());
    }
    if let Some(e) = &b.passpunkte {
        let pass = e
            .punkte
            .iter()
            .map(|p| norm(&p.beleg))
            .chain(std::iter::once(norm(&e.hoehenbeleg)))
            .collect::<BTreeSet<_>>();
        if reihen
            .iter()
            .any(|r| (0..r.werte.len()).any(|n| pass.contains(&norm(&r.fuer(n).kontrolle))))
        {
            return Err("Maßkontrolle und Einpassung brauchen getrennte Belege.".into());
        }
    }
    // Pro Maß gilt weiterhin die im Messbuch gespeicherte Grenze. Die
    // zusätzliche gemeinsame Bauteilgrenze darf die Lagegrenze nie aufweiten.
    let toleranz = reihen
        .iter()
        .try_fold(0_f64, |t, r| pruefgrenze(r).map(|g| t.max(g)))?
        .min(limit);
    let beleg = Nachweis {
        projekt: m.id.clone(),
        stand: sha(m),
        wand: w.id.clone(),
        bezug: b.clone(),
        transformation: pass.bericht,
        bildmasse: m
            .messbuch
            .bildmasse
            .iter()
            .filter(|b| reihen.iter().any(|r| r.ziel == b.ziel))
            .cloned()
            .collect(),
        reihen,
    };
    let s = Survey {
        level: b.geschoss.clone(),
        form,
        origin: format!("SURVEY · {} · {} · {}", m.id, w.id, beleg.stand),
        area: format!("{} · {}", m.name, w.id),
        witness: b.beleg.clone(),
        consent: true,
        limit,
        ..Default::default()
    };
    let mut detection = s.form.detection(&s)?;
    detection.quality["zeichnung"] = serde_json::to_value(&beleg).map_err(|e| e.to_string())?;
    detection.holes = holes.iter().map(|o| o.rect).collect();
    let mut mittel = s;
    mittel.direct(detection)?;
    let mut i = mittel.items.pop().ok_or("Feldaufmaß nicht eingetragen.")?;
    let r = mittel.runs.remove(&i.run).ok_or("Messlauf fehlt.")?;
    i.id = objekt;
    i.geom = [
        soll[0],
        soll[1],
        soll[2],
        (soll[4] - soll[1]).atan2(soll[3] - soll[0]).to_degrees(),
        w.laenge(),
        h,
        t,
    ];
    i.holes = holes;
    i.witness = wand.kennung(false);
    i.proof = review::Proof {
        reference: wand.kennung(true),
        measured: [kl, kh, kt],
        depth_ref: dicke.kennung(false),
        depth_control: dicke.kennung(true),
        tolerance: toleranz,
        alignment: b.beleg.clone(),
        ..Default::default()
    };
    i.note = format!(
        "Aufmaß {} · {}. Lage und Maße kontrolliert. PLAN-Ziel und Öffnungen einzeln bestätigen.",
        m.name, w.id
    );
    // Diese Routine baut nur einen Entwurf. Auswahl, Freigabe und jedes
    // Bestätigungshäkchen bleiben auch bei vollständigen Messreihen leer.
    review::proof(&i)?;
    messung::check(&i)?;
    r.field
        .as_ref()
        .ok_or("Lagebeleg fehlt.")?
        .check_item(&i, r.limit)?;
    Ok((r, i))
}

fn aufmass(p: &Path, wand: &str) -> Resultat<Modell> {
    let (_, s) =
        entwurf::eigen(p)?.ok_or("Bitte ein eigenständiges Aufmaß (.survey.json) wählen.")?;
    let m = s
        .modell
        .ok_or("Die Datei enthält keine eigene Zeichnung.")?;
    s.fach.survey.zeichnungsbelege(&m, Some(wand))?;
    Ok(m)
}
fn daten(i: &Item) -> Resultat<Nachweis> {
    serde_json::from_value(i.source.quality["zeichnung"].clone())
        .map_err(|_| format!("{} · Ungültiger Zeichnungsbezug. Erneut zuordnen.", i.id))
}
fn unveraendert(i: &Item, mut erwartet: Item) -> Resultat<()> {
    if i.proof.reversed {
        review::turn(&mut erwartet);
    }
    let vergleich = |a: &[f64], b: &[f64]| {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-8)
    };
    let mut geometrie = i.geom;
    geometrie[3] = (i.geom[3] - erwartet.geom[3] + 180.).rem_euclid(360.) - 180. + erwartet.geom[3];
    if i.id != erwartet.id
        || i.run != erwartet.run
        || i.kind != erwartet.kind
        || i.level != erwartet.level
        || i.source != erwartet.source
        || !vergleich(&geometrie, &erwartet.geom)
        || i.holes.len() != erwartet.holes.len()
        || i.holes.iter().zip(&erwartet.holes).any(|(a, b)| {
            a.id != b.id
                || a.kind != b.kind
                || a.evidence != b.evidence
                || a.control != b.control
                || !vergleich(&a.rect, &b.rect)
        })
        || i.proof.reference != erwartet.proof.reference
        || i.proof.measured != erwartet.proof.measured
        || i.proof.depth_ref != erwartet.proof.depth_ref
        || i.proof.depth_control != erwartet.proof.depth_control
        || i.proof.tolerance > erwartet.proof.tolerance
        || i.witness != erwartet.witness
    {
        return Err(format!("{} · Geometrie, Bezug oder Kontrollen weichen vom Messbuch ab. Im eigenen Aufmaß korrigieren, speichern und neu zuordnen.",i.id));
    }
    Ok(())
}
pub(super) fn nachweis_pruefen(s: &Survey, i: &Item) -> Resultat<()> {
    let datei = s.aufmassquellen.get(&i.run);
    if datei.is_none() && !i.id.starts_with("Z-") && i.source.quality.get("zeichnung").is_none() {
        return Ok(());
    }
    let d = daten(i)?;
    let path = datei.ok_or("Verknüpfte Zeichnung fehlt. Aufmaß erneut zuordnen.")?;
    let m = aufmass(path, &d.wand)
        .map_err(|e| format!("Aufmaß nicht lesbar. Zuordnung prüfen. {e}"))?;
    if m.id != d.projekt || sha(&m) != d.stand {
        return Err(format!("{} · Die verknüpfte Zeichnung hat einen anderen Stand. Neu laden und die Übernahme erneut prüfen.",i.id));
    }
    let (_, erwartet) = messobjekt(&m, &d.wand, &d.bezug)?;
    unveraendert(i, erwartet)
}
pub(crate) struct Vorschau {
    pub ergebnis: Survey,
    pub status: String,
    pub id: String,
    pub kennung: String,
    pub lage: [f64; 7],
    pub oeffnungen: Vec<(String, [f64; 4])>,
    pub nachweis: String,
    pub hinweise: Vec<String>,
}
impl Survey {
    pub(crate) fn rueckgabebereich(&mut self, ui: &mut Ui, p: &Plan) {
        if p.path.is_none() || p.bezug.beispiel {
            return;
        }
        let key = ui.id().with(("auftrag", &p.bezug.digest));
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if self.request.is_some() {
                    crate::sprache::t("Auftrag aktualisieren")
                } else {
                    crate::sprache::t("PLAN-Auftrag verknüpfen")
                })
                .clicked()
            {
                let info = match bind(p) {
                    Ok(r) => {
                        let wechsel = self.request.as_ref().is_some_and(|alt| alt != &r);
                        self.request = Some(r);
                        if wechsel {
                            for i in &mut self.items {
                                i.accepted = false;
                            }
                        }
                        if wechsel {
                            "Auftrag gewechselt. Bauteilauswahl neu prüfen.".to_owned()
                        } else {
                            "Auftrag und Quellstand geprüft.".to_owned()
                        }
                    }
                    Err(f) => f,
                };
                ui.data_mut(|d| d.insert_temp(key, info));
            }
            if self.request.is_some() && ui.button(crate::sprache::t("Lösen")).clicked() {
                self.request = None;
                ui.data_mut(|d| d.remove::<String>(key));
            }
        });
        if let Some(info) = ui.data(|d| d.get_temp::<String>(key)) {
            ui.label(crate::sprache::meldung(info));
        }
        let fokus = self.request.as_ref().map(|q| Focus::resolve(p, q));
        if let Some(Ok(f)) = &fokus {
            f.show(ui, p, &self.level);
        }
        if let Some(Err(e)) = &fokus {
            ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(e));
        }
        self.plan_verlauf(ui, p);
        for i in self.items.iter().filter(|i| i.accepted) {
            ui.collapsing(
                crate::sprache::satz!("{} · {} · {} Öffnungen", i.id, i.level, i.holes.len()),
                |ui| match self.plan_teil(i) {
                    Ok(objekt) => rueckgabe::vergleich_anzeigen(ui, &objekt, p),
                    Err(e) => {
                        ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(e));
                    }
                },
            );
        }
        self.plan_ausgabe(ui, p, fokus.as_ref().and_then(|v| v.as_ref().ok()));
    }
    pub(crate) fn aufmass_bezug(&self, m: &Modell, wand: &str) -> Option<Bezug> {
        self.items
            .iter()
            .filter_map(|i| daten(i).ok())
            .find(|d| d.projekt == m.id && d.wand == wand)
            .map(|d| d.bezug)
    }
    pub(crate) fn vorschlag_aus_zeichnung(
        &self,
        p: &Plan,
        quelle: &Path,
        m: &Modell,
        wand: &str,
        b: &Bezug,
    ) -> Resultat<Vorschau> {
        if p.bezug.beispiel || p.path.is_none() {
            return Err("Für den Bestand zuerst eine echte PLAN-Datei öffnen.".into());
        }
        current(p)?;
        if aufmass(quelle, wand)? != *m {
            return Err(
                "Das gespeicherte Aufmaß hat sich geändert. Datei noch einmal öffnen.".into(),
            );
        }
        self.zeichnen(p, quelle, m, wand, b)
    }
    fn zeichnen(
        &self,
        p: &Plan,
        quelle: &Path,
        m: &Modell,
        wand: &str,
        b: &Bezug,
    ) -> Resultat<Vorschau> {
        let (r, mut i) = messobjekt(m, wand, b)?;
        i.plan_ready(p)?;
        if self.items.iter().any(|a| a.correcting) || !self.follow.is_empty() {
            return Err("Zuerst Nachaufnahme oder Einpassung abschließen.".into());
        }
        let mut neu = self.clone();
        let k = self.items.iter().position(|a| a.id == i.id);
        let mut aenderungen = vec![];
        if let Some(k) = k {
            let alt = &self.items[k];
            let befund = daten(alt)?;
            if befund.projekt != m.id || befund.wand != wand {
                return Err("Widersprüchliche Zuordnung im Messlauf.".into());
            }
            if alt.locked
                || alt.holes.iter().any(|o| o.locked)
                || !alt.pending.is_empty()
                || !alt.supplements.is_empty()
            {
                return Err(
                    "Fixierung oder Nachaufnahme zuerst an der bestehenden Wand klären.".into(),
                );
            }
            if alt.old_base.is_none()
                && alt.run == i.run
                && alt.source == i.source
                && self
                    .aufmassquellen
                    .get(&alt.run)
                    .is_some_and(|p| p == quelle)
                && unveraendert(alt, i.clone()).is_ok()
            {
                return Err("Diese Wand aus demselben Aufmaß ist bereits zugeordnet.".into());
            }
            if alt.proof.reversed {
                review::turn(&mut i);
            }
            if alt.level == i.level {
                i.target = alt.target.clone();
            } else if !alt.target.is_empty() {
                return Err("Die verknüpfte Wand liegt auf einem anderen Geschoss. Zuerst ihre Zuordnung prüfen.".into());
            }
            for h in &alt.holes {
                let Some(ziel) = i.holes.iter_mut().find(|o| o.id == h.id) else {
                    return Err(format!("{} fehlt im neuen Stand. Keine stille Entfernung. Alte Zuordnung im Messlauf auflösen.",h.id));
                };
                if !h.target.is_empty() && ziel.kind != h.kind {
                    return Err(
                        "Typ der zugeordneten Öffnung hat sich geändert. PLAN-Bezug prüfen.".into(),
                    );
                }
                ziel.target = h.target.clone();
                aenderungen.push(format!(
                    "{} · {}",
                    ziel.id,
                    rueckgabe::differenz_fuer(h.rect, ziel.rect, crate::sprache::aktiv())
                ));
            }
            aenderungen.push(crate::sprache::satz!(
                "Bisher · {}",
                rueckgabe::wandtext_fuer(alt.geom, crate::sprache::aktiv())
            ));
            if alt.edited {
                aenderungen.push("Die neue Messung ersetzt lokale Änderungen an diesem Kandidaten. Der alte Stand bleibt über Rücknahme erreichbar.".into());
            }
            if alt.run != i.run {
                neu.previous.insert(i.run.clone(), vec![alt.clone()]);
                neu.applied.insert(i.run.clone(), vec![i.clone()]);
            }
            neu.items[k] = i.clone();
            neu.selected = k;
        } else {
            neu.selected = neu.items.len();
            neu.items.push(i.clone());
        }
        if let Some(other) = self.items.iter().find(|a| {
            a.id != i.id && review::duplicate(a, &i, a.proof.tolerance.max(i.proof.tolerance))
        }) {
            return Err(format!(
                "Mehrfachkante mit {} · Bestehende Wand und Messzuordnung prüfen.",
                other.id
            ));
        }
        review::association(&i, p)?;
        if let Some(request) = &self.request {
            let f = Focus::resolve(p, request)?;
            if f.check(p, &i).is_err() {
                if !f
                    .objects
                    .values()
                    .any(|&ix| p.ebenen.get(ix) == Some(&i.level))
                {
                    return Err("Zielgeschoss liegt außerhalb des gebundenen PLAN-Auftrags.".into());
                }
                aenderungen.push("Der Auftrag gilt für ein bestimmtes Objekt. Vor der Ausgabe die zugehörige PLAN-Wand ausdrücklich auswählen.".into());
            }
        }
        if let Some(frueher) = neu.runs.insert(i.run.clone(), r.clone()) {
            if frueher != r {
                return Err("Widersprüchlicher Messlauf.".into());
            }
        }
        neu.aufmassquellen
            .insert(i.run.clone(), quelle.to_path_buf());
        neu.level = i.level.clone();
        neu.proposal = Value::Null;
        neu.detail = false;
        if !neu.zurueckgestellt.is_empty()
            && neu.zurueckgestellt.values().any(|z| z.gehoert_zu(&i.id))
        {
            aenderungen.push("Frühere Zurückstellungen vor der Rückgabe erneut prüfen.".into());
        }
        let nachweis = r
            .field
            .as_ref()
            .map(nachtrag::Form::report)
            .unwrap_or_default();
        let status = if k.is_some() {
            "Messstand aktualisieren"
        } else {
            "Neue Messwand zuordnen"
        };
        Ok(Vorschau {
            ergebnis: neu,
            status: status.into(),
            kennung: i.id,
            id: wand.to_owned(),
            lage: i.geom,
            oeffnungen: i.holes.into_iter().map(|h| (h.kind, h.rect)).collect(),
            nachweis,
            hinweise: aenderungen,
        })
    }
    pub(crate) fn kontrolliere_zeichnung(&self, kennung: &str) -> Resultat<()> {
        let i = self
            .items
            .iter()
            .find(|i| i.id == kennung)
            .ok_or("Messwand fehlt.")?;
        nachweis_pruefen(self, i)
    }
    pub(crate) fn bearbeite_objekt(&mut self, kennung: &str) -> Resultat<()> {
        self.selected = self
            .items
            .iter()
            .position(|i| i.id == kennung)
            .ok_or("Bauteil im Messlauf fehlt.")?;
        self.level = self.items[self.selected].level.clone();
        self.detail = false;
        Ok(())
    }
    pub(crate) fn auftragsstatus(&self, p: &Plan) -> String {
        match self.request.as_ref(){
            Some(r)=>match Focus::resolve(p,r){
                Err(e)=>crate::sprache::meldung(e),
                Ok(_)=>crate::sprache::satz!("Auftrag {} · {} · {} Bauteile ausgewählt",r["operationId"].as_str().unwrap_or_else(||crate::sprache::t("ohne Kennung")),p.bezug.revision,self.items.iter().filter(|i|i.accepted).count()),
            },
            None=>crate::sprache::t("Kein Auftrag verknüpft. Die Rückgabe bleibt bis zur ausdrücklichen Auswahl im Messlauf gesperrt.").into(),
        }
    }
}
