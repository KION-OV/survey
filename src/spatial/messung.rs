//! Kontrolle ohne Einfluss auf die Transformation. Alle Längen sind in Metern.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub(super) struct Distance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mobile: Option<crate::aufnahme::Measure>,
    pub group: usize,
    pub label: String,
    pub indices: [usize; 2],
    pub measured: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub(super) struct Opening {
    pub reference: String,
    pub from_end: bool,
    pub measured: [Option<f64>; 4],
}

fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}
fn same(a: &str, b: &str) -> bool {
    norm(a) == norm(b)
}
fn labels(h: &Hole) -> [&'static str; 4] {
    [
        if h.control.from_end {
            "Abstand vom Wandende"
        } else {
            "Abstand vom Wandanfang"
        },
        "Brüstung",
        "Breite",
        "Höhe",
    ]
}
fn model(h: &Hole, width: f64) -> [f64; 4] {
    let mut a = h.rect;
    if h.control.from_end {
        a[0] = width - a[0] - a[2];
    }
    a
}
pub(super) fn residuals(h: &Hole, width: f64) -> [Option<f64>; 4] {
    let a = model(h, width);
    std::array::from_fn(|k| h.control.measured[k].map(|m| a[k] - m))
}

pub(super) fn check(i: &Item) -> Resultat<()> {
    let mut used = BTreeSet::new();
    used.insert(norm(&i.proof.reference));
    if i.geom[6] > 0. && !used.insert(norm(&i.proof.depth_control)) {
        return Err("Für die Dicke eine eigene Kontrollkennung verwenden.".into());
    }
    for h in &i.holes {
        if h.sill.is_some() && h.kind != "Fenster" {
            return Err(format!("{} · Typ der verdeckten Öffnung klären.", h.id));
        }
        h.sill_check(i.proof.tolerance)?;
        if let Some(pair) = &h.sill {
            if same(&pair.control.source, &h.evidence)
                || same(&pair.control.source, &i.proof.depth_ref)
                || same(&pair.value.source, &h.control.reference)
                || (!same(&pair.control.source, &h.control.reference)
                    && !used.insert(norm(&pair.control.source)))
            {
                return Err("Brüstung braucht einen unabhängigen Kontrollbeleg.".into());
            }
        }
        let id = &h.control.reference;
        if id.trim().is_empty()
            || !used.insert(norm(id))
            || same(id, &h.evidence)
            || same(id, &i.proof.depth_ref)
        {
            return Err(format!(
                "{} · unabhängige Kontrollkennung fehlt oder ist bereits belegt.",
                h.id
            ));
        }
        let mut m = [0.; 4];
        for (n, title) in labels(h).iter().enumerate() {
            let value =
                h.control.measured[n].ok_or_else(|| format!("{} · {title} noch offen.", h.id))?;
            if !value.is_finite() || value < 0. || (n >= 2 && value <= 0.) {
                return Err(format!("{} · {title} unzulässig.", h.id));
            }
            m[n] = value;
            let delta = model(h, i.geom[4])[n] - value;
            if delta.abs() > i.proof.tolerance + 1e-9 {
                return Err(format!(
                    "{} · {title} um {:+.2} mm abweichend.",
                    h.id,
                    delta * 1000.
                ));
            }
        }
        if m[0] + m[2] > i.proof.measured[0] + i.proof.tolerance
            || m[1] + m[3] > i.proof.measured[1] + i.proof.tolerance
        {
            return Err(format!(
                "{} · Kontrollmaße überschreiten die gemessene Wand.",
                h.id
            ));
        }
    }
    Ok(())
}

