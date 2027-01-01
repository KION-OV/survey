//! Feldmessung und unabhängige Kontrolle. Die Kontrolle fließt nicht in den Messwert ein.
use super::*;
use crate::aufnahme::{Measure, Role};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub(super) struct Reading {
    pub source: String,
    pub mm: Option<f64>,
    pub sigma: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mobile: Option<Measure>,
}
impl Reading {
    pub(super) fn from(m: &Measure) -> Self {
        Self {
            source: m.evidence.clone(),
            mm: Some(m.mm),
            sigma: Some(m.sigma),
            mobile: Some(m.clone()),
        }
    }
    fn check(&self, control: bool) -> Resultat<f64> {
        if let Some(m) = &self.mobile {
            if self != &Self::from(m)
                || control != (m.role == Role::Control)
                || m.role == Role::Scale
            {
                return Err("Mobiler Beleg verändert oder falsche Messrolle.".into());
            }
        }
        let v = self
            .mm
            .filter(|v| v.is_finite() && *v >= 0.)
            .ok_or("Messwert fehlt.")?;
        if self.source.trim().is_empty() || self.sigma.is_none_or(|s| !s.is_finite() || s <= 0.) {
            return Err("Beleg und positive Messunsicherheit eintragen.".into());
        }
        Ok(v)
    }
    fn current(&self, m: &mobil::Mobil) -> Resultat<()> {
        if let Some(c) = &self.mobile {
            if m.point(&c.id) != Some(c) {
                return Err(format!(
                    "{} · Mobilmaß geändert oder entfernt. Neu zuordnen.",
                    c.evidence
                ));
            }
        }
        Ok(())
    }
    fn ui(&mut self, ui: &mut Ui, m: &mobil::Mobil, control: bool) {
        let title = if control {
            "Unabhängige Kontrolle"
        } else {
            "Messung"
        };
        ui.push_id(title, |ui| {
            ui.strong(title);
            ComboBox::from_id_salt("beleg")
                .selected_text(
                    self.mobile
                        .as_ref()
                        .map_or("Vor Ort eingeben", |c| c.evidence.as_str()),
                )
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(self.mobile.is_none(), "Vor Ort eingeben")
                        .clicked()
                    {
                        *self = Default::default();
                    }
                    for c in m.measures().filter(|c| {
                        !auftrag::marked(c)
                            && c.role != Role::Scale
                            && (c.role == Role::Control) == control
                    }) {
                        if ui
                            .selectable_label(
                                self.mobile.as_ref() == Some(c),
                                format!(
                                    "{} – {} · {} ± {} mm · {}",
                                    c.a, c.b, c.mm, c.sigma, c.evidence
                                ),
                            )
                            .clicked()
                        {
                            *self = Self::from(c);
                        }
                    }
                });
            ui.add_enabled_ui(self.mobile.is_none(), |ui| {
                field(ui, "Beleg / Messreihe", &mut self.source);
                ui.horizontal_wrapped(|ui| {
                    messung::optional(ui, "mm", &mut self.mm);
                    messung::optional(ui, "± mm", &mut self.sigma);
                });
            });
        });
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub(super) struct Pair {
    pub value: Reading,
    pub control: Reading,
}
impl Pair {
    pub fn check(&self, limit: f64) -> Resultat<[f64; 2]> {
        let a = self.value.check(false)?;
        let b = self.control.check(true)?;
        if self.value.source.trim().to_lowercase() == self.control.source.trim().to_lowercase() {
            return Err("Getrennte Messreihen und Belege verwenden.".into());
        }
        if let (Some(a), Some(b)) = (&self.value.mobile, &self.control.mobile) {
            if a.area != b.area || a.id == b.id || a.image.is_some() && a.image == b.image {
                return Err("Unterschiedliche Belege am selben Ort wählen.".into());
            }
        }
        let u = self.value.sigma.unwrap().hypot(self.control.sigma.unwrap());
        if !limit.is_finite() || limit <= 0. || u > limit || (a - b).abs() > limit + 1e-8 {
            return Err(format!(
                "Δ {:+.2} mm · kombinierte Unsicherheit {u:.2} mm · Grenze {limit:.2} mm prüfen.",
                a - b
            ));
        }
        Ok([a / 1000., b / 1000.])
    }
    pub fn current(&self, m: &mobil::Mobil) -> Resultat<()> {
        self.value.current(m)?;
        self.control.current(m)
    }
    pub fn ui(&mut self, ui: &mut Ui, m: &mobil::Mobil) {
        self.value.ui(ui, m, false);
        self.control.ui(ui, m, true);
    }
}
impl Hole {
    pub(super) fn sill_check(&self, limit: f64) -> Resultat<()> {
        if let Some(pair) = &self.sill {
            let [v, c] = pair.check(limit * 1000.)?;
            if self.kind != "Fenster" || self.rect[1] != v || self.control.measured[1] != Some(c) {
                return Err(format!("{} · Brüstung verdeckt oder geändert. Ab Fertigfußboden neu messen und unabhängig kontrollieren.",self.id));
            }
        }
        Ok(())
    }
}
impl Item {
    pub(super) fn sill_preview(
        &self,
        n: usize,
        m: &mobil::Mobil,
        run: Option<&Run>,
    ) -> Resultat<(Item, String)> {
        let h = self.holes.get(n).ok_or("Fenster fehlt.")?;
        if self.locked
            || h.locked
            || h.kind != "Fenster"
            || self.old_base.is_some()
            || self.correcting
            || !self.pending.is_empty()
            || bruecke::zeichnungsbeleg(self)
        {
            return Err("Fenster fixiert, nicht eingepasst oder Vergleich offen.".into());
        }
        let pair = h.sill.as_ref().ok_or(
            "Brüstung ab Fertigfußboden nachmessen. Zweite Messreihe als Kontrolle ergänzen.",
        )?;
        m.check_place(run.map_or(&[], |r| r.files.as_slice()), &[pair])?;
        self.check_sill_target(n, m, run, pair)?;
        let [v, c] = pair.check(self.proof.tolerance * 1000.)?;
        if h.rect[3] <= 0. || h.rect[2] <= 0. {
            return Err("Zuerst lichte Höhe und Breite belegen.".into());
        }
        if v + h.rect[3] > self.geom[5] + 1e-8 {
            return Err("Fenster überragt die Wand.".into());
        }
        let mut next = self.clone();
        let field = &mut next.holes[n];
        field.rect[1] = v;
        field.control.measured[1] = Some(c);
        field.confirmed = false;
        if self
            .holes
            .iter()
            .enumerate()
            .any(|(i, o)| i != n && rueckgabe::schnitt(field.rect, o.rect))
        {
            return Err("Nachbaröffnung würde überdeckt.".into());
        }
        let text=format!("{} · Brüstung {:.4} m → {v:.4} m ab Fertigfußboden · {} · Kontrolle {} · Δ {:+.2} mm. Station und lichte Höhe bleiben erhalten. Ränder anschließend prüfen.",h.id,h.rect[1],pair.value.source,pair.control.source,(v-c)*1000.);
        next.changed();
        Ok((next, text))
    }
    pub(super) fn sill_ui(&mut self, ui: &mut Ui, m: &mobil::Mobil, run: Option<&Run>) {
        if self.locked || bruecke::zeichnungsbeleg(self) {
            return;
        }
        for n in 0..self.holes.len() {
            let h = &self.holes[n];
            if h.kind != "Fenster" || h.locked {
                continue;
            }
            let id = h.id.clone();
            ui.push_id(("feld", &id), |ui| {
                ui.collapsing(format!("{id} · Brüstung nachmessen"), |ui| {
                    ui.label(
                        "Am selben Fenster ab Fertigfußboden messen. Lichte Höhe separat belegen.",
                    );
                    if let Some(pair) = self.retake(n, ui, m, run) {
                        self.holes[n].sill = Some(pair);
                        self.holes[n].confirmed = false;
                        self.holes[n].control.measured[1] = None;
                        self.changed();
                    }
                    if self.holes[n].sill.is_none() {
                        if ui.button("Verdeckung markieren und Maß öffnen").clicked() {
                            self.holes[n].sill = Some(Default::default());
                            self.holes[n].confirmed = false;
                            self.holes[n].control.measured[1] = None;
                            self.changed();
                        }
                        return;
                    }
                    let before = self.holes[n].sill.clone();
                    self.holes[n].sill.as_mut().unwrap().ui(ui, m);
                    if before != self.holes[n].sill {
                        self.holes[n].confirmed = false;
                        self.holes[n].control.measured[1] = None;
                        self.changed();
                    }
                    match self.sill_preview(n, m, run) {
                        Err(e) => {
                            ui.colored_label(crate::design::WARNUNG, e);
                        }
                        Ok((next, label)) => {
                            ui.label(label);
                            let open = self.holes[n].sill_check(self.proof.tolerance).is_err();
                            if open && ui.button("Brüstung im Entwurf übernehmen").clicked() {
                                *self = next;
                            }
                        }
                    }
                });
            });
        }
    }
}
impl Survey {
    pub(super) fn refresh_sources(&mut self) {
        for i in &mut self.items {
            let mut changed = std::iter::once(&i.run)
                .chain(i.supplements.keys())
                .any(|k| {
                    self.runs.get(k).is_some_and(|r| {
                        self.mobil.verify_files(&r.files).is_err()
                            || self.mobil.check_lines(&r.registration, r.limit).is_err()
                    })
                });
            for h in &mut i.holes {
                if h.sill
                    .as_ref()
                    .is_some_and(|p| p.current(&self.mobil).is_err())
                {
                    h.confirmed = false;
                    changed = true
                }
            }
            if changed {
                i.changed()
            }
        }
        for b in &mut self.parts {
            b.refresh(&self.mobil);
        }
        if self
            .mobil
            .check_lines(&self.fit.registration, self.limit)
            .is_err()
        {
            self.fit = Default::default();
        }
        if self.mobil.verify_files(&self.capture.files).is_err() {
            self.reset_selection();
        }
        self.proposal = Value::Null;
    }
}

