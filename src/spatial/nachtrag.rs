use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub(super) struct Form {
    slab: bool,
    values: [Option<f64>; 6],
    reference: String,
    control: String,
    check: [Option<f64>; 6],
}

impl Form {
    pub(super) fn kennung(&self) -> &str {
        &self.reference
    }
    pub(super) fn lagewerte(&self) -> Resultat<([f64; 6], [f64; 6], &str, &str)> {
        let [Some(x), Some(y), Some(z), Some(u), Some(v), _] = self.values else {
            return Err("Lagebeleg unvollständig.".into());
        };
        let [Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)] = self.check else {
            return Err("Lagekontrolle fehlt.".into());
        };
        Ok((
            [x, y, z, u, v, z],
            [a, b, c, d, e, f],
            &self.reference,
            &self.control,
        ))
    }
    pub(super) fn aus_zeichnung(
        werte: [f64; 6],
        kontrolle: [f64; 6],
        beleg: &str,
        pruefbeleg: &str,
    ) -> Self {
        Self {
            slab: false,
            values: werte.map(Some),
            check: kontrolle.map(Some),
            reference: beleg.to_owned(),
            control: pruefbeleg.to_owned(),
        }
    }
    pub(super) fn detection(&self, s: &Survey) -> Resultat<Detection> {
        let [Some(x), Some(y), Some(z), Some(u), Some(v), Some(h)] = self.values else {
            return Err("Alle Messwerte eintragen, auch Null.".into());
        };
        let width = (u - x).hypot(v - y);
        if width <= s.limit
            || h <= s.limit
            || !self
                .values
                .iter()
                .flatten()
                .all(|n| n.is_finite() && n.abs() <= 100000.)
        {
            return Err(
                "Grundkante und zweite Spannweite müssen größer als die Kontrollgrenze sein."
                    .into(),
            );
        }
        self.validate(s.limit)?;
        let id = self.reference.trim().to_lowercase();
        if id.is_empty()
            || s.fit.registration.iter().any(|r| {
                ["errors", "distances"].iter().any(|name| {
                    r[*name].as_array().into_iter().flatten().any(|p| {
                        p["label"].as_str().is_some_and(|l| {
                            l.trim().to_lowercase() == id
                                || l.trim().to_lowercase() == self.control.trim().to_lowercase()
                        })
                    })
                })
            })
        {
            return Err("Eigene Messkennung für den Umriss angeben.".into());
        }
        if s.fit.passed && s.crop {
            let d = if self.slab {
                [-(v - y) * h / width, (u - x) * h / width, 0.]
            } else {
                [0., 0., h]
            };
            for pt in [[x, y, z], [u, v, z]] {
                for k in 0..3 {
                    if [pt[k], pt[k] + d[k]]
                        .iter()
                        .any(|a| *a < s.bounds[0][k] || *a > s.bounds[1][k])
                    {
                        return Err("Umriss liegt außerhalb des Messbereichs.".into());
                    }
                }
            }
        }
        Ok(Detection {
            kind: if self.slab { "Decke" } else { "Wand" }.into(),
            geom: [x, y, z, (v - y).atan2(u - x).to_degrees(), width, h, 0.],
            quality: json!({"manual":self}),
            evidence: json!([{"field":self.reference}]),
            ..Default::default()
        })
    }
}

