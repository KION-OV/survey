//! Geneigte Messfläche. Keine Annahme über Bauteilart, verdeckte Firstlinie,
//! Aufbauten, Dicke oder die Unabhängigkeit von Kontrollbeobachtungen.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(in crate::spatial) struct Incline {
    axis: [f64; 5],
    width: f64,
    rise: f64,
    angle: f64,
    coverage: f64,
    error: f64,
    control: f64,
    evidence: Vec<Support>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Support {
    group: usize,
    count: usize,
    indices: Vec<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(super) struct Trace {
    run: Run,
    patch: Incline,
    id: String,
}

impl Incline {
    fn length(&self) -> f64 {
        (self.axis[3] - self.axis[0]).hypot(self.axis[4] - self.axis[1])
    }
    fn check(&self, r: &Run) -> Resultat<()> {
        let n = self.length();
        if self
            .axis
            .iter()
            .any(|a| !a.is_finite() || a.abs() >= 100000.)
            || n < 0.55
            || self.width < 0.55
            || self.rise < 0.18
            || (self.angle - self.rise.atan2(n).to_degrees()).abs() > 1e-6
            || !(0.60..=1.).contains(&self.coverage)
            || !(0.0..=r.resolution + 1e-8).contains(&self.error)
            || !(0.0..=r.limit).contains(&self.control)
            || self.evidence.is_empty()
        {
            return Err("Neigung, Abdeckung oder Restfehler der Messfläche ungültig.".into());
        }
        let mut unique = BTreeSet::new();
        let mut maximum = 0.0_f64;
        let mut count = 0usize;
        for e in &self.evidence {
            let size = r
                .groups
                .get(e.group)
                .and_then(|g| g["size"].as_u64())
                .ok_or("Messgruppe fehlt.")? as usize;
            if !unique.insert(e.group)
                || e.count == 0
                || e.count > size
                || e.indices.len() != e.count.min(32)
                || e.indices.iter().any(|j| *j >= size)
                || e.indices.iter().collect::<BTreeSet<_>>().len() != e.indices.len()
            {
                return Err("Punktbelege unvollständig oder mehrdeutig.".into());
            }
            maximum = maximum.max(
                r.registration
                    .get(e.group)
                    .and_then(|g| g["checkMax"].as_f64())
                    .ok_or("Kontrollpunkt fehlt.")?,
            );
            count = count.saturating_add(e.count);
        }
        if count < 64 || (maximum - self.control).abs() > 1e-8 {
            return Err("Unzureichend belegte Messfläche.".into());
        }
        Ok(())
    }
    fn face(&self) -> [[f64; 3]; 4] {
        let [x, y, z, ex, ey] = self.axis;
        let dx = -(ey - y) * self.width / self.length();
        let dy = (ex - x) * self.width / self.length();
        [
            [x, y, z],
            [ex, ey, z + self.rise],
            [ex + dx, ey + dy, z + self.rise],
            [x + dx, y + dy, z],
        ]
    }
    fn summary(&self) -> String {
        format!("{:.2}° · {:.3} × {:.3} m im Grundriss · Anstieg {:.3} m · {:.0} % Rasterbelegung · P95 {:.1} mm · Kontrolle {:.1} mm",
         self.angle,self.length(),self.width,self.rise,self.coverage*100.,self.error*1000.,self.control*1000.)
    }
}

impl Trace {
    pub(super) fn verify(&self, b: &Part, verify: bool) -> Resultat<&Run> {
        if self.id != sha(&(&self.run, &self.patch))
            || self.run.level != b.level
            || self.run.area != b.room
            || b.reference.is_some()
            || b.kind != Art::Dach
        {
            return Err("Andere Lage oder geänderter Bezug der Schrägfläche.".into());
        }
        self.patch.check(&self.run)?;
        if verify {
            self.run.verify()?;
        }
        Ok(&self.run)
    }
    pub(super) fn exported(&self) -> Value {
        json!({"run":sha(&self.run),"sources":self.run.files,"registration":self.run.registration,
                "incline":self.patch,"id":self.id})
    }
    pub(super) fn explain(&self, ui: &mut Ui) {
        ui.label(crate::sprache::t(
            "Erfasste Schrägfläche · beobachtete Ausdehnung",
        ));
        ui.label(self.patch.summary());
        ui.label(crate::sprache::t("Untere und obere Kante am Bauwerk prüfen. Nicht erfasste Dachbereiche bleiben offen. Unsicherheiten und unabhängige Kontrollen ergänzen."));
    }
}
impl Survey {
    fn slope_part(&self, n: usize) -> Resultat<Part> {
        if !self.follow.is_empty()
            || !self.fit.passed
            || !self.focus_valid()
            || !self.consent
            || self.witness.trim().is_empty()
            || self.area.trim().is_empty()
            || self.level.trim().is_empty()
        {
            return Err("Zuerst Raum, Geschoss, Lagebeleg und Registrierung prüfen.".into());
        }
        let patch = self.fit.slopes.get(n).ok_or("Schrägfläche fehlt.")?.clone();
        let run = self.fit_run();
        patch.check(&run)?;
        run.verify()?;
        self.mobil.verify_files(&run.files)?;
        self.mobil.check_lines(&run.registration, run.limit)?;
        let id = sha(&(&run, &patch));
        if self
            .parts
            .iter()
            .any(|b| b.slope.as_ref().is_some_and(|s| s.id == id))
        {
            return Err("Diese Schrägfläche ist bereits als Entwurf vorhanden.".into());
        }
        let mut b = Part::new(Art::Dach, self);
        let source = format!("Messfläche {} · {}", &id[..12], self.witness);
        b.source = source.clone();
        b.axis = patch.axis.map(Some);
        b.width.value.mm = Some(patch.width * 1000.);
        b.width.value.source = format!("{source} · Breite");
        b.height.value.mm = Some(patch.rise * 1000.);
        b.height.value.source = format!("{source} · Anstieg");
        b.tolerance_mm = Some(run.limit * 1000.);
        b.slope = Some(Box::new(Trace { run, patch, id }));
        Ok(b)
    }
    pub(in crate::spatial) fn slope_ui(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        bilder: &mut Messbilder,
        preview: &[Item],
    ) -> Option<Resultat<String>> {
        if !self.follow.is_empty()
            || self.fit.slopes.is_empty()
            || !self.fit.passed
            || !self.consent
        {
            return None;
        }
        let mut selected = None;
        ui.collapsing(crate::sprache::satz!("{} geneigte Messflächen untersuchen",self.fit.slopes.len()),|ui|{
            ui.label(crate::sprache::t("Orange markiert geneigte Flächen. Ob sie zu einem Dach gehören und wo Traufe und First liegen, ist noch offen."));
            let key=ui.id().with("neigung");
            let mut n=ui.data(|d|d.get_temp::<usize>(key)).unwrap_or_default().min(self.fit.slopes.len()-1);
            let stand=modellblick::stand(&p.bezug.projekt_id,"survey/schraege",&p.bezug.revision,
                &(&self.fit.slopes,&self.fit.preview,preview));
            let result=stand.and_then(|s|bilder.dach.zeigen(ui,s,||{
                let mut bild=messbild::inhalt(&self.fit.preview,preview)?;
                for t in &mut bild.teile {t.1=None;}
                for (j,d) in self.fit.slopes.iter().enumerate(){
                    if d.length()<=0.{continue}
                    let mut o=modellblick::objekt(format!("neigung-{j}"),"Messfläche",d.summary());
                    bau::flaeche(&mut o,d.face(),[221,141,56]);messbild::spiegeln(&mut o);
                    bild.teile.push((o,Some(j)));
                }
                Ok(bild)
            },Some(n),300.,|_|{}));
            match result{Ok(Wahl::Objekt(j))=>n=j,Err(e)=>{ui.colored_label(crate::design::WARNUNG,crate::sprache::meldung(e));},_=>{}}
            for (j,d) in self.fit.slopes.iter().enumerate(){
                ui.selectable_value(&mut n,j,format!("{} · {}",j+1,d.summary()));
            }
            ui.data_mut(|d|d.insert_temp(key,n));
            let d=&self.fit.slopes[n];
            ui.label(crate::sprache::satz!("Unterer Rand Z {:.3} m · oberer Rand Z {:.3} m",d.axis[2],d.axis[2]+d.rise));
            for e in &d.evidence{ui.label(crate::sprache::satz!("Gruppe {} · {} Stützpunkte",e.group+1,e.count));}
            if ui.button(crate::sprache::t("Als Dach zur Kontrolle vorlegen")).clicked(){selected=Some(n);}
        });
        selected.map(|n|self.slope_part(n).map(|b|{
            self.part=self.parts.len();self.parts.push(b);
            "Dach im Bestand zur Prüfung angelegt. Grenzen, Unsicherheiten und unabhängige Maße fehlen noch.".to_owned()
        }))
    }
}

#[test]
fn dachrand_ist_auch_wandrand() {
    if std::env::var_os("SURVEY_PYTHON").is_none() {
        return;
    }
    let path = std::env::temp_dir().join(format!("survey-dach-{}.xyz", std::process::id()));
    let mut f = std::fs::File::create_new(&path).unwrap();
    for y in 0..=60 {
        for z in 0..=30 {
            writeln!(f, "0 {} {}", y as f64 / 10., z as f64 / 10.).unwrap();
        }
    }
    for y in 0..=60 {
        for x in 0..=40 {
            writeln!(
                f,
                "{} {} {}",
                x as f64 / 10.,
                y as f64 / 10.,
                3. + x as f64 / 20.
            )
            .unwrap();
        }
    }
    drop(f);
    let paths = vec![path.clone()];
    let capture = worker(json!({"action":"capture","paths":paths,"unit":"m"})).unwrap();
    let refs = [
        (0, [0., 0., 0.]),
        (30, [0., 0., 3.]),
        (60 * 31, [0., 6., 0.]),
        (61 * 72 - 1, [4., 6., 5.]),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (n, p))| json!({"label":format!("P{i}"),"index":n,"group":0,"target":p,"check":i==3}))
    .collect::<Vec<_>>();
    let result=worker(json!({"action":"fit","groups":capture["groups"],"refs":refs,"limit":0.01,"resolution":0.012})).unwrap();
    let mut s = Survey {
        capture: serde_json::from_value(capture).unwrap(),
        fit: serde_json::from_value(result).unwrap(),
        paths,
        level: "OG".into(),
        area: "Synthetisch".into(),
        origin: "Probe".into(),
        witness: "Messnetz".into(),
        limit: 0.01,
        resolution: 0.012,
        consent: true,
        ..Default::default()
    };
    assert_eq!(s.fit.items.len(), 1);
    assert!((s.fit.items[0].geom[5] - 3.).abs() < 0.01);
    assert_eq!(s.fit.slopes.len(), 1);
    let d = &s.fit.slopes[0];
    assert!(
        (d.angle - 26.565).abs() < 0.01
            && (d.rise - 2.).abs() < 0.01
            && (d.width - 6.).abs() < 0.01
    );
    let b = s.slope_part(0).unwrap();
    assert!(b.shape(&s.mobil).is_err() && b.decision.is_none());
    s.parts.push(b);
    assert!(s.slope_part(0).is_err());
    let mut b = s.parts.pop().unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(s.slope_part(0).is_err());
    b.slope.as_mut().unwrap().patch.axis[0] += 0.4;
    assert!(b.slope.as_ref().unwrap().verify(&b, false).is_err());
}

