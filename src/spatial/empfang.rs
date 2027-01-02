//! Ein Beleg beschreibt genau einen gespeicherten Stand und verleiht keine Rechte.
use super::*;
use protokoll::Ausgabe;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Beleg {
    schema_version: String,
    source: String,
    app_id: String,
    project_id: String,
    model_id: String,
    revision_id: String,
    snapshot_hash: String,
    operation_id: String,
    candidate_hash: String,
    current_revision_id: String,
    current_snapshot_hash: String,
    objects: Vec<Objekt>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
struct Objekt {
    id: String,
    token: String,
    state: Status,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
enum Status {
    Applied,
    Changed,
    Missing,
    Undone,
}
impl Status {
    fn text(self) -> &'static str {
        match self {
            Self::Applied => "In PLAN übernommen",
            Self::Changed => "Später geändert",
            Self::Missing => "Im Modell nicht auffindbar",
            Self::Undone => "In PLAN zurückgenommen",
        }
    }
}
fn ziele(a: &Ausgabe) -> BTreeMap<&str, &str> {
    let mut ids = BTreeMap::new();
    for w in &a.waende {
        ids.insert(w.id.as_str(), w.target.as_str());
        for h in &w.holes {
            ids.insert(h.id.as_str(), h.target.as_str());
        }
    }
    ids
}
impl Beleg {
    fn pruefen(&self, a: &Ausgabe) -> Resultat<()> {
        let q = &a.auftrag;
        if self.schema_version != "kionov.survey-receipt/1"
            || self.source != "KIONOV.plan"
            || self.app_id != "survey"
            || self.operation_id != a.op()
            || self.project_id != a.bezug.projekt_id
            || self.model_id != a.modell()
            || self.revision_id != a.bezug.revision
            || q["snapshotHash"] != self.snapshot_hash
            || self.candidate_hash != a.inhalt
            || self.current_revision_id.trim().is_empty()
            || !self
                .current_snapshot_hash
                .strip_prefix("sha256:")
                .is_some_and(|s| crate::aufnahme::valid_hex(s, 64))
            || self.objects.is_empty()
        {
            return Err(
                "Beleg passt nicht zum geprüften Auftrag, Rückgabepaket oder PLAN-Stand.".into(),
            );
        }
        let ids = ziele(a);
        let mut used = BTreeSet::new();
        let mut tokens = BTreeSet::new();
        let reserved: BTreeSet<_> = ids.values().copied().filter(|v| !v.is_empty()).collect();
        for o in &self.objects {
            let target = *ids
                .get(o.id.as_str())
                .ok_or("Unbekannte SURVEY-Kennung im Beleg.")?;
            if !used.insert(&o.id)
                || !tokens.insert(&o.token)
                || o.token.is_empty()
                || o.token.trim() != o.token
                || o.token.chars().any(char::is_control)
                || (!target.is_empty() && o.token != target)
                || (target.is_empty() && reserved.contains(o.token.as_str()))
            {
                return Err(format!(
                    "{} · Zielkennung fehlt, ist doppelt oder widerspricht dem Export.",
                    o.id
                ));
            }
        }
        Ok(())
    }
    fn abgleich(&self, a: &Ausgabe, p: &Plan) -> Resultat<()> {
        if !self.passt(p) {
            return Ok(());
        }
        let mut targets = BTreeMap::new();
        for t in &p.teile {
            if targets.insert(t.token.as_str(), t).is_some() {
                return Err("Mehrdeutige PLAN-Kennung.".into());
            }
        }
        let records: BTreeMap<_, _> = self.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        let mut hosts = BTreeMap::new();
        for w in &a.waende {
            let host = records
                .get(w.id.as_str())
                .map_or(w.target.as_str(), |r| r.token.as_str());
            for h in &w.holes {
                hosts.insert(h.id.as_str(), (host, h));
            }
        }
        let walls: BTreeMap<_, _> = a.waende.iter().map(|w| (w.id.as_str(), w)).collect();
        for o in &self.objects {
            let target = targets.get(o.token.as_str()).copied();
            let conflict = || {
                format!(
                    "{} · Die PLAN-Meldung widerspricht dem gespeicherten Objekt {}.",
                    o.id, o.token
                )
            };
            match o.state {
                Status::Missing if target.is_some() => return Err(conflict()),
                Status::Changed if target.is_none() => return Err(conflict()),
                Status::Applied => {
                    let t = target.ok_or_else(conflict)?;
                    if let Some((host, h)) = hosts.get(o.id.as_str()) {
                        let wall = targets.get(host).ok_or_else(conflict)?;
                        let rect = rueckgabe::bestand(wall, t, p)?;
                        if t.art != h.kind
                            || h.rect.iter().zip(rect).any(|(x, y)| (x - y).abs() > 1e-6)
                        {
                            return Err(conflict());
                        }
                    } else {
                        let w = walls.get(o.id.as_str()).ok_or_else(conflict)?;
                        let axis = rueckgabe::Achse::aufmass(w.geom);
                        if t.art != "Wand"
                            || p.ebenen.get(t.geschoss) != Some(&w.level)
                            || (t.a.x - axis.a[0]).hypot(t.a.y - axis.a[1]) > 1e-6
                            || (t.b.x - axis.b[0]).hypot(t.b.y - axis.b[1]) > 1e-6
                            || (t.dicke - w.geom[6]).abs() > 1e-6
                            || (t.hoehe - w.geom[5]).abs() > 1e-6
                        {
                            return Err(conflict());
                        }
                    }
                }
                _ => (),
            }
        }
        Ok(())
    }
    fn passt(&self, p: &Plan) -> bool {
        self.project_id == p.bezug.projekt_id
            && self.model_id == p.raumkennung
            && self.current_revision_id == p.bezug.revision
            && self.current_snapshot_hash
                == planauftrag::snapshot(
                    &self.project_id,
                    &self.model_id,
                    &self.current_revision_id,
                    &p.bezug.digest,
                )
    }
}
impl Survey {
    pub(super) fn zuordnen(&mut self, a: &Ausgabe, bytes: &[u8], p: &Plan) -> Resultat<String> {
        let mut neu: Beleg = serde_json::from_slice(bytes)
            .map_err(|_| "Ungültige survey.receipt.json. Felder und Status prüfen.")?;
        neu.pruefen(a)?;
        if p.raumkennung != a.modell() || p.bezug.projekt_id != a.bezug.projekt_id {
            return Err("Beleg gehört zu einem anderen Projekt oder Modell.".into());
        }
        neu.abgleich(a, p)?;
        neu.objects.sort();
        let map: BTreeMap<_, _> = neu.objects.iter().map(|o| (&o.id, &o.token)).collect();
        for alt in self.empfang.iter().filter(|b| b.operation_id == a.op()) {
            alt.pruefen(a)?;
            if alt == &neu {
                return Ok("Dieser Beleg liegt bereits vor.".into());
            }
            if alt.current_snapshot_hash == neu.current_snapshot_hash
                || alt
                    .objects
                    .iter()
                    .any(|o| map.get(&o.id).is_none_or(|t| *t != &o.token))
            {
                return Err("Widersprüchliche Belege für denselben Stand oder abweichende Objektzuordnung. Bisherige Daten bleiben erhalten.".into());
            }
        }
        let msg = format!(
            "{} · {} Objektmeldungen zur Revision {}. Keine Freigabe.",
            a.op(),
            neu.objects.len(),
            neu.current_revision_id
        );
        self.empfang.push(neu);
        Ok(msg)
    }
    pub(super) fn empfang_ui(&self, ui: &mut Ui, p: &Plan, a: &Ausgabe) {
        let mut found = false;
        for b in self.empfang.iter().filter(|b| b.operation_id == a.op()) {
            if let Err(e) = b.pruefen(a).and_then(|_| b.abgleich(a, p)) {
                ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(e));
                continue;
            }
            found = true;
            ui.strong(crate::sprache::satz!(
                "PLAN-Beleg · {} · {}",
                b.current_revision_id,
                b.current_snapshot_hash
            ));
            if !b.passt(p) {
                ui.colored_label(
                    crate::design::WARNUNG,
                    crate::sprache::t("Anderer aktueller PLAN-Stand. Nur historische Meldung."),
                );
            }
            b.objektliste(ui, a);
        }
        if !found {
            ui.label(crate::sprache::t(
                "Nur exportiert · kein geprüfter Importbeleg.",
            ));
        }
    }
}

