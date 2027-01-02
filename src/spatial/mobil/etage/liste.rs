//! Aus offenen Nachweisen folgt eine Hilfe für den nächsten Ortstermin.
//! Die Datei hat weder Befehle noch Sollwerte. Mobil und Desktop verwenden
//! denselben kleinen Textkatalog und lösen Aufnahme-IDs im eigenen Stand auf.
use super::*;
use crate::{
    aufnahme::Manifest,
    sprache::{aktiv, Sprache},
};
use std::sync::LazyLock;

static TEXTE: LazyLock<BTreeMap<&str, [&str; 3]>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../Mobil/Feldliste.json")).expect("Feldliste")
});

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Schritt {
    code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    side: Option<Side>,
    #[serde(skip_serializing_if = "String::is_empty")]
    target: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    capture_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    seconds: Option<f64>,
}

impl Schritt {
    fn neu(code: &'static str) -> Self {
        Self {
            code,
            side: None,
            target: String::new(),
            capture_id: String::new(),
            seconds: None,
        }
    }

    pub(super) fn text(&self, m: &Manifest) -> String {
        let mut zeile = vec![];
        if !self.target.is_empty() {
            zeile.push(self.target.clone());
        }
        if let Some(seite) = self.side {
            let mut hinweis = t(seite.label()).to_owned();
            if self.code == "turn" {
                let b = match seite {
                    Side::N => Side::E,
                    Side::E => Side::S,
                    Side::S => Side::W,
                    _ => Side::N,
                };
                hinweis.push_str(" → ");
                hinweis.push_str(t(b.label()));
            }
            zeile.push(hinweis);
        }
        if !self.capture_id.is_empty() {
            if let Some(f) = m.captures.iter().find(|f| f.id == self.capture_id) {
                zeile.push(f.name.clone());
            }
        }
        if let Some(sec) = self.seconds {
            zeile.push(format!("{sec:.3} s"));
        }
        let sprache = match aktiv() {
            Sprache::De => 0,
            Sprache::It => 1,
            Sprache::En => 2,
        };
        zeile.push(TEXTE[self.code][sprache].into());
        zeile.join(" · ")
    }
}