pub(super) fn optional(ui: &mut Ui, title: &str, value: &mut Option<f64>) {
    ui.label(title);
    let id = ui.next_auto_id().with("messwert");
    let mut text = if ui.memory(|m| m.has_focus(id)) {
        ui.data_mut(|d| d.get_temp::<String>(id))
    } else {
        None
    }
    .unwrap_or_else(|| value.map(|v| v.to_string()).unwrap_or_default());
    let r = ui.add(
        TextEdit::singleline(&mut text)
            .id(id)
            .hint_text(crate::sprache::t("offen"))
            .desired_width(86.)
            .char_limit(24),
    );
    if r.changed() {
        *value = text
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && v.abs() <= 100000.);
    }
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    if !text.trim().is_empty() && value.is_none() {
        ui.colored_label(crate::design::WARNUNG, crate::sprache::t("Zahl prüfen"));
    }
}
fn diff(ui: &mut Ui, d: f64, limit: f64) {
    let s = format!("Δ {:+.2} mm", d * 1000.);
    if limit > 0. && d.abs() > limit + 1e-9 {
        ui.colored_label(crate::design::WARNUNG, s);
    } else {
        ui.label(s);
    }
}
pub(super) fn controls(ui: &mut Ui, i: &mut Item) {
    let width = i.geom[4];
    let limit = i.proof.tolerance;
    let mut changed = false;
    if i.holes.is_empty() {
        return;
    }
    ui.label(crate::sprache::t(
        "Öffnungskontrolle · Feldmaße in m · Differenz = Entwurf − Feldmaß",
    ));
    for h in &mut i.holes {
        let before = h.control.clone();
        ui.push_id(("control", &h.id.clone()), |ui| {
            CollapsingHeader::new(crate::sprache::satz!(
                "{} · {} · {} von 4 Maßen",
                h.kind,
                h.id,
                h.control.measured.iter().flatten().count()
            ))
            .id_salt("opening-measures")
            .show(ui, |ui| {
                field(
                    ui,
                    crate::sprache::t("Kontrollkennung"),
                    &mut h.control.reference,
                );
                if ui
                    .checkbox(
                        &mut h.control.from_end,
                        crate::sprache::t("Abstand ab Wandende zur rechten Laibung"),
                    )
                    .changed()
                {
                    h.control.measured[0] = None;
                }
                let values = model(h, width);
                for (k, name) in labels(h).iter().enumerate() {
                    ui.push_id(k, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            optional(ui, name, &mut h.control.measured[k]);
                            ui.label(crate::sprache::satz!("Entwurf {:.4}", values[k]));
                            if let Some(v) = h.control.measured[k] {
                                diff(ui, values[k] - v, limit);
                            }
                        });
                    });
                }
            });
        });
        if before != h.control {
            changed = true;
        }
    }
    if changed {
        i.changed();
    }
    if let Err(msg) = check(i) {
        ui.colored_label(crate::design::WARNUNG, msg);
    }
}

pub(super) fn distances(
    ui: &mut Ui,
    root: Id,
    lines: &mut Vec<Distance>,
    group: usize,
    size: usize,
    m: &mobil::Mobil,
) {
    for c in m
        .measures()
        .filter(|c| c.role == crate::aufnahme::Role::Control && !auftrag::marked(c))
    {
        if lines
            .iter()
            .any(|l| l.mobile.as_ref().is_some_and(|x| x.id == c.id))
        {
            continue;
        }
        if ui
            .button(crate::sprache::satz!(
                "Kontrolle zuordnen · {} – {} · {} ± {} mm",
                c.a,
                c.b,
                c.mm,
                c.sigma
            ))
            .clicked()
        {
            lines.push(Distance {
                group,
                label: c.id.clone(),
                measured: Some(c.mm / 1000.),
                mobile: Some(c.clone()),
                ..Default::default()
            });
        }
    }
    if ui
        .button(crate::sprache::t("Unabhängige Kontrollstrecke ergänzen"))
        .clicked()
    {
        lines.push(Distance {
            group,
            ..Default::default()
        });
    }
    let mut remove = None;
    for (n, line) in lines
        .iter_mut()
        .enumerate()
        .filter(|(_, r)| r.group == group)
    {
        let zeile = ui.push_id(("distance", n), |ui| {
            if let Some(c) = &line.mobile {
                ui.label(format!(
                    "{} – {} · {} ± {} mm · {}",
                    c.a, c.b, c.mm, c.sigma, c.evidence
                ));
            } else {
                field(ui, crate::sprache::t("Strecken-ID"), &mut line.label);
            }
            ui.horizontal_wrapped(|ui| {
                for (ix, title) in line.indices.iter_mut().zip(["Von #", "Bis #"]) {
                    ui.add(
                        DragValue::new(ix)
                            .prefix(title)
                            .range(0..=size.saturating_sub(1)),
                    );
                }
                if line.mobile.is_none() {
                    optional(ui, crate::sprache::t("Feldmaß in m"), &mut line.measured);
                }
                if ui.button(crate::sprache::t("Strecke entfernen")).clicked() {
                    remove = Some(n);
                }
            });
        });
        pruefstellen::sprung(ui, root, true, n, &zeile.response);
    }
    if let Some(n) = remove {
        lines.remove(n);
    }
}

