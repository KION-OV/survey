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
                ui.colored_label(crate::design::WARNUNG, e);
                continue;
            }
            found = true;
            ui.strong(format!(
                "PLAN-Beleg · {} · {}",
                b.current_revision_id, b.current_snapshot_hash
            ));
            if !b.passt(p) {
                ui.colored_label(
                    crate::design::WARNUNG,
                    "Anderer aktueller PLAN-Stand. Nur historische Meldung.",
                );
            }
            let states: BTreeMap<_, _> = b.objects.iter().map(|o| (o.id.as_str(), o)).collect();
            for id in ziele(a).keys() {
                if let Some(o) = states.get(id) {
                    ui.label(format!("{id} → {} · {}", o.token, o.state.text()));
                } else {
                    ui.label(format!("{id} · nur exportiert, ohne Importnachweis"));
                }
            }
        }
        if !found {
            ui.label("Nur exportiert · kein geprüfter Importbeleg.");
        }
    }
}