fn luecken(zeilen: &mut Vec<Schritt>, ziel: &str, luecken: &[Value], gedreht: bool) {
    for (n, gap) in luecken.iter().enumerate() {
        let ids = gap["openSides"].as_array();
        let seitennr = ids.filter(|v| v.len() == 1).and_then(|v| v[0].as_u64());
        let code = match seitennr {
            Some(0) if !gedreht => "left",
            Some(1) if gedreht => "left",
            Some(0 | 1) => "right",
            Some(2) => "lower",
            Some(3) => "upper",
            _ => "view",
        };
        zeilen.push(Schritt {
            target: format!("{ziel} · #{}", n + 1),
            ..Schritt::neu(code)
        });
    }
}
impl Ort {
    pub(super) fn elemente<'a>(
        &'a self,
        s: &'a Survey,
    ) -> impl Iterator<Item = (&'a Item, &'a Run)> {
        s.items.iter().filter_map(|i| {
            let r = s.runs.get(&i.run)?;
            (i.level == self.eingabe.ebene
                && room(&r.files)
                    == Some((self.eingabe.projekt.as_str(), self.eingabe.ort.as_str())))
            .then_some((i, r))
        })
    }

    fn bauteile(&self, s: &Survey, z: &mut Vec<Schritt>) {
        for (i, r) in self.elemente(s) {
            let mut add = |code| {
                z.push(Schritt {
                    target: i.id.clone(),
                    ..Schritt::neu(code)
                })
            };
            if i.old_base.is_some()
                || s.mobil.verify_files(&r.files).is_err()
                || s.mobil.check_lines(&r.registration, r.limit).is_err()
            {
                add("refresh");
                continue;
            }
            if !i.pending.is_empty() || i.correcting {
                add("review");
            }
            let fehlt = |n: usize| {
                i.proof.measured[n] <= 0.
                    || (i.geom[4 + n] - i.proof.measured[n]).abs() > i.proof.tolerance + 1e-9
            };
            if fehlt(2)
                || i.proof.depth_ref.trim().is_empty()
                || i.proof.depth_control.trim().is_empty()
            {
                add("depth");
            }
            if fehlt(0) || fehlt(1) || i.proof.reference.trim().is_empty() {
                add("size");
            }
            if i.source.quality["sharedRims"]
                .as_array()
                .is_some_and(|t| !t.is_empty())
                && i.proof.alignment.trim().is_empty()
            {
                add("corner");
            }
            luecken(z, &i.id, &i.proof.unresolved, i.proof.reversed);
            for h in &i.holes {
                let target = if h.target.is_empty() {
                    &h.id
                } else {
                    &h.target
                };
                let mut add = |code| {
                    z.push(Schritt {
                        target: target.clone(),
                        ..Schritt::neu(code)
                    })
                };
                let diff = messung::residuals(h, i.geom[4]);
                let offen = |n: usize| diff[n].is_none_or(|d| d.abs() > i.proof.tolerance + 1e-9);
                if h.kind == "Fenster"
                    && (offen(1)
                        || h.sill_check(i.proof.tolerance).is_err()
                        || h.sill
                            .as_ref()
                            .is_some_and(|pair| pair.current(&s.mobil).is_err()))
                {
                    add("sill");
                }
                if !h.confirmed
                    || h.evidence.trim().is_empty()
                    || h.control.reference.trim().is_empty()
                    || offen(0)
                    || offen(2)
                    || offen(3)
                    || h.kind != "Fenster" && offen(1)
                {
                    add("opening");
                }
            }
        }
    }

    fn eingang(&self, m: &Manifest, z: &mut Vec<Schritt>) {
        let fotos = m
            .captures
            .iter()
            .filter(|f| {
                f.area == self.eingabe.ort
                    && matches!(
                        f.ext.as_str(),
                        "jpg" | "jpeg" | "heic" | "heif" | "png" | "mp4" | "mov" | "webm"
                    )
            })
            .collect::<Vec<_>>();
        let mut seiten: Vec<Side> = vec![];
        for f in &fotos {
            if f.sharpness.is_some_and(|v| v < 45.) {
                z.push(Schritt {
                    capture_id: f.id.clone(),
                    ..Schritt::neu("blur")
                });
            }
            if f.side == Side::Unknown
                || !f.motion.iter().any(|m| m[1..4].iter().all(Option::is_some))
            {
                z.push(Schritt {
                    capture_id: f.id.clone(),
                    ..Schritt::neu("orientation")
                });
            }
            if !seiten.contains(&f.side) {
                seiten.push(f.side);
            }
        }
        if !fotos.is_empty()
            && m.areas
                .iter()
                .any(|a| a.id == self.eingabe.ort && a.kind == Kind::Room)
        {
            for side in [Side::N, Side::E, Side::S, Side::W, Side::Up, Side::Down] {
                if !seiten.contains(&side) {
                    z.push(Schritt {
                        side: Some(side),
                        ..Schritt::neu("side")
                    });
                }
            }
        }
        if self.anzahl > 0
            && !m.controls.iter().any(|x| {
                x.area == self.eingabe.ort && x.role == Role::Control && !auftrag::marked(x)
            })
        {
            z.push(Schritt::neu("separate"));
        }
    }

    fn bilder(&self, m: &Manifest, c: &Capture, z: &mut Vec<Schritt>) {
        if m.areas
            .iter()
            .any(|a| a.id == self.eingabe.ort && a.kind == Kind::Room)
        {
            let (ansichten, kanten) = anschluesse(c, &self.eingabe.projekt, &self.eingabe.ort);
            for (n, seite) in [Side::N, Side::E, Side::S, Side::W].into_iter().enumerate() {
                if ansichten[n] > 0 && ansichten[(n + 1) % 4] > 0 && kanten[n] < 12 {
                    z.push(Schritt {
                        side: Some(seite),
                        ..Schritt::neu("turn")
                    });
                }
            }
        }
        for b in bildhinweis::liste(&c.files) {
            let meta = &c.files[b.quelle]["mobile"];
            if meta["room"] != self.eingabe.ort || meta["project"] != self.eingabe.projekt {
                continue;
            }
            let Some(id) = meta["capture"].as_str() else {
                continue;
            };
            let code = if b.grund == "Unscharf" {
                "blur"
            } else {
                "join"
            };
            if b.sekunden.is_none() && z.iter().any(|v| v.code == code && v.capture_id == id) {
                continue;
            }
            z.push(Schritt {
                capture_id: id.into(),
                seconds: b.sekunden,
                ..Schritt::neu(code)
            });
        }
    }

    pub(super) fn liste(&self, s: &Survey, p: &Plan, m: &Manifest) -> Vec<Schritt> {
        let mut z = Vec::new();
        self.bauteile(s, &mut z);
        self.eingang(m, &mut z);
        if self.anzahl == 0 {
            z.push(Schritt::neu("empty"));
            return z;
        }
        let Some(r) = self.stand(s) else {
            z.push(Schritt::neu(if s.etagen.contains_key(&self.eingabe.id()) {
                "refresh"
            } else {
                "setup"
            }));
            return z;
        };
        if r.fehler.is_some() || s.mobil.verify_files(&r.aufnahme.files).is_err() {
            z.push(Schritt::neu("refresh"));
            return z;
        }
        self.bilder(m, &r.aufnahme, &mut z);
        if r.aufnahme.groups.is_empty() {
            z.push(Schritt::neu("noModel"));
            return z;
        }
        let (fit, grenze) = if raum_aktiv(s, r) {
            (Some(&s.fit), s.limit)
        } else {
            let notiz = r.notizen.as_ref().filter(|n| n.bezug == p.bezug.digest);
            (notiz.map(|n| &n.ergebnis), notiz.map_or(0., |n| n.grenze))
        };
        let Some(f) = fit.filter(|f| {
            !f.registration.is_empty() && f.registration.len() == r.aufnahme.groups.len()
        }) else {
            for n in 0..r.aufnahme.groups.len() {
                z.push(Schritt {
                    target: format!("G{}", n + 1),
                    ..Schritt::neu("control")
                });
            }
            return z;
        };
        if !f.passed || s.mobil.check_lines(&f.registration, grenze).is_err() {
            let alt = z.len();
            for (n, g) in f.registration.iter().enumerate() {
                for (j, e) in g["errors"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .chain(g["distances"].as_array().into_iter().flatten())
                    .enumerate()
                {
                    if e["residual"].as_f64().is_some_and(|x| x.abs() > grenze)
                        || e["triangulation"]["maxPx"].as_f64().is_some_and(|v| v > 3.)
                    {
                        let name = e["label"]
                            .as_str()
                            .map(str::trim)
                            .filter(|x| auftrag::kennung(x))
                            .map(str::to_owned)
                            .unwrap_or_else(|| format!("#{}", j + 1));
                        z.push(Schritt {
                            target: format!("G{} · {name}", n + 1),
                            ..Schritt::neu("failed")
                        });
                    }
                }
            }
            if z.len() == alt {
                z.push(Schritt::neu("failed"));
            }
            return z;
        }
        if !f.items.is_empty() {
            z.push(Schritt::neu("select"));
        }
        for (n, i) in f.items.iter().enumerate() {
            let ziel = format!("#{}", n + 1);
            if i.quality["sharedRims"]
                .as_array()
                .is_some_and(|r| !r.is_empty())
            {
                z.push(Schritt {
                    target: ziel.clone(),
                    ..Schritt::neu("corner")
                });
            }
            if let Some(l) = i.quality["unresolved"].as_array() {
                luecken(&mut z, &ziel, l, false);
            }
            for (k, _) in i.holes.iter().enumerate() {
                z.push(Schritt {
                    target: format!("{ziel} · #{}", k + 1),
                    ..Schritt::neu("opening")
                });
            }
        }
        z
    }
}