pub(super) fn report(group: &Value, limit: f64) -> String {
    bericht(group, limit, crate::sprache::aktiv())
}
fn bericht(group: &Value, limit: f64, sprache: crate::sprache::Sprache) -> String {
    use std::fmt::Write;
    let wort = |w: &'static str| crate::sprache::durch(w, sprache);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{}",
        crate::sprache::satz!(
            sprache,
            "Maßstab {} · Grenze {:.2} mm",
            group["scale"],
            limit * 1000.
        )
    );
    for (role, title) in [(false, "Einpassung"), (true, "Unabhängige Kontrollpunkte")] {
        let _ = writeln!(out, "{}", wort(title));
        let mut sq = 0.;
        let mut count = 0;
        let mut max = 0_f64;
        for pt in group["errors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|pt| pt["check"] == role)
        {
            let Some(r) = pt["residual"].as_f64() else {
                continue;
            };
            let Ok(d) = serde_json::from_value::<[f64; 3]>(pt["delta"].clone()) else {
                continue;
            };
            count += 1;
            sq += r * r;
            max = max.max(r);
            let _ = writeln!(
                out,
                "{}",
                crate::sprache::satz!(
                    sprache,
                    "{} #{} · Ziel {} m · Δ XYZ ({:+.2}, {:+.2}, {:+.2}) mm · Betrag {:.2} mm {}",
                    pt["label"].as_str().unwrap_or(wort("offen")),
                    pt["index"]
                        .as_u64()
                        .map(|i| i.to_string())
                        .unwrap_or_else(|| wort("Bildpunkt").to_string()),
                    pt["target"],
                    d[0] * 1000.,
                    d[1] * 1000.,
                    d[2] * 1000.,
                    r * 1000.,
                    if r > limit { wort("über Grenze") } else { "" }
                )
            );
            if let Some(tri) = pt.get("triangulation") {
                let maximum = tri["maxPx"].as_f64().unwrap_or(f64::INFINITY);
                let _ = writeln!(
                    out,
                    "{}",
                    crate::sprache::satz!(
                        sprache,
                        "{} Ansichten · Winkel {:.1}° · größte Bildabweichung {:.2} px / 3 px {}",
                        pt["marks"].as_array().map_or(0, Vec::len),
                        tri["angleDeg"].as_f64().unwrap_or_default(),
                        maximum,
                        if maximum > 3. {
                            wort("über Grenze")
                        } else {
                            ""
                        }
                    )
                );
                for (m, e) in pt["marks"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .zip(tri["errorsPx"].as_array().into_iter().flatten())
                {
                    let _ = writeln!(
                        out,
                        "  {} · PTS {} · {} px · Δ {:.2} px",
                        m["view"].as_str().unwrap_or("–"),
                        m["pts"]
                            .as_i64()
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "–".into()),
                        m["xy"],
                        e.as_f64().unwrap_or(f64::INFINITY)
                    );
                }
            }
        }
        if count > 0 {
            let _ = writeln!(
                out,
                "{}",
                crate::sprache::satz!(
                    sprache,
                    "{count} Punkte · RMS {:.2} mm · Maximum {:.2} mm",
                    (sq / count as f64).sqrt() * 1000.,
                    max * 1000.
                )
            );
        }
    }
    for line in group["distances"].as_array().into_iter().flatten() {
        if let Some(d) = line["deltaM"].as_f64() {
            let _ = writeln!(out,"{}",crate::sprache::satz!(sprache,"Kontrollstrecke {} · Punkte {} · berechnet {} m · gemessen {} m · Δ {:+.2} mm {}",
                line["label"],
                line["indices"],
                line["lengthM"],
                line["measured"],
                d * 1000.,
                if d.abs() > limit { wort("über Grenze") } else { "" }
            ));
        }
    }
    out
}