impl Survey {
    pub(super) fn single(&mut self, d: Detection) -> Resultat<()> {
        let old = std::mem::replace(&mut self.fit.items, vec![d.clone()]);
        let merken = self.fit.auswahl.take();
        let face = self.follow_face;
        self.follow_face = 0;
        let before = self.runs.len();
        let result = if self.ready() && !self.fit.registration.is_empty() {
            let saved = self.fit.registration[0].clone();
            self.fit.registration[0]["selectedSurface"] = json!({"geometry":d.geom,"manual":d.quality["manual"],"joint":d.quality["joint"],"target":self.follow});
            let prev = self.items.len();
            self.apply();
            self.fit.registration[0] = saved;
            if self.items.len() > prev {
                self.selected = prev;
            }
            if self.runs.len() == before {
                Err("Dieser Messlauf ist bereits zugeordnet.".into())
            } else {
                Ok(())
            }
        } else {
            Err("Einpassung, Messprotokoll, Bereich, Typ und Geschoss prüfen.".into())
        };
        self.fit.items = old;
        self.fit.auswahl = merken;
        self.follow_face = face;
        result
    }
    pub(super) fn form_ui(&mut self, ui: &mut Ui) -> Option<Resultat<String>> {
        let mut result = None;
        ui.collapsing(crate::sprache::t("Fläche aus Feldmaßen ergänzen"),|ui|{
        ui.label(crate::sprache::t("PLAN-Koordinaten in m. A und B liegen auf derselben Höhe. Die Tiefe verläuft links von A nach B."));
        let f=&mut self.form;
        ui.horizontal(|ui|{
            ui.selectable_value(&mut f.slab,false,crate::sprache::t("Wand"));
            ui.selectable_value(&mut f.slab,true,crate::sprache::t("Decke"));
        });
        field(ui,crate::sprache::t("Messkennung der Grundkante und Spannweite"),&mut f.reference);
        for (k,name) in ["A · X","A · Y","A · Z","B · X","B · Y",if f.slab{"Tiefe"}else{"Höhe"}].iter().enumerate(){
            ui.push_id(k,|ui|ui.horizontal_wrapped(|ui|messung::optional(ui,name,&mut f.values[k])));
        }
        {
            field(ui,crate::sprache::t("Unabhängige Messkennung"),&mut f.control);
            for (k,name) in ["Kontrolle A · X","A · Y","A · Z","Kontrolle B · X","B · Y","B · Z"].iter().enumerate(){
                ui.push_id(("control",k),|ui|ui.horizontal_wrapped(|ui|messung::optional(ui,name,&mut f.check[k])));
            }
            ui.label(f.report());
        }
        match self.form.detection(self){
            Err(e)=>{ui.label(crate::sprache::meldung(e));}
            Ok(d)=>{
                ui.label(crate::sprache::satz!("{} · {:.4} × {:.4} m · {:.3}° · Dicke offen",d.kind,d.geom[4],d.geom[5],d.geom[3]));
                if ui.button(crate::sprache::t("Gemessenen Umriss als Entwurf anlegen")).clicked(){
                    let transfer=if self.fit.passed{self.single(d)}else{self.direct(d)};result=Some(transfer.map(|_|{self.form=Default::default();"Umriss zur unabhängigen Kontrolle bereit.".into()}));
                }
            }
        }
    });
        result
    }
    pub(super) fn joint_job(&self) -> Resultat<Value> {
        let i = self
            .items
            .iter()
            .find(|i| i.id == self.follow)
            .ok_or("Wand auswählen")?;
        if i.kind != "Wand"
            || i.old_base.is_some()
            || i.correcting
            || !i.pending.is_empty()
            || i.level != self.level
            || !self.fit.passed
            || !self.focus_valid()
            || !self.consent
        {
            return Err(
                "Gleiches Geschoss auswählen und zuerst offene Vergleiche abschließen.".into(),
            );
        }
        if self.runs.get(&i.run).is_some_and(|r| r.field.is_some()) {
            return Err(
                "Zum Feldaufmaß eine eingepasste Messfläche als Zusatzbeleg auswählen.".into(),
            );
        }
        let mut blocks = vec![];
        for key in std::iter::once(&i.run).chain(i.supplements.keys()) {
            let run = self.runs.get(key).ok_or("Bisheriger Messlauf fehlt")?;
            if sha(run) != *key || !run.consent {
                return Err("Messlauf verändert.".into());
            }
            self.mobil.verify_files(&run.files)?;
            blocks.push(json!({"run":key,"files":run.files,"groups":run.groups,"registration":run.registration,"bounds":run.bounds}));
        }
        blocks.push(json!({"run":"new","files":self.capture.files,"groups":self.capture.groups,"registration":self.fit.registration,"bounds":self.crop.then_some(self.bounds)}));
        Ok(
            json!({"action":"joint","blocks":blocks,"geom":i.geom,"base":i.run,"resolution":self.resolution,"context":sha(self)}),
        )
    }
}

pub(super) fn joint(d: &Detection) -> bool {
    d.quality["joint"] == true
}