pub(super) fn daten(
    study: &Study,
    geschoss: &str,
    orte: &[(Ort, Vec<Schritt>)],
) -> Resultat<Vec<u8>> {
    let m = &study.data;
    let mut anzahl = 0;
    let mut bereiche = Vec::new();
    let mut bekannt = BTreeSet::new();
    for (ort, hinweise) in orte {
        if hinweise.is_empty() {
            continue;
        }
        let id = &ort.eingabe.ort;
        if ort.eingabe.projekt != m.id
            || super::geschoss(study, id).is_none_or(|a| a.id != geschoss)
            || !bekannt.insert(id)
        {
            return Err("Geschossbezug prüfen.".into());
        }
        for h in hinweise {
            if !TEXTE.contains_key(h.code)
                || !h.target.is_empty() && !auftrag::kennung(&h.target)
                || !h.capture_id.is_empty()
                    && !m
                        .captures
                        .iter()
                        .any(|f| f.id == h.capture_id && f.area == *id)
                || h.seconds
                    .is_some_and(|t| !t.is_finite() || t < 0. || h.capture_id.is_empty())
            {
                return Err("Orte, Kennungen und Bildbezüge der Nachmessliste prüfen.".into());
            }
        }
        anzahl += hinweise.len();
        bereiche.push(json!({"areaId":id,"steps":hinweise}));
    }
    if anzahl == 0 {
        return Err("Keine offenen Hinweise für die Auswahl.".into());
    }
    let bytes = serde_json::to_vec(&json!({"schemaVersion":"kionov.survey-fieldlist/1",
        "projectId":m.id,"sourceRevision":m.revision,"sourceChanged":m.changed,"levelId":geschoss,
        "areas":bereiche}))
    .map_err(|e| e.to_string())?;
    if anzahl > 4096 || bytes.len() > 524288 {
        return Err("Nachmessliste zu groß. In kleineren Abschnitten speichern.".into());
    }
    Ok(bytes)
}

