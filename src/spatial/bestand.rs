//! Editierbare Bestandsvorschläge außerhalb des PLAN-Vertrags für Wände.
use super::*;
use crate::modellblick::{self, Inhalt, Wahl};
use ansicht3d::bau;
use feld::Pair;
mod dach;
mod detail;
mod ifc;
pub(super) use dach::Incline;
use detail::{Feature, Profile};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) enum Art {
    Decke,
    Dach,
    Treppe,
    Anlage,
    Heizkörper,
    Leitung,
    Fassade,
}
impl Art {
    pub(super) fn anzeige(self) -> &'static str {
        crate::sprache::t(match self {
            Self::Decke => "Decke",
            Self::Dach => "Dach",
            Self::Treppe => "Treppe",
            Self::Anlage => "Gerät",
            Self::Heizkörper => "Heizkörper",
            Self::Fassade => "Fassade",
            Self::Leitung => "Leitung",
        })
    }
    fn labels(self) -> (&'static str, &'static str) {
        match self {
            Self::Decke => ("Spannweite quer", "Dicke"),
            Self::Dach => ("Breite längs Traufe", "Anstieg bis First"),
            Self::Treppe => ("Laufbreite", "Geschosshöhe"),
            Self::Anlage | Self::Heizkörper => ("Sichtbare Tiefe", "Sichtbare Höhe"),
            Self::Fassade => ("Maximale Laibungstiefe", "Fassadenhöhe"),
            Self::Leitung => ("Außendurchmesser", "Sichtbare Achslänge"),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(super) struct Part {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    slope: Option<Box<dach::Trace>>,
    id: String,
    kind: Art,
    room: String,
    level: String,
    source: String,
    check: String,
    visible: String,
    axis: [Option<f64>; 5],
    holdout: [Option<f64>; 5],
    tolerance_mm: Option<f64>,
    sigma_mm: Option<f64>,
    width: Pair,
    height: Pair,
    steps: Option<f64>,
    steps_check: Option<f64>,
    reference: Option<(String, String)>,
    decision: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    profiles: Vec<Profile>,
}
#[derive(Serialize, Debug)]
struct Shape {
    length_m: f64,
    width_m: f64,
    height_m: f64,
    angle_deg: f64,
    step_m: Option<[f64; 2]>,
    faces: Vec<[[f64; 3]; 4]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    triangles: Vec<[[f64; 3]; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    measured: Option<Value>,
}
fn point(a: &[Option<f64>; 5]) -> Resultat<[f64; 5]> {
    let mut v = [0.; 5];
    for (k, n) in a.iter().enumerate() {
        v[k] = n
            .filter(|n| n.is_finite() && n.abs() < 100000.)
            .ok_or("Lage und unabhängige Kontrollkoordinaten vollständig eintragen.")?;
    }
    Ok(v)
}
impl Part {
    fn new(kind: Art, s: &Survey) -> Self {
        let id = format!(
            "B-{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        Self {
            id,
            kind,
            slope: None,
            room: s.area.clone(),
            level: s.level.clone(),
            source: String::new(),
            check: String::new(),
            visible: String::new(),
            axis: [None; 5],
            holdout: [None; 5],
            tolerance_mm: None,
            sigma_mm: None,
            width: Pair::default(),
            height: Pair::default(),
            steps: None,
            steps_check: None,
            reference: None,
            decision: None,
            profiles: if kind == Art::Leitung {
                vec![Profile::empty(Feature::Trasse)]
            } else {
                vec![]
            },
        }
    }
    pub(super) fn revision(&mut self) {
        self.decision = None;
        self.holdout = [None; 5];
        self.check.clear();
        for row in self.profiles.iter_mut().flat_map(|p| &mut p.rows) {
            row.control = [None; 7];
        }
    }
    pub(super) fn refresh(&mut self, m: &mobil::Mobil) {
        if self.width.current(m).is_err() || self.height.current(m).is_err() {
            self.decision = None
        }
    }
    fn fingerprint(&self) -> String {
        let mut p = self.clone();
        p.decision = None;
        sha(&p)
    }
    fn shape(&self, m: &mobil::Mobil) -> Resultat<Shape> {
        if self.room.trim().is_empty()
            || self.level.trim().is_empty()
            || self.visible.trim().is_empty()
            || self.source.trim().is_empty()
            || self.check.trim().is_empty()
            || self.check.trim().to_lowercase() == self.source.trim().to_lowercase()
        {
            return Err(
                "Raum, Geschoss, sichtbare Grenzen und getrennte Lagebelege fehlen.".into(),
            );
        }
        let limit = self
            .tolerance_mm
            .filter(|v| v.is_finite() && *v > 0.)
            .ok_or("Positive Kontrollgrenze festlegen.")?;
        if self
            .sigma_mm
            .is_none_or(|n| !n.is_finite() || n <= 0. || n > limit)
        {
            return Err("Lageunsicherheit fehlt oder übersteigt die Grenze.".into());
        }
        let a = point(&self.axis)?;
        let b = point(&self.holdout)?;
        for k in [0, 3] {
            let d = (a[k] - b[k]).hypot(a[k + 1] - b[k + 1]).hypot(if k == 0 {
                a[2] - b[2]
            } else {
                0.
            });
            if d * 1000. > limit + 1e-8 {
                return Err(format!(
                    "Lageabweichung {:.2} mm über der Grenze.",
                    d * 1000.
                ));
            }
        }
        let [x, y, z, ex, ey] = a;
        let dx = ex - x;
        let dy = ey - y;
        let l = dx.hypot(dy);
        self.width.current(m)?;
        self.height.current(m)?;
        let [w, wc] = self.width.check(limit)?;
        let [h, hc] = self.height.check(limit)?;
        let lc = (b[3] - b[0]).hypot(b[4] - b[1]);
        if [w, h, wc, hc].into_iter().any(|d| d <= 0. || d > 10000.)
            || [l, lc]
                .into_iter()
                .any(|d| d > 10000. || self.kind != Art::Leitung && d < 1e-7)
            || (l - lc).abs() * 1000. > limit + 1e-8
        {
            return Err("Nur positive Längen innerhalb des Messbereichs verwenden.".into());
        }
        let measuring = [
            self.source.as_str(),
            &self.width.value.source,
            &self.height.value.source,
        ];
        let controls = [
            self.check.as_str(),
            &self.width.control.source,
            &self.height.control.source,
        ];
        if measuring.iter().any(|v| {
            controls
                .iter()
                .any(|c| v.trim().to_lowercase() == c.trim().to_lowercase())
        }) {
            return Err("Messung und Kontrolle teilen einen Beleg.".into());
        }
        let ids = [
            &self.width.value,
            &self.width.control,
            &self.height.value,
            &self.height.control,
        ];
        let mut used = BTreeSet::new();
        for r in ids {
            if let Some(c) = &r.mobile {
                if !used.insert(&c.id) {
                    return Err("Dasselbe Mobilmaß ist mehrfach zugeordnet.".into());
                }
            }
        }
        let at =
            |u: f64, v: f64, d: f64| [x + (dx * u - dy * v) / l, y + (dy * u + dx * v) / l, z + d];
        let face = |u: f64, v: f64, lo: f64, hi: f64| {
            [at(u, 0., lo), at(v, 0., hi), at(v, w, hi), at(u, w, lo)]
        };
        let mut faces = vec![];
        let mut step_m = None;
        match self.kind {
            Art::Decke | Art::Anlage | Art::Heizkörper => {
                let base = face(0., l, 0., 0.);
                let top = face(0., l, h, h);
                faces.extend([base, top]);
                for i in 0..4 {
                    let j = (i + 1) % 4;
                    faces.push([base[i], base[j], top[j], top[i]])
                }
            }
            Art::Dach => faces.push(face(0., l, 0., h)),
            Art::Fassade | Art::Leitung => {}
            Art::Treppe => {
                let n = self
                    .steps
                    .filter(|n| {
                        n.fract() == 0. && (2. ..=512.).contains(n) && self.steps_check == Some(*n)
                    })
                    .ok_or("Anzahl der Steigungen messen und unabhängig nachzählen.")?;
                let run = l / (n - 1.);
                let rise = h / n;
                step_m = Some([run, rise]);
                for k in 0..n as usize {
                    let u = k as f64 * run;
                    let low = k as f64 * rise;
                    let high = low + rise;
                    faces.push(face(u, u, low, high));
                    if k + 1 < n as usize {
                        faces.push(face(u, u + run, high, high));
                    }
                }
            }
        }
        let mut shape = Shape {
            length_m: l,
            width_m: w,
            height_m: h,
            angle_deg: if matches!(self.kind, Art::Treppe | Art::Dach) {
                h.atan2(l).to_degrees()
            } else {
                0.
            },
            step_m,
            faces,
            triangles: vec![],
            measured: None,
        };
        if !self.profiles.is_empty() || matches!(self.kind, Art::Leitung | Art::Fassade) {
            self.detail(b, wc, hc, limit, true, &mut shape)?;
            self.detail(a, w, h, limit, false, &mut shape)?;
        } else if self.kind == Art::Dach {
            shape.measured = Some(
                json!({"eaves_m":[[at(0.,0.,0.),at(0.,w,0.)]],"ridge_m":[[at(l,0.,h),at(l,w,h)]],"netSurface_m2":l.hypot(h)*w}),
            );
        }
        Ok(shape)
    }
    fn edit(&mut self, ui: &mut Ui, p: &Plan, m: &mobil::Mobil, items: &[Item]) {
        let before = self.clone();
        field(ui, crate::sprache::t("Raum / Abschnitt"), &mut self.room);
        level(ui, p, &mut self.level);
        field(
            ui,
            crate::sprache::t("Sichtbare Grenzen und Bauteilbezeichnung"),
            &mut self.visible,
        );
        field(
            ui,
            crate::sprache::t("Lagemessung · Quelle und Datum"),
            &mut self.source,
        );
        field(
            ui,
            crate::sprache::t("Unabhängiger Lagebeleg"),
            &mut self.check,
        );
        ui.label(crate::sprache::t("A ist die untere linke Ecke. B liegt in Laufrichtung bzw. am First im Grundriss. Breite links der Achse in PLAN XYZ. Alle Koordinaten in m."));
        if self.kind == Art::Leitung {
            ui.label(crate::sprache::t("Die Achse beginnt an A. Bei senkrechten Abschnitten haben A und B dieselben X- und Y-Koordinaten."));
        }
        if matches!(self.kind, Art::Anlage | Art::Heizkörper) {
            ui.horizontal_wrapped(|ui| {
                for art in [Art::Anlage, Art::Heizkörper] {
                    ui.selectable_value(&mut self.kind, art, art.anzeige());
                }
            });
            if self.kind == Art::Heizkörper {
                ui.label(crate::sprache::t("A und B liegen an der vorderen Unterkante des Heizkörpers. Sichtbare Tiefe und Höhe getrennt kontrollieren. Anschlüsse nur als eigene sichtbare Abschnitte erfassen."));
            }
            ui.colored_label(
                crate::design::WARNUNG,
                crate::sprache::t(
                    "Nur vollständig sichtbare Geräteumrisse. Keine verdeckten Leitungen ergänzen.",
                ),
            );
        }
        for (title, v) in [("Lage", &mut self.axis), ("Kontrolle", &mut self.holdout)] {
            ui.push_id(title, |ui| {
                ui.label(crate::sprache::t(title));
                ui.horizontal_wrapped(|ui| {
                    for (k, label) in ["A X", "A Y", "A Z", "B X", "B Y"].iter().enumerate() {
                        messung::optional(ui, label, &mut v[k]);
                    }
                });
            });
        }
        if let Some(trace) = &self.slope {
            trace.explain(ui);
        } else {
            ComboBox::from_id_salt("bezugsflaeche")
                .selected_text(
                    self.reference
                        .as_ref()
                        .map_or(crate::sprache::t("Feldaufmaß"), |r| r.0.as_str()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.reference, None, crate::sprache::t("Feldaufmaß"));
                    for i in items
                        .iter()
                        .filter(|i| i.level == self.level && i.old_base.is_none())
                    {
                        if ui
                            .selectable_label(
                                false,
                                crate::sprache::satz!(
                                    "{} · {} · Lage aus Messfläche",
                                    crate::sprache::t(&i.kind),
                                    i.id
                                ),
                            )
                            .clicked()
                        {
                            let [x, y, z, angle, l, ..] = i.geom;
                            let (sn, cs) = angle.to_radians().sin_cos();
                            self.axis = [x, y, z, x + l * cs, y + l * sn].map(Some);
                            self.reference = Some((i.id.clone(), dependency(i)));
                        }
                    }
                });
        }
        ui.horizontal_wrapped(|ui| {
            messung::optional(ui, "Lage ± mm", &mut self.sigma_mm);
            messung::optional(ui, "Grenze mm", &mut self.tolerance_mm);
        });
        let (w, h) = self.kind.labels();
        ui.collapsing(w, |ui| self.width.ui(ui, m));
        ui.collapsing(h, |ui| self.height.ui(ui, m));
        if self.kind == Art::Treppe {
            ui.label(crate::sprache::t(
                "Gerader Lauf. Oberes Podest ist der letzte Austritt.",
            ));
            ui.horizontal_wrapped(|ui| {
                messung::optional(ui, "Steigungen", &mut self.steps);
                messung::optional(ui, "Kontrollzählung", &mut self.steps_check);
            });
        }
        detail::edit(self, ui);
        if *self != before {
            self.decision = None;
        }
    }
}
fn dependency(i: &Item) -> String {
    sha(&(&i.run, &i.level, &i.geom[..6], &i.old_base, &i.pending))
}
impl Survey {
    fn part_sources(&self, b: &Part, p: &Plan, verify: bool) -> Resultat<()> {
        let mut files: &[Value] = &[];
        if !p.ebenen.contains(&b.level) {
            return Err("Geschoss fehlt.".into());
        }
        if let Some(trace) = &b.slope {
            let run = trace.verify(b, verify)?;
            files = &run.files;
            self.mobil.verify_files(files)?;
            self.mobil.check_lines(&run.registration, run.limit)?;
            if verify {
                self.mobil.pruefe_strecken(&run.registration)?;
            }
        }
        if let Some((id, hash)) = &b.reference {
            let i = self
                .items
                .iter()
                .find(|i| i.id == *id)
                .ok_or("Bezugsfläche entfernt.")?;
            if i.level != b.level || dependency(i) != *hash || i.correcting || !i.pending.is_empty()
            {
                return Err("Bezugsfläche geändert. Lage erneut zuordnen.".into());
            }
            let r = self.runs.get(&i.run).ok_or("Messlauf fehlt.")?;
            files = &r.files;
            self.mobil.verify_files(files)?;
            self.mobil.check_lines(&r.registration, r.limit)?;
            if verify {
                if sha(r) != i.run {
                    return Err("Messlauf verändert.".into());
                }
                r.verify()?;
                self.mobil.pruefe_strecken(&r.registration)?;
                bruecke::nachweis_pruefen(self, i)?;
            }
        }
        self.mobil.check_place(files, &[&b.width, &b.height])?;
        if verify {
            for p in [&b.width, &b.height] {
                self.mobil.pruefe_paar(p)?;
            }
        }
        Ok(())
    }
    fn part_shape(&self, b: &Part, p: &Plan) -> Resultat<Shape> {
        self.part_sources(b, p, true)?;
        b.shape(&self.mobil)
    }
    // Quellen immer prüfen. Bei unveränderten Maßen bleiben die Flächen im lokalen Ansichtsspeicher.
    fn displayed_shape(&self, b: &Part, p: &Plan, ui: &Ui) -> Resultat<Arc<Shape>> {
        self.part_sources(b, p, false)?;
        let key = ui.id().with(("Bestandsgeometrie", &b.id));
        let fingerprint = b.fingerprint();
        if let Some((old, geometry)) = ui.data_mut(|d| d.get_temp::<(String, Arc<Shape>)>(key)) {
            if old == fingerprint {
                return Ok(geometry);
            }
        }
        let geometry = Arc::new(b.shape(&self.mobil)?);
        ui.data_mut(|d| d.insert_temp(key, (fingerprint, geometry.clone())));
        Ok(geometry)
    }
    fn parts_package(&self, p: &Plan) -> Resultat<Value> {
        if p.bezug.beispiel {
            return Err("Beispielstand ist keine Bestandsaufnahme.".into());
        }
        if p.path.is_some() {
            current(p)?;
        }
        let mut entries = vec![];
        let mut extended = false;
        let mut ids = BTreeSet::new();
        let mut geometry = BTreeSet::new();
        for b in self.parts.iter().filter(|b| b.decision.is_some()) {
            let shape = self.part_shape(b, p)?;
            // Ein als Heizkörper bestimmtes Gerät bleibt derselbe Umriss.
            let klasse = if b.kind == Art::Heizkörper {
                Art::Anlage
            } else {
                b.kind
            };
            extended |= b.kind == Art::Heizkörper
                || shape.measured.is_some()
                    && (!b.profiles.is_empty() || matches!(b.kind, Art::Fassade | Art::Leitung));
            if b.id.trim().is_empty()
                || b.decision.as_ref() != Some(&b.fingerprint())
                || !ids.insert(&b.id)
                || !geometry.insert(sha(&(&klasse, &shape.faces, &shape.triangles)))
            {
                return Err(format!("{} · geänderte oder doppelte Auswahl.", b.id));
            }
            let source=b.reference.as_ref().and_then(|(id,_)|self.items.iter().find(|i|i.id==*id)).map(|i|json!({"run":i.run,"sources":self.runs[&i.run].files,"registration":self.runs[&i.run].registration}));
            let mut proposal = serde_json::to_value(b).map_err(|e| e.to_string())?;
            let measurement = if let Some(trace) = &b.slope {
                extended = true;
                proposal
                    .as_object_mut()
                    .ok_or("Ungültiger Entwurf.")?
                    .remove("slope");
                Some(trace.exported())
            } else {
                source
            };
            entries.push(json!({"proposal":proposal,"geometry":shape,"measurement":measurement}));
        }
        if entries.is_empty() {
            return Err("Zuerst einen Vorschlag prüfen und auswählen.".into());
        }
        Ok(
            json!({"schemaVersion":if extended{"kionov.survey-components/2"}else{"kionov.survey-components/1"},"base":p.bezug,"modelId":p.raumkennung,"unit":"m","frame":"PLAN XYZ Z-up","automaticApproval":false,"items":entries}),
        )
    }
    pub(super) fn parts_ui(&mut self, ui: &mut Ui, p: &Plan, bilder: &mut Messbilder) {
        ui.collapsing(crate::sprache::t("Decken, Dächer, Treppen und sichtbare Anlagen"), |ui| {
            ui.label(crate::sprache::t("Editierbare Bestandsvorschläge · eigene Ausgabe ohne PLAN-Import."));
            ui.horizontal_wrapped(|ui| {
                for art in [
                    Art::Decke,
                    Art::Dach,
                    Art::Treppe,
                    Art::Anlage,
                    Art::Heizkörper,
                    Art::Leitung,
                    Art::Fassade,
                ] {
                    if ui.button(crate::sprache::satz!("{} anlegen",art.anzeige())).clicked() {
                        self.parts.push(Part::new(art, self));
                        self.part = self.parts.len() - 1;
                    }
                }
            });
            if self.parts.is_empty() {
                return;
            }
            self.part = self.part.min(self.parts.len() - 1);
            ui.horizontal_wrapped(|ui| {
                for (n, b) in self.parts.iter().enumerate() {
                    ui.selectable_value(
                        &mut self.part,
                        n,
                        format!("{} · {} · {}", b.kind.anzeige(), b.room, n + 1),
                    );
                }
            });
            let n = self.part;
            let b = &mut self.parts[n];
            ui.push_id(&b.id.clone(), |ui| b.edit(ui, p, &self.mobil, &self.items));
            if ui.button(crate::sprache::t("Vorschlag entfernen")).clicked() {
                self.parts.remove(n);
                return;
            }
            let shapes = self
                .parts
                .iter()
                .map(|b| self.displayed_shape(b, p, ui))
                .collect::<Vec<_>>();
            match &shapes[n] {
                Err(e) => {
                    ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(e));
                    if self.parts[n].decision.is_some() && ui.button(crate::sprache::t("Auswahl aufheben")).clicked() {
                        self.parts[n].decision = None;
                    }
                }
                Ok(g) => {
                    ui.label(crate::sprache::satz!(
                        "Länge {:.4} m · Breite {:.4} m · Höhe {:.4} m · Neigung {:.2}°",
                        g.length_m, g.width_m, g.height_m, g.angle_deg
                    ));
                    if let Some(v) = g.measured.as_ref() {
                        if let Some(area) = v["netSurface_m2"].as_f64() {
                            ui.label(crate::sprache::satz!(
                                "Nettofläche ohne Durchbrüche und Aufbauten · {area:.3} m²"
                            ));
                        }
                        if let Some(stairs) = v["steps"].as_array() {
                            for (i, s) in stairs.iter().enumerate() {
                                let rise = s["rise_m"].as_f64().unwrap() * 1000.;
                                let depth = s["going_m"]
                                    .as_f64()
                                    .map(|d| format!("{:.1} mm", d * 1000.))
                                    .unwrap_or_else(|| "Austritt".into());
                                ui.label(crate::sprache::satz!(
                                    "{} · Steigung {rise:.1} mm · {} {depth}",
                                    i + 1,
                                    if s["landing"] == true {
                                        "Podest"
                                    } else {
                                        "Auftritt"
                                    }
                                ));
                            }
                        }
                    }
                    if let Some([run, rise]) = g.step_m {
                        ui.label(crate::sprache::satz!(
                            "Auftritt {:.1} mm · Steigung {:.1} mm",
                            1000. * run,
                            1000. * rise
                        ));
                    }
                    let b = &mut self.parts[n];
                    let mut ok = b.decision.as_ref() == Some(&b.fingerprint());
                    if ui
                        .checkbox(
                            &mut ok,
                            crate::sprache::t("Lage und sichtbare Grenzen geprüft · für separate Ausgabe auswählen"),
                        )
                        .changed()
                    {
                        b.decision = ok.then(|| b.fingerprint());
                    }
                }
            }
            if shapes.iter().any(Result::is_ok) {
                if let Ok(stand) = modellblick::stand(
                    &p.bezug.projekt_id,
                    "survey/bestand",
                    &p.bezug.revision,
                    &(
                        &self.parts,
                        shapes.iter().map(|r| r.is_ok()).collect::<Vec<_>>(),
                    ),
                ) {
                    if let Ok(Wahl::Objekt(j)) = bilder.bestand.zeigen(
                        ui,
                        stand,
                        || {
                            let mut bild = Inhalt::default();
                            for (j, shape) in shapes.iter().enumerate() {
                                if let Ok(g) = shape {
                                    let b = &self.parts[j];
                                    let mut o = modellblick::objekt(
                                        b.id.clone(),
                                        "Bestand",
                                        format!("{} · {}", b.kind.anzeige(), b.room),
                                    );
                                    for f in &g.faces {
                                        bau::flaeche(&mut o, *f, [100, 173, 180]);
                                    }
                                    for tri in &g.triangles {
                                        o.dreiecke.push((*tri, [100, 173, 180]));
                                    }
                                    messbild::spiegeln(&mut o);
                                    bild.teile.push((o, Some(j)));
                                }
                            }
                            Ok(bild)
                        },
                        Some(n),
                        320.,
                        |_| {},
                    ) {
                        self.part = j
                    }
                }
            }
            self.bestand_ifc(ui, p);
            let id = ui.id().with("ausgabe");
            if ui.button(crate::sprache::t("Bestandsvorschläge speichern …")).clicked() {
                let status = self.parts_package(p).and_then(|data| {
                    let dir = rfd::FileDialog::new().pick_folder().ok_or("Abgebrochen.")?;
                    let path = dir.join("survey.components.json");
                    protokoll::neu(
                        &path,
                        &serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?,
                    )?;
                    Ok(format!(
                        "Gespeichert und wieder gelesen · {}",
                        path.display()
                    ))
                });
                ui.data_mut(|d| d.insert_temp(id, status.unwrap_or_else(|e| e)));
            }
            if let Some(msg) = ui.data_mut(|d| d.get_temp::<String>(id)) {
                ui.label(msg);
            }
        });
    }
}

impl Survey {
    pub(super) fn part_advice(&mut self, p: &Plan, kind: &str, num: usize) -> Resultat<String> {
        let art=match kind{"slab"=>Art::Decke,"roof"=>Art::Dach,"stair"=>Art::Treppe,"plant"=>Art::Anlage,"radiator"=>Art::Heizkörper,"pipe"=>Art::Leitung,"facade"=>Art::Fassade,_=>return Err("Meinst du eine Decke, eine Dachfläche, eine Fassade, einen Treppenlauf, einen Heizkörper, ein sichtbares Gerät oder eine sichtbare Leitung?".into())};
        let indices = self
            .parts
            .iter()
            .enumerate()
            .filter(|(_, b)| b.kind == art)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if indices.is_empty() {
            let art = art.anzeige();
            return Err(crate::sprache::satz!("Für {art} fehlen Messwerte. Bitte im Aufmaß die Lage, die sichtbaren Grenzen und die Kontrollmaße erfassen."));
        }
        if num == 0 && indices.len() > 1 || num > indices.len() {
            let art = art.anzeige();
            return Err(crate::sprache::satz!(
                "Welche der {} Aufnahmen für {art} meinst du, in Listenreihenfolge?",
                indices.len()
            ));
        }
        self.part = indices[num.saturating_sub(1)];
        let b = &self.parts[self.part];
        let g = self.part_shape(b, p)?;
        Ok(crate::sprache::satz!("{} · {} · {} · {:.4} × {:.4} × {:.4} m · Beleg {} · Kontrolle {}. Vorschlag im Aufmaß prüfen. Keine PLAN-Übernahme.",b.room,b.kind.anzeige(),b.visible,g.length_m,g.width_m,g.height_m,b.source,b.check))
    }
}

#[test]
fn gemessene_oberflaechen_und_stufen() {
    let mut p = Part::new(Art::Treppe, &Survey::default());
    let m = mobil::Mobil::default();
    let pair = |mm| Pair {
        value: feld::Reading {
            source: "Laser".into(),
            mm: Some(mm),
            sigma: Some(1.),
            mobile: None,
        },
        control: feld::Reading {
            source: "Band".into(),
            mm: Some(mm + 1.),
            sigma: Some(1.),
            mobile: None,
        },
    };
    p.room = "Test".into();
    p.level = "EG".into();
    p.source = "P1".into();
    p.check = "P2".into();
    p.visible = "Synthetisch".into();
    p.axis = [1., 2., 0., 1., 5.].map(Some);
    p.holdout = p.axis;
    p.width = pair(1100.);
    p.height = pair(1980.);
    p.tolerance_mm = Some(4.);
    p.sigma_mm = Some(1.);
    p.steps = Some(11.);
    assert!(p.shape(&m).is_err());
    p.steps_check = Some(11.);
    let g = p.shape(&m).unwrap();
    assert_eq!(g.step_m, Some([0.3, 0.18]));
    assert_eq!(g.faces.len(), 21);
    p.kind = Art::Dach;
    assert_eq!(p.shape(&m).unwrap().faces[0][1], [1., 5., 1.98]);
    for k in [Art::Decke, Art::Anlage] {
        p.kind = k;
        assert_eq!(p.shape(&m).unwrap().faces.len(), 6);
    }
    let series = |kind, values: &[&[f64]]| Profile {
        kind,
        rows: values
            .iter()
            .map(|line| {
                let mut r = detail::Reading::default();
                for (n, v) in line.iter().enumerate() {
                    r.measured[n] = Some(*v);
                    r.control[n] = Some(*v);
                }
                r
            })
            .collect(),
    };
    let mut exported = Vec::new();
    let mut add = |p: &Part| {
        let mut b = p.clone();
        b.id = format!("Test-{:?}", b.kind);
        exported.push(json!({"proposal":b,"geometry":b.shape(&m).unwrap()}));
    };
    add(&p);
    let mut heater = p.clone();
    heater.kind = Art::Heizkörper;
    heater.axis = [2., 3., 0.17, 3.2, 3.].map(Some);
    heater.holdout = heater.axis;
    heater.width = pair(105.);
    heater.height = pair(600.);
    let shape = heater.shape(&m).unwrap();
    assert_eq!(shape.faces.len(), 6);
    assert!((shape.faces[1][2][2] - 0.77).abs() < 1e-10);
    assert!((shape.faces[1][2][1] - 3.105).abs() < 1e-10);
    add(&heater);
    heater.width.control.mm = None;
    assert!(heater.shape(&m).is_err());
    p.kind = Art::Decke;
    p.profiles = vec![
        series(
            Feature::Rand,
            &[
                &[0., 0.],
                &[3000., 0.],
                &[3000., 600.],
                &[1500., 600.],
                &[1500., 1100.],
                &[0., 1100.],
            ],
        ),
        series(
            Feature::Ausschnitt,
            &[&[200., 200.], &[600., 200.], &[600., 500.], &[200., 500.]],
        ),
    ];
    add(&p);
    let g = p.shape(&m).unwrap();
    assert!(!g.triangles.is_empty() && g.faces.is_empty());
    assert!((g.measured.unwrap()["netSurface_m2"].as_f64().unwrap() - 2.43).abs() < 1e-8);
    p.profiles.push(p.profiles[1].clone());
    assert!(p.shape(&m).is_err());
    p.profiles.pop();
    p.profiles[1].rows[2].control[1] = Some(514.);
    assert!(p.shape(&m).is_err());
    p.kind = Art::Dach;
    p.profiles = vec![series(
        Feature::Gaube,
        &[&[400., 1300., 200., 950., 1400., 575., 1800.]],
    )];
    add(&p);
    let g = p.shape(&m).unwrap();
    assert_eq!(g.faces.len(), 8);
    assert_eq!(g.measured.unwrap()["dormers"][0]["ridge_m"][1][2], 1.8);
    p.kind = Art::Leitung;
    p.height = pair(5000.);
    p.width = pair(60.);
    p.profiles = vec![series(Feature::Trasse, &[&[-4000.]])];
    add(&p);
    let g = p.shape(&m).unwrap();
    assert_eq!(g.faces.len(), 32);
    assert_eq!(g.measured.unwrap()["axis_m"][1][2], -4.);
    p.kind = Art::Fassade;
    p.width = pair(160.);
    p.profiles = vec![series(
        Feature::Laibung,
        &[&[700., 900., 1000., 1300., 115.]],
    )];
    add(&p);
    let g = p.shape(&m).unwrap();
    assert!((g.measured.unwrap()["netSurface_m2"].as_f64().unwrap() - 13.7).abs() < 1e-8);
    p.kind = Art::Treppe;
    p.steps = Some(4.);
    p.steps_check = p.steps;
    p.height = pair(710.);
    p.width = pair(950.);
    p.profiles = vec![series(
        Feature::Stufen,
        &[&[0., 180.], &[300., 355.], &[2700., 530.], &[3000., 710.]],
    )];
    p.profiles[0].rows[1].landing = true;
    add(&p);
    let g = p.shape(&m).unwrap();
    assert_eq!(g.faces.len(), 7);
    assert!(g.step_m.is_none());
    assert_eq!(g.measured.unwrap()["steps"][1]["landing"], true);
    assert_eq!(exported.len(), 7);
    ifc::probe(exported);
    p.holdout[0] = Some(1.01);
    assert!(p.shape(&m).is_err());
}