pub(super) fn object_report(i: &Item) -> Value {
    let rows = |names: &[&str], model: &[f64], observed: &[Option<f64>]| {
        names.iter().enumerate().map(|(k,label)|{
 let delta=observed[k].map(|v|model[k]-v);
 json!({"dimension":label,"modelM":model[k],"measuredM":observed[k],"deltaM":delta,"pass":delta.map(|d|d.abs()<=i.proof.tolerance+1e-9)})
 }).collect::<Vec<_>>()
    };
    let mut names = vec!["Breite", if i.kind == "Wand" { "Höhe" } else { "Tiefe" }];
    if i.geom[6] > 0. {
        names.push("Dicke");
    }
    let measures = i.proof.measured.map(|x| (x > 0.).then_some(x));
    let openings = i
        .holes
        .iter()
        .map(|h| {
            json!({"id":h.id,"checkId":h.control.reference,"fromEnd":h.control.from_end,
 "dimensions":rows(&labels(h),&model(h,i.geom[4]),&h.control.measured)})
        })
        .collect::<Vec<_>>();
    json!({"id":i.id,"level":i.level,"run":i.run,"checkId":i.proof.reference,"depthCheckId":i.proof.depth_control,
 "toleranceM":i.proof.tolerance,"dimensions":rows(&names,&i.geom[4..],&measures),"openings":openings})
}
pub(super) fn annotate(i: &Item, value: &mut Value) {
    value["measurementReport"] = object_report(i);
    for (h, row) in i.holes.iter().zip(value["holes"].as_array_mut().unwrap()) {
        row["controlResidualsM"] = json!(residuals(h, i.geom[4]));
    }
}