// Only replace a single, unambiguous counterpart. All control values and PLAN links survive.
pub(super) fn update(i: &mut Item, d: &Detection, key: &str, n: usize) -> Resultat<()> {
    if i.locked || d.quality["frame"] != json!(i.geom) {
        return Err("Wand geändert oder gesperrt. Vergleich neu berechnen.".into());
    }
    let r = review::projected(i.geom, d, *d.holes.get(n).ok_or("Öffnung fehlt")?)
        .ok_or("Achsrichtung prüfen")?;
    if r[0] < 0. || r[1] < 0. || r[0] + r[2] > i.geom[4] + 1e-8 || r[1] + r[3] > i.geom[5] + 1e-8 {
        return Err("Öffnung außerhalb der Wand.".into());
    }
    let overlap = |a: [f64; 4], b: [f64; 4]| {
        (0..2).all(|k| a[k].max(b[k]) < (a[k] + a[k + 2]).min(b[k] + b[k + 2]))
    };
    let hits = i
        .holes
        .iter()
        .enumerate()
        .filter(|(_, h)| overlap(h.rect, r))
        .map(|(k, _)| k)
        .collect::<Vec<_>>();
    match hits.as_slice() {
        [] => i.holes.push(Hole {
            id: format!("{}/N{}-{}", i.id, &sha(&key)[..12], n + 1),
            kind: "Öffnung".into(),
            rect: r,
            ..Default::default()
        }),
        [idx] => {
            let h = &mut i.holes[*idx];
            if h.locked
                || d.holes
                    .iter()
                    .filter_map(|a| review::projected(i.geom, d, *a))
                    .filter(|a| overlap(*a, h.rect))
                    .count()
                    != 1
            {
                return Err("Laibung fixiert oder Zuordnung mehrdeutig.".into());
            }
            h.rect = r;
            h.confirmed = false;
        }
        _ => return Err("Mehrere Öffnungen überlagert. Zuordnung manuell prüfen.".into()),
    }
    i.changed();
    Ok(())
}