pub(super) fn zeige(
    ui: &mut Ui,
    study: &Study,
    g: &str,
    orte: &[(Ort, Vec<Schritt>)],
    erlaubt: bool,
) {
    let gen = ui.id().with(("liste", g));
    let mut wahl = ui
        .data(|d| d.get_temp::<BTreeSet<String>>(gen))
        .unwrap_or_default();
    let alle = orte
        .iter()
        .filter(|(_, r)| !r.is_empty())
        .map(|(o, _)| o.eingabe.ort.clone())
        .collect::<BTreeSet<_>>();
    wahl.retain(|id| alle.contains(id));
    ui.small(t("Hinweise zur Ortsbegehung. Kein Prüfergebnis. Die Datei enthält Kennungen und Bildzeiten. Vertraulich übertragen."));
    ui.horizontal_wrapped(|ui| {
        if ui.button(t("Alle Orte")).clicked() {
            wahl = alle.clone();
        }
        if ui.button(t("Auswahl leeren")).clicked() {
            wahl.clear();
        }
    });
    ScrollArea::vertical()
        .id_salt("offene-nachweise")
        .max_height(280.)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (o, l) in orte {
                let id = &o.eingabe.ort;
                ui.push_id(id, |ui| {
                    let mut mit = wahl.contains(id);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(!l.is_empty(), Checkbox::without_text(&mut mit))
                            .changed()
                        {
                            if mit {
                                wahl.insert(id.clone());
                            } else {
                                wahl.remove(id);
                            }
                        }
                        ui.strong(satz!("{} · {} Hinweise", o.name, l.len()));
                    });
                    if l.is_empty() {
                        ui.small(t("Keine offenen Hinweise für die Auswahl."));
                    }
                    for h in l {
                        ui.label(h.text(&study.data));
                    }
                    ui.separator();
                });
            }
        });
    ui.data_mut(|d| d.insert_temp(gen, wahl.clone()));
    let status = gen.with("meldung");
    if ui
        .add_enabled(
            erlaubt && !wahl.is_empty(),
            Button::new(satz!("Nachmessliste für {} Orte speichern …", wahl.len())),
        )
        .clicked()
    {
        let text = (|| -> Resultat<String> {
            let ausgewaehlt = orte
                .iter()
                .filter(|(o, _)| wahl.contains(&o.eingabe.ort))
                .cloned()
                .collect::<Vec<_>>();
            let bytes = daten(study, g, &ausgewaehlt)?;
            let dir = rfd::FileDialog::new().pick_folder().ok_or("Abgebrochen.")?;
            protokoll::neu(&dir.join("survey.fieldlist.json"), &bytes)?;
            Ok("Auf dem Telefon im selben Aufnahmestand die Nachmessliste öffnen.".into())
        })()
        .unwrap_or_else(|e| e);
        ui.data_mut(|d| d.insert_temp(status, text));
    }
    if let Some(txt) = ui.data(|d| d.get_temp::<String>(status)) {
        ui.label(meldung(txt));
    }
}