pub(super) fn item_text(i: &Item) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{} · {} · {} · Grenze {:.2} mm",
        i.level,
        i.kind,
        i.id,
        i.proof.tolerance * 1000.
    );
    if bruecke::zeichnungsbeleg(i) {
        out.push_str(&bruecke::protokoll(i));
    }
    for h in &i.holes {
        if let Some(pair) = &h.sill {
            let _ = writeln!(
                out,
                "{} · Brüstung ab Fertigfußboden · {} ± {} mm ({}) · Kontrolle {} ± {} mm ({})",
                h.id,
                pair.value.mm.map_or("offen".into(), |x| x.to_string()),
                pair.value.sigma.map_or("offen".into(), |x| x.to_string()),
                pair.value.source,
                pair.control.mm.map_or("offen".into(), |x| x.to_string()),
                pair.control.sigma.map_or("offen".into(), |x| x.to_string()),
                pair.control.source
            );
        }
    }
    for rim in i.source.quality["sharedRims"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if let Some(m) = rim["extensionM"].as_f64() {
            let _=writeln!(out,"Gemeinsamer Rand · Achse {} · Ende {} · zusätzlich beobachtet {:.2} mm · {} von 10 Streifen · Prüfung {}",rim["axis"],rim["end"],m*1000.,rim["bands"],i.proof.alignment);
        }
    }
    let summary = object_report(i);
    for section in
        std::iter::once(&summary).chain(summary["openings"].as_array().into_iter().flatten())
    {
        let _ = writeln!(out, "{} · Kontrolle {}", section["id"], section["checkId"]);
        for row in section["dimensions"].as_array().into_iter().flatten() {
            let _ = write!(
                out,
                "{} · Entwurf {} m",
                row["dimension"].as_str().unwrap_or(""),
                row["modelM"]
            );
            if let Some(d) = row["deltaM"].as_f64() {
                let _ = writeln!(
                    out,
                    " · Feldmaß {} m · Δ {:+.2} mm {}",
                    row["measuredM"],
                    d * 1000.,
                    if row["pass"] == false {
                        "über Grenze"
                    } else {
                        ""
                    }
                );
            } else {
                out.push_str(" · offen\n");
            }
        }
    }
    if i.geom[6] <= 0. {
        out.push_str("Dicke offen\n");
    } else {
        let _ = writeln!(
            out,
            "Dicke · Quelle {} · Kontrolle {}",
            i.proof.depth_ref, i.proof.depth_control
        );
    }
    out
}
pub(super) fn text(s: &Survey, p: &Plan) -> String {
    text_mit_belegen(s, p, &s.mobil)
}
// Die PLAN-Auswahl enthält nur freigegebene Läufe und Öffnungen. Die
// zugehörigen Bildprüfwerte kommen aus dem gerade geprüften Originaldepot.
pub(super) fn text_mit_belegen(s: &Survey, p: &Plan, depot: &mobil::Mobil) -> String {
    use std::fmt::Write;
    let bildbeleg = |out: &mut String, c: &crate::aufnahme::Measure| {
        if let Some(bild) = &c.image {
            let wert = depot.pruefwert(c).ok().flatten().unwrap_or("offen");
            let _ = writeln!(out, "Belegdatei {bild} · SHA-256 {wert}");
        }
    };
    let mut out=format!("KIONOV.survey · Messbericht · Entwurf\n{} · {} · {}\n{}\nDifferenzen = eingepasster Punkt − Ziel bzw. Entwurf − Kontrollmaß\n",p.bezug.projekt_id,p.bezug.revision,p.bezug.digest,if p.bezug.beispiel{"Beispieldaten"}else{"PLAN-Bezug"});
    let mut included = BTreeSet::new();
    for i in s.items.iter().filter(|i| i.accepted) {
        for key in std::iter::once(&i.run).chain(i.supplements.keys()) {
            if !included.insert(key) {
                continue;
            }
            if let Some(run) = s.runs.get(key) {
                let _ = writeln!(
                    out,
                    "\nMesslauf {key} · {} · {} · {}",
                    run.area, run.level, run.witness
                );
                if let Some(f) = &run.field {
                    let _ = writeln!(out, "{}", f.report());
                } else if let Some(raw) = run
                    .registration
                    .first()
                    .and_then(|r| r["selectedSurface"].get("manual"))
                {
                    if let Ok(f) = serde_json::from_value::<nachtrag::Form>(raw.clone()) {
                        let _ = writeln!(out, "{}", f.report());
                    }
                }
                for bild in bildhinweis::liste(&run.files) {
                    let _ = writeln!(
                        out,
                        "Ohne Bildgeometrie · {}",
                        bild.text(crate::sprache::Sprache::De)
                    );
                }
                for (g, r) in run.registration.iter().enumerate() {
                    if let Some(text) = run.groups.get(g).and_then(super::kamera::protokoll) {
                        let _ = writeln!(out, "{text}");
                    }
                    let _ = writeln!(
                        out,
                        "Gruppe {}\n{}",
                        g + 1,
                        bericht(r, run.limit, crate::sprache::Sprache::De)
                    );
                    for d in r["distances"].as_array().into_iter().flatten() {
                        if let Ok(c) =
                            serde_json::from_value::<crate::aufnahme::Measure>(d["mobile"].clone())
                        {
                            let _ = writeln!(out, "Kontrolle · Mobilmaß {} · Ort {}", c.id, c.area);
                            bildbeleg(&mut out, &c);
                        }
                    }
                }
            }
        }
        let _ = writeln!(out, "\n{}\n{}\nBeleg {}", item_text(i), i.run, i.witness);
        for h in &i.holes {
            if let Some(pair) = &h.sill {
                for (rolle, r) in [("Messung", &pair.value), ("Kontrolle", &pair.control)] {
                    if let Some(c) = &r.mobile {
                        let _ = writeln!(
                            out,
                            "{} · {} · Mobilmaß {} · Ort {}",
                            h.id, rolle, c.id, c.area
                        );
                        bildbeleg(&mut out, c);
                    }
                }
            }
        }
        if i.kind == "Wand" {
            if let Some(z) = p.ebene(&i.level).and_then(|e| e.z) {
                let _ = writeln!(
                    out,
                    "OK Fertigfußboden {z:+.4} m · Δ eingepasst {:+.2} mm · Δ Entwurf {:+.2} mm",
                    (i.source.geom[2] - z) * 1000.,
                    (i.geom[2] - z) * 1000.
                );
            }
        }
    }
    out
}