impl Survey {
    pub(in crate::spatial) fn vorschlag_dach(&mut self, nr: usize) -> Resultat<String> {
        let len = self.fit.slopes.len();
        if len == 0 || !self.fit.passed {
            return Err(
                "Keine ausreichend belegte Schrägfläche. Welche Aufnahme soll ich einpassen?"
                    .into(),
            );
        }
        if nr > len || nr == 0 && len != 1 {
            return Err(format!(
                "Es gibt {len} Schrägflächen. Welche Nummer aus der Vorschau gehört zum Dach?"
            ));
        }
        let k = nr.saturating_sub(1);
        let b = self.slope_part(k)?;
        let text=format!("{} · {} · {}. Als Dach zur Kontrolle vorlegen. Traufe, First, Unsicherheiten und unabhängige Maße bleiben offen.",b.level,b.room,self.fit.slopes[k].summary());
        self.part = self.parts.len();
        self.parts.push(b);
        Ok(text)
    }
    pub(in crate::spatial) fn agentenstand(&self, p: &Plan, tool: &str) -> Resultat<()> {
        if p.path.is_some() {
            current(p)?;
        }
        if matches!(tool, "sill" | "associate" | "request" | "correct" | "turn") {
            let i = self
                .items
                .get(self.selected)
                .ok_or("Das gewählte Bauteil fehlt.")?;
            if let Some(run) = self.runs.get(&i.run) {
                self.mobil.verify_files(&run.files)?;
                if sha(run) != i.run {
                    return Err("Messlauf verändert.".into());
                }
                run.verify()?;
            }
        } else if tool == "incline" {
            let part = self.parts.get(self.part).ok_or("Dachentwurf fehlt.")?;
            self.part_sources(part, p, true)?;
        } else if tool == "model" {
            let run = self.fit_run();
            run.verify()?;
            self.mobil.verify_files(&run.files)?;
        }
        Ok(())
    }
}