impl Item {
    /// Nur ein ausdrücklich ausgewähltes PLAN-Objekt. Keine Suche per Nähe.
    pub(super) fn plan_window(&self, n: usize, p: &Plan, token: &str) -> Resultat<(Item, String)> {
        let h = self.holes.get(n).ok_or("Fenster fehlt.")?;
        if self.locked
            || h.locked
            || self.correcting
            || self.old_base.is_some()
            || h.kind != "Fenster"
            || bruecke::zeichnungsbeleg(self)
        {
            return Err("Freies, eingepasstes Fenster im Messlauf wählen.".into());
        }
        let wall = review::wall(self, p).ok_or("Zuerst die vorhandene PLAN-Wand auswählen.")?;
        let mut hits =
            review::children(p, &self.target).filter(|o| o.token == token && o.art == "Fenster");
        let o = hits
            .next()
            .ok_or("Das gewählte PLAN-Fenster gehört nicht zur Wand.")?;
        if hits.next().is_some()
            || !h.target.is_empty() && h.target != token
            || self
                .holes
                .iter()
                .enumerate()
                .any(|(j, x)| j != n && x.target == token)
        {
            return Err(
                "Das Fenster ist bereits anders zugeordnet. Zuordnung zuerst manuell klären."
                    .into(),
            );
        }
        if review::axis_angle(self, wall).abs() >= 90. {
            return Err("Wandachse zuerst wenden und Kontrollabstände prüfen.".into());
        }
        let old = rueckgabe::bestand(wall, o, p)?;
        let mut next = self.clone();
        let label = format!(
            "{} → {} an {} · PLAN {} · Aufmaß {} · Sichtbeleg {}. Nur die Zuordnung ändert sich.",
            h.id,
            token,
            wall.token,
            rueckgabe::masse(old),
            rueckgabe::masse(h.rect),
            h.evidence
        );
        if h.target != token {
            next.holes[n].target = token.into();
            next.holes[n].confirmed = false;
            next.changed();
        }
        Ok((next, label))
    }
}