pub(super) fn verify(group: &Value, limit: f64) -> Resultat<()> {
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-8;
    let mut ids = BTreeSet::new();
    let mut fit = BTreeSet::new();
    for pt in group["errors"].as_array().ok_or("Punktbericht fehlt")? {
        if !ids.insert(norm(pt["label"].as_str().ok_or("Punktkennung fehlt")?)) {
            return Err("Doppelte Punktkennung.".into());
        }
        if pt["check"] == false {
            if let Some(i) = pt["index"].as_u64() {
                fit.insert(i);
            } else if !pt["triangulation"].is_object() {
                return Err("Punktindex fehlt".into());
            }
        }
        let delta = serde_json::from_value::<[f64; 3]>(pt["delta"].clone())
            .map_err(|_| "Punktabweichung fehlt")?;
        let distance = delta[0].hypot(delta[1]).hypot(delta[2]);
        if !close(distance, pt["residual"].as_f64().ok_or("Abweichung fehlt")?) || distance > limit
        {
            return Err("Punktabweichung widersprüchlich oder über der Grenze.".into());
        }
        if let Some(aligned) = pt.get("alignedM") {
            for k in 0..3 {
                let v = aligned[k].as_f64().ok_or("Koordinate fehlt")?
                    - pt["target"][k].as_f64().ok_or("Ziel fehlt")?;
                if !close(v, delta[k]) {
                    return Err("Koordinaten und Abweichung widersprechen sich.".into());
                }
            }
        }
    }
    for line in group["distances"].as_array().into_iter().flatten() {
        let indices = serde_json::from_value::<[u64; 2]>(line["indices"].clone())
            .map_err(|_| "Streckenpunkte fehlen")?;
        let label = norm(line["label"].as_str().ok_or("Streckenkennung fehlt")?);
        if label.is_empty()
            || !ids.insert(label)
            || indices[0] == indices[1]
            || indices.iter().any(|ix| fit.contains(ix))
        {
            return Err("Kontrollstrecke ist nicht unabhängig.".into());
        }
        let [a, b] = serde_json::from_value::<[[f64; 3]; 2]>(line["endsM"].clone())
            .map_err(|_| "Streckenkoordinaten fehlen")?;
        let distance = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
        let measured = line["measured"].as_f64().ok_or("Feldmaß fehlt")?;
        let delta = distance - measured;
        if measured <= 0.
            || distance <= 0.
            || delta.abs() > limit
            || !close(distance, line["lengthM"].as_f64().ok_or("Länge fehlt")?)
            || !close(delta, line["deltaM"].as_f64().ok_or("Differenz fehlt")?)
        {
            return Err("Kontrollstrecke widersprüchlich oder über der Grenze.".into());
        }
    }
    Ok(())
}