// Dieselben Prüfungen für den kurzen Weg und für ältere Entwürfe im Verlauf.
// Nur die ausdrücklich gewählte Belegdatei und feste Dateinamen aus dem
// Ausgabeverzeichnis lesen. Keine Pfade oder Aktionen aus dem JSON übernehmen.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Vorschau {
    beleg: Beleg,
    belegpfad: PathBuf,
    paketpfad: PathBuf,
    ausgabe: Ausgabe,
    basis: crate::plan::Bezug,
    bytes: Vec<u8>,
}
impl Survey {
    fn beleg_lesen(
        &self,
        p: &Plan,
        root: &std::path::Path,
        paketpfad: PathBuf,
        belegpfad: PathBuf,
    ) -> Resultat<Vorschau> {
        current(p)?;
        let (ausgabe, protokolliert) =
            protokoll::erneut_lesen(root, &p.bezug.projekt_id, &paketpfad)?;
        if !protokolliert || ausgabe.modell() != p.raumkennung {
            return Err("Modell, Export oder Messbericht nicht bestätigt.".into());
        }
        let bytes = protokoll::lesen(&belegpfad)?;
        let mut probe = Survey {
            empfang: self.empfang.clone(),
            ..Default::default()
        };
        let vorher = probe.empfang.len();
        probe.zuordnen(&ausgabe, &bytes, p)?;
        if vorher == probe.empfang.len() {
            return Err("Dieser Beleg liegt bereits vor.".into());
        }
        Ok(Vorschau {
            beleg: probe.empfang.pop().ok_or("Kein Beleg vorhanden.")?,
            belegpfad,
            paketpfad,
            ausgabe,
            basis: p.bezug.clone(),
            bytes,
        })
    }
    fn beleg_merken(&mut self, p: &Plan, root: &std::path::Path, x: &Vorschau) -> Resultat<String> {
        let jetzt = self.beleg_lesen(p, root, x.paketpfad.clone(), x.belegpfad.clone())?;
        if *x != jetzt {
            return Err("Dateien oder Modellstand geändert. Beleg nochmals prüfen.".into());
        }
        self.zuordnen(&x.ausgabe, &x.bytes, p)
    }
    pub(crate) fn beleg_ablegen(ctx: &Context, p: &Plan, dateien: &[PathBuf]) -> Resultat<()> {
        if p.path.is_none() || p.bezug.beispiel {
            return Err("Zum Importbeleg das gespeicherte PLAN-Modell öffnen.".into());
        }
        let mut beleg = None;
        let mut paket = None;
        let mut bericht = None;
        for path in dateien {
            let name = path.file_name().ok_or("Datei fehlt.")?;
            if !path.is_file() {
                return Err("Datei fehlt.".into());
            }
            if name.eq_ignore_ascii_case("survey.receipt.json") && beleg.is_none() {
                beleg = Some(path.to_owned());
            } else if name.eq_ignore_ascii_case(protokoll::DATEI) && paket.is_none() {
                paket = Some(path.to_owned());
            } else if name.eq_ignore_ascii_case("Messbericht.txt") && bericht.is_none() {
                bericht = Some(path.to_owned());
            } else {
                return Err(
                    "Nur den Importbeleg mit zugehörigem Rückgabepaket und Messbericht ablegen."
                        .into(),
                );
            }
        }
        let beleg = beleg.ok_or("Bitte auch den Importbeleg survey.receipt.json auswählen.")?;
        let paket = paket.unwrap_or_else(|| beleg.with_file_name(protokoll::DATEI));
        if !paket.is_file()
            || bericht.is_some_and(|path| path != paket.with_file_name("Messbericht.txt"))
        {
            return Err("Rückgabepaket samt Messbericht fehlt. Beleg und survey.candidates.json gemeinsam ablegen.".into());
        }
        let id = verlauf::sitzung(p).with("verlauf").with("beleg");
        let neu = id.with("ablegen");
        ctx.data_mut(|d| {
            if d.get_temp::<Arc<Vorschau>>(id).is_some()
                || d.get_temp::<(PathBuf, PathBuf)>(neu).is_some()
            {
                Err("Den offenen Beleg zuerst prüfen oder schließen.".into())
            } else {
                d.insert_temp(neu, (beleg, paket));
                Ok(())
            }
        })
    }