impl Form {
    fn delta(&self, ends: [f64; 6]) -> Resultat<[f64; 2]> {
        let mut result = [0.; 2];
        for k in 0..6 {
            let v = self.check[k].ok_or("Beide Endpunkte unabhängig in XYZ kontrollieren.")?;
            if !v.is_finite() || v.abs() > 100000. {
                return Err("Kontrollkoordinate prüfen.".into());
            }
            result[k / 3] += (ends[k] - v).powi(2);
        }
        Ok(result.map(f64::sqrt))
    }
    fn deviations(&self) -> Resultat<[f64; 2]> {
        let [Some(x), Some(y), Some(z), Some(u), Some(v), Some(_)] = self.values else {
            return Err("Grundkante und Spannweite fehlen.".into());
        };
        self.delta([x, y, z, u, v, z])
    }
    pub(super) fn report(&self) -> String {
        match self.deviations() {
            Ok([a, b]) => format!(
                "Feldaufmaß {} · Lagekontrolle {} · A {:.2} mm · B {:.2} mm",
                self.reference,
                self.control,
                a * 1000.,
                b * 1000.
            ),
            Err(e) => e,
        }
    }
    fn validate(&self, limit: f64) -> Resultat<()> {
        if limit <= 0.
            || !limit.is_finite()
            || self.control.trim().is_empty()
            || self.reference.trim().is_empty()
            || self.control.trim().to_lowercase() == self.reference.trim().to_lowercase()
        {
            return Err(
                "Positive Lagegrenze und zwei getrennte Messkennungen erforderlich.".into(),
            );
        }
        if self.deviations()?.iter().any(|d| *d > limit + 1e-9) {
            return Err("Grundkante außerhalb der Lagegrenze.".into());
        }
        Ok(())
    }
    pub(super) fn verify(&self, r: &Run) -> Resultat<()> {
        if !r.consent
            || r.area.trim().is_empty()
            || r.origin.trim().is_empty()
            || r.witness.trim().is_empty()
            || r.level.trim().is_empty()
            || !r.files.is_empty()
            || !r.groups.is_empty()
            || !r.paths.is_empty()
            || !r.registration.is_empty()
        {
            return Err(
                "Direktes Feldaufmaß unvollständig oder mit Aufnahmedaten vermischt.".into(),
            );
        }
        self.validate(r.limit)
    }
    pub(super) fn check_item(&self, i: &Item, limit: f64) -> Resultat<()> {
        self.validate(limit)?;
        if [&i.proof.reference, &i.proof.depth_control]
            .into_iter()
            .chain(i.holes.iter().map(|h| &h.control.reference))
            .any(|s| s.trim().to_lowercase() == self.control.trim().to_lowercase())
        {
            return Err("Lage- und Maßkontrolle getrennt belegen.".into());
        }
        let [x, y, z, a, w, _, t] = i.geom;
        let (s, c) = a.to_radians().sin_cos();
        let ends = if i.proof.reversed {
            [
                x + c * w - s * t,
                y + s * w + c * t,
                z,
                x - s * t,
                y + c * t,
                z,
            ]
        } else {
            [x, y, z, x + c * w, y + s * w, z]
        };
        if self.delta(ends)?.iter().any(|d| *d > limit + 1e-9) {
            return Err(
                "Bearbeitete Grundkante außerhalb der Lagekontrolle. Feldaufmaß korrigieren."
                    .into(),
            );
        }
        Ok(())
    }
}
impl Survey {
    pub(super) fn direct(&mut self, d: Detection) -> Resultat<()> {
        let run = Run {
            field: Some(self.form.clone()),
            area: self.area.clone(),
            level: self.level.clone(),
            origin: self.origin.clone(),
            witness: self.witness.clone(),
            limit: self.limit,
            consent: self.consent,
            paths: vec![],
            groups: vec![],
            files: vec![],
            registration: vec![],
            bounds: None,
            resolution: 0.,
        };
        run.verify()?;
        if self.runs.contains_key(&sha(&run)) {
            return Err("Feldaufmaß bereits vorhanden.".into());
        }
        if self
            .items
            .iter()
            .any(|i| i.correcting && i.id != self.follow)
        {
            return Err("Zuerst die Korrektur abschließen.".into());
        }
        if !self.follow.is_empty()
            && !self.items.iter().any(|i| {
                i.id == self.follow
                    && i.kind == d.kind
                    && i.level == self.level
                    && i.pending.is_empty()
            })
        {
            return Err("Aufnahmeziel, Messvergleich und Geschoss prüfen.".into());
        }
        self.follow_face = 0;
        self.fit.items = vec![d];
        let prev = self.items.len();
        self.commit_run(run);
        if self.items.len() > prev {
            self.selected = prev;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn feldbuch_bis_ausgabe() {
        let p = Plan::beispiel();
        let mut stand = crate::entwurf::Stand::default();
        stand.fach.sichten(std::iter::empty());
        let s = &mut stand.fach.survey;
        s.area = "Bereich".into();
        s.level = "EG".into();
        s.witness = "Synthetische Messung".into();
        s.origin = "Test".into();
        s.limit = 0.01;
        s.consent = true;
        s.form = Form {
            reference: "F".into(),
            control: "K".into(),
            slab: false,
            values: [1., 2., 0., 4., 6., 3.].map(Some),
            check: [1., 2., 0., 4., 6., 0.02].map(Some),
        };
        assert!(s.form.detection(s).is_err());
        s.form.check[5] = Some(0.002);
        s.direct(s.form.detection(s).unwrap()).unwrap();
        let i = &mut s.items[0];
        assert_eq!(i.geom[4], 5.);
        i.set(6, 0.2).unwrap();
        i.witness = "Test".into();
        i.proof.reference = "M".into();
        i.proof.depth_ref = "D".into();
        i.proof.depth_control = "D2".into();
        i.proof.measured = [5., 3., 0.2];
        i.proof.tolerance = 0.01;
        i.accepted = true;
        i.checked = true;
        let path =
            std::env::temp_dir().join(format!("survey-{}-feldbuch.json", std::process::id()));
        crate::entwurf::speichern(&path, &p, &stand).unwrap();
        let mut saved = crate::entwurf::lesen(&path, &p).unwrap().fach.survey;
        std::fs::remove_file(path).unwrap();
        let package = saved.package(&p, true).unwrap();
        assert_eq!(
            package["items"][0]["source"]["quality"]["manual"]["control"],
            "K"
        );
        assert!(messung::text(&saved, &p).contains("B 2.00 mm"));
        saved.items[0].geom[0] += 0.02;
        assert!(saved.package(&p, true).is_err());
    }
}