impl Survey {
    pub(super) fn matches_capture(&self, run: &Run) -> bool {
        self.consent
            && run.files == self.capture.files
            && run.groups.len() == self.capture.groups.len()
            && run
                .groups
                .iter()
                .zip(&self.capture.groups)
                .all(|(stored, g)| stored["key"] == g.key)
    }
    pub(super) fn revise_registration(&mut self, ix: usize) -> Resultat<()> {
        let item = self.items.get(ix).ok_or("Bauteil fehlt")?;
        let run = self.runs.get(&item.run).ok_or("Messlauf fehlt")?;
        if item.old_base.is_some() || !item.pending.is_empty() {
            return Err("Zuerst Revision und offene Nachaufnahmen klären.".into());
        }
        if self.items.iter().any(|i| i.correcting) {
            return Err("Zuerst die laufende Korrektur abschließen.".into());
        }
        if !self.matches_capture(run) {
            return Err("Zuerst die Originalaufnahmen dieses Laufs in gleicher Reihenfolge auswählen und rekonstruieren.".into());
        }
        let mut refs = vec![];
        let mut spans = vec![];
        for (group, registration) in run.registration.iter().enumerate() {
            for value in registration["errors"]
                .as_array()
                .ok_or("Punktbericht fehlt")?
            {
                let mut r: RefPoint = serde_json::from_value(value.clone())
                    .map_err(|_| "Punktbericht unvollständig")?;
                r.group = group;
                refs.push(r);
            }
            for value in registration["distances"].as_array().into_iter().flatten() {
                let mut d: Distance = serde_json::from_value(value.clone())
                    .map_err(|_| "Streckenbericht unvollständig")?;
                d.group = group;
                spans.push(d);
            }
        }
        self.refs = refs;
        self.distances = spans;
        self.limit = run.limit;
        self.resolution = run.resolution;
        self.area = run.area.clone();
        self.origin = run.origin.clone();
        self.witness = run.witness.clone();
        self.level = item.level.clone();
        self.crop = run.bounds.is_some();
        if let Some(bounds) = run.bounds {
            self.bounds = bounds;
        }
        self.follow = item.id.clone();
        self.follow_face = usize::MAX;
        self.fit = Default::default();
        self.items[ix].correcting = true;
        self.items[ix].accepted = false;
        self.items[ix].checked = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unabhaengige_oeffnung() {
        let mut i = Item {
            geom: [0., 0., 0., 0., 6., 3., 0.2],
            kind: "Wand".into(),
            ..Default::default()
        };
        i.proof.measured = [6., 3., 0.2];
        i.proof.reference = "W".into();
        i.proof.depth_control = "D".into();
        i.proof.tolerance = 0.01;
        i.holes.push(Hole {
            rect: [1., 0., 1.2, 2.1],
            kind: "Tür".into(),
            control: Opening {
                reference: "T".into(),
                measured: [Some(1.), None, Some(1.2), Some(2.1)],
                from_end: false,
            },
            ..Default::default()
        });
        assert!(check(&i).is_err());
        i.holes[0].control.measured[1] = Some(0.);
        assert!(check(&i).is_ok());
        review::turn(&mut i);
        assert!(i.holes[0].control.from_end && check(&i).is_ok());
        i.holes[0].control.measured[2] = Some(1.22);
        assert!(check(&i).is_err());
        let saved = serde_json::to_string(&i).unwrap();
        let mut j: Item = serde_json::from_str(&saved).unwrap();
        let row = object_report(&j);
        assert_eq!(row["openings"][0]["dimensions"][2]["pass"], false);
        assert!(
            (row["openings"][0]["dimensions"][2]["deltaM"]
                .as_f64()
                .unwrap()
                + 0.02)
                .abs()
                < 1e-8
        );
        j.holes[0].control.measured[2] = Some(1.2);
        j.holes[0].control.reference = " W ".into();
        assert!(check(&j).is_err());
    }
}