    pub(super) fn beleg_dialog(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        id: Id,
        paket: Option<&std::path::Path>,
    ) {
        if p.path.is_none() || p.bezug.beispiel {
            return;
        }
        let mut auswahl = ui.data_mut(|d| d.get_temp::<Arc<Vorschau>>(id));
        let info = id.with("status");
        let neu = ui.data_mut(|d| d.remove_temp::<(PathBuf, PathBuf)>(id.with("ablegen")));
        let knopf=ui.add_enabled(auswahl.is_none()&&neu.is_none(),Button::new(crate::sprache::t("PLAN-Importbeleg prüfen …")))
            .on_hover_text(crate::sprache::t("survey.receipt.json auswählen. SURVEY prüft Rückgabepaket, Messbericht und den gespeicherten PLAN-Stand."));
        if neu.is_some() {
            knopf.scroll_to_me(Some(Align::Min));
        }
        let pfade = neu.or_else(|| {
            if !knopf.clicked() {
                return None;
            }
            let beleg = rfd::FileDialog::new()
                .add_filter("survey.receipt.json", &["json"])
                .pick_file()?;
            let nebenan = beleg.with_file_name(protokoll::DATEI);
            let datei = paket
                .map(PathBuf::from)
                .or_else(|| nebenan.is_file().then_some(nebenan))
                .or_else(|| {
                    rfd::FileDialog::new()
                        .set_title(crate::sprache::t(
                            "Zugehöriges Rückgabepaket mit Messbericht auswählen",
                        ))
                        .add_filter("survey.candidates.json", &["json"])
                        .pick_file()
                })?;
            Some((beleg, datei))
        });
        if let Some((beleg, datei)) = pfade {
            ui.data_mut(|d| d.remove::<Resultat<String>>(info));
            match protokoll::ort().and_then(|root| self.beleg_lesen(p, &root, datei, beleg)) {
                Ok(x) => auswahl = Some(Arc::new(x)),
                Err(e) => ui.data_mut(|d| d.insert_temp(info, Resultat::<String>::Err(e))),
            }
        }
        if let Some(x) = auswahl.clone() {
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(crate::design::bold("PLAN-Rückmeldung prüfen", 15.));
                    ui.label(format!(
                        "{} → {}",
                        x.beleg.revision_id, x.beleg.current_revision_id
                    ));
                });
                ui.collapsing(crate::sprache::t("Paket und Beleg anzeigen"), |ui| {
                    ui.label(crate::sprache::satz!("Auftrag · {}", x.ausgabe.op()));
                    ui.label(x.paketpfad.display().to_string());
                    ui.label(x.belegpfad.display().to_string());
                });
                if x.beleg.passt(p) {
                    ui.label(crate::sprache::t(
                        "Die Meldung passt zum geöffneten Modellstand.",
                    ));
                } else {
                    ui.colored_label(
                        crate::design::WARNUNG,
                        crate::sprache::t("Anderer aktueller PLAN-Stand. Nur historische Meldung."),
                    );
                }
                if !x.beleg.passt(p) {
                    ui.label(crate::sprache::satz!("Geöffnet · {}", p.bezug.revision));
                }
                x.beleg.objektliste(ui, &x.ausgabe);
                ui.label(crate::sprache::t(
                    "Nur im Fachentwurf vermerken. Keine Modelländerung oder Freigabe.",
                ));
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(if x.beleg.passt(p) {
                            crate::sprache::t("Beleg zuordnen")
                        } else {
                            crate::sprache::t("Als historischen Beleg ablegen")
                        })
                        .clicked()
                    {
                        let ergebnis =
                            protokoll::ort().and_then(|root| self.beleg_merken(p, &root, &x));
                        ui.data_mut(|d| d.insert_temp(info, ergebnis));
                        auswahl = None;
                    }
                    if ui.button(crate::sprache::t("Abbrechen")).clicked() {
                        auswahl = None;
                    }
                });
            });
        }
        if let Some(res) = ui.data_mut(|d| d.get_temp::<Resultat<String>>(info)) {
            match res {
                Ok(t) => {
                    ui.label(crate::sprache::meldung(t));
                }
                Err(e) => {
                    ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(e));
                }
            }
        }
        ui.data_mut(|d| {
            if let Some(x) = auswahl {
                d.insert_temp(id, x)
            } else {
                d.remove::<Arc<Vorschau>>(id)
            }
        });
    }
}
impl Beleg {
    fn objektliste(&self, ui: &mut Ui, a: &Ausgabe) {
        let states: BTreeMap<_, _> = self.objects.iter().map(|o| (o.id.as_str(), o)).collect();
        let waende: std::collections::BTreeSet<_> =
            a.waende.iter().map(|w| w.id.as_str()).collect();
        for id in ziele(a).keys() {
            let art = if waende.contains(id) {
                "Wand"
            } else {
                "Öffnung"
            };
            if let Some(o) = states.get(id) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(crate::design::bold(art, 13.));
                    ui.label(format!("{id} → {}", o.token));
                    let farbe = match o.state {
                        Status::Changed | Status::Missing => crate::design::WARNUNG,
                        Status::Undone => crate::design::SUB,
                        Status::Applied => crate::design::INK,
                    };
                    ui.colored_label(farbe, crate::sprache::t(o.state.text()));
                });
            } else {
                ui.label(crate::sprache::satz!(
                    "{id} · nur exportiert, ohne Importnachweis"
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    #[ignore = "Benötigt vier synthetische, in PLAN gespeicherte Stände und deren Belege"]
    fn gespeicherte_plan_staende_mit_belegen() {
        let dir = PathBuf::from(std::env::var_os("SURVEY_PLAN_PROBE").expect("SURVEY_PLAN_PROBE"));
        let test = std::env::temp_dir().join(format!(
            "survey-interop-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&test).unwrap();
        let loc = test.join("persoenlich");
        let export = test.join("Ausgabe");
        fs::create_dir(&export).unwrap();
        let open = |n| Plan::oeffnen(&dir.join(format!("Stand-{n}.kplan")), &false.into()).unwrap();
        let p = open(1);
        let id = &p.bezug.projekt_id;
        let v: Value =
            serde_json::from_slice(&protokoll::lesen(&dir.join(protokoll::DATEI)).unwrap())
                .unwrap();
        let a = Ausgabe::aus_paket(&v, id).unwrap();
        assert_eq!(a.bezug, p.bezug);
        let vorschau = protokoll::vorbereiten(&loc, &a, &[]).unwrap();
        // Der mobile Rundlauf liefert auch den originalen synthetischen
        // Messbericht. Das ältere PLAN-Beispiel enthält nur das Kandidatenpaket.
        let text = dir.join("Messbericht.txt");
        let body = if text.exists() {
            let complete = fs::read_to_string(&text).unwrap();
            assert!(complete.contains("900 ± 1 mm") && complete.contains("902 ± 1 mm"));
            complete
                .split_once("\nPLAN-Entwurf · ")
                .unwrap()
                .0
                .to_owned()
        } else {
            "Synthetische Schnittstellenprüfung".into()
        };
        protokoll::schreiben(&loc, &export, id, &v, &vorschau, body, || current(&p)).unwrap();
        if text.exists() {
            assert_eq!(
                fs::read(text).unwrap(),
                fs::read(export.join("Messbericht.txt")).unwrap()
            );
        }
        let paket = export.join(protokoll::DATEI);
        let mut s = Survey::default();
        for (n, pfad, state) in [
            (2, "", Status::Applied),
            (3, "Aenderung", Status::Changed),
            (4, "Ruecknahme", Status::Undone),
        ] {
            let model = open(n);
            let f = dir.join(pfad).join("survey.receipt.json");
            let ctx = Context::default();
            assert!(Survey::beleg_ablegen(&ctx, &model, &[f.clone(), f.clone()]).is_err());
            assert!(Survey::beleg_ablegen(&ctx, &model, std::slice::from_ref(&paket)).is_err());
            let bilder = [f.clone(), paket.clone(), export.join("Messbericht.txt")];
            Survey::beleg_ablegen(&ctx, &model, &bilder).unwrap();
            assert!(Survey::beleg_ablegen(&ctx, &model, &bilder).is_err());
            let key = verlauf::sitzung(&model)
                .with("verlauf")
                .with("beleg")
                .with("ablegen");
            let (beleg, datei) = ctx
                .data_mut(|d| d.remove_temp::<(PathBuf, PathBuf)>(key))
                .unwrap();
            assert_eq!(beleg, f);
            assert_eq!(datei, paket);
            let x = s.beleg_lesen(&model, &loc, datei, beleg).unwrap();
            assert!(x.beleg.passt(&model));
            assert!(!x.beleg.passt(&p));
            assert_eq!(
                x.beleg
                    .objects
                    .iter()
                    .find(|o| o.id == "F")
                    .map(|o| o.state),
                Some(state)
            );
            assert_eq!(s.empfang.len(), n - 2);
            if n == 2 {
                let mut fake: Value = serde_json::from_slice(&x.bytes).unwrap();
                fake["objects"][1]["token"] = json!("item/1");
                assert!(s
                    .zuordnen(&a, &serde_json::to_vec(&fake).unwrap(), &model)
                    .is_err());
                assert!(s.beleg_merken(&p, &loc, &x).is_err());
                assert!(s.empfang.is_empty());
            }
            s.beleg_merken(&model, &loc, &x).unwrap();
            assert!(s
                .beleg_lesen(&model, &loc, paket.clone(), f.clone())
                .is_err());
            assert_eq!(s.empfang.len(), n - 1);
        }
        let copy: Survey = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(copy.empfang, s.empfang);
        if dir.join("Fehlt").exists() {
            let fehlt = Plan::oeffnen(&dir.join("Fehlt/Stand.kplan"), &false.into()).unwrap();
            let x = s
                .beleg_lesen(
                    &fehlt,
                    &loc,
                    paket.clone(),
                    dir.join("Fehlt/survey.receipt.json"),
                )
                .unwrap();
            assert!(x.beleg.passt(&fehlt));
            assert!(x
                .beleg
                .objects
                .iter()
                .any(|o| o.id == "F" && o.token == "item/2" && o.state == Status::Missing));
            s.beleg_merken(&fehlt, &loc, &x).unwrap();
        }
        let h = Survey::default();
        let pfad = dir.join("survey.receipt.json");
        let past = h
            .beleg_lesen(&open(4), &loc, paket.clone(), pfad.clone())
            .unwrap();
        assert!(!past.beleg.passt(&open(4)));
        fs::write(export.join("Messbericht.txt"), "Geändert").unwrap();
        assert!(h.beleg_lesen(&open(2), &loc, paket, pfad).is_err());
        fs::remove_dir_all(&test).unwrap();
    }
}