#[test]
fn bauteile_bleiben_nach_der_uebernahme_in_der_liste() {
    let (plan, mut stand) = crate::entwurf::atelierhaus().unwrap();
    let s = &mut stand.fach.survey;
    let m = Manifest {
        version: 1,
        id: "B".into(),
        name: "Synthetische Messung".into(),
        revision: 3,
        changed: 80,
        areas: vec![],
        captures: vec![],
        controls: vec![],
    };
    let ort = Ort {
        eingabe: Eingabe {
            projekt: m.id.clone(),
            ort: "K".into(),
            ebene: "EG".into(),
            einheit: "m".into(),
            bestand: "lokal".into(),
        },
        name: "K".into(),
        anzahl: 0,
        einheit_noetig: false,
    };
    let mut bauteil = Item {
        level: "EG".into(),
        id: "W10".into(),
        run: "L".into(),
        geom: [0., 0., 0., 0., 3.2, 2.4, 0.],
        kind: "Wand".into(),
        holes: vec![Hole {
            id: "F8".into(),
            kind: "Fenster".into(),
            rect: [1., 0.9, 1., 1.],
            ..Default::default()
        }],
        ..Default::default()
    };
    bauteil.proof.unresolved.push(json!({"openSides":[0]}));
    let mut z = vec![];
    luecken(&mut z, &bauteil.id, &bauteil.proof.unresolved, false);
    assert_eq!(z[0].code, "left");
    luecken(&mut z, &bauteil.id, &bauteil.proof.unresolved, true);
    assert_eq!(z[1].code, "right");
    // Unbekannte oder veraltete Mobilquellen geben keine alten Anweisungen frei.
    let mut lauf = Run::default();
    lauf.files = vec![json!({"mobile":{"project":"B","room":"K","capture":"nicht mehr da"}})];
    s.runs.insert("L".into(), lauf);
    s.items.push(bauteil);
    assert!(ort
        .liste(s, &plan, &m)
        .iter()
        .any(|l| l.code == "refresh" && l.target == "W10"));
    assert!(!ort.liste(s, &plan, &m).iter().any(|l| l.code == "sill"));
    s.runs.get_mut("L").unwrap().files[0]["mobile"]["room"] = json!("Anderer Raum");
    assert_eq!(ort.liste(s, &plan, &m), vec![Schritt::neu("empty")]);
    for row in TEXTE.values() {
        assert!(row.iter().all(|l| !l.is_empty()));
    }
}
