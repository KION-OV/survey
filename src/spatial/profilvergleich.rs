//! Lesender BIM-10-Abgleich. Stationen sind Bogenlängen auf der Achse.
use super::*;
use crate::plan::{Bauteil, Pt};
use std::fmt::Write as _;

type XY = [f64; 2];
fn dot(a: XY, b: XY) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn plus(a: XY, b: XY, t: f64) -> XY {
    [a[0] + b[0] * t, a[1] + b[1] * t]
}
fn left(v: XY) -> XY {
    [-v[1], v[0]]
}
fn xy(p: Pt) -> XY {
    [p.x, p.y]
}
fn num(v: &Value, key: &str) -> Resultat<f64> {
    v[key].as_f64().ok_or_else(|| format!("{key} fehlt"))
}

struct Axis {
    a: XY,
    dir: XY,
    chord: f64,
    bow: f64,
    k: f64,
    len: f64,
    depth: [f64; 2],
}
impl Axis {
    fn new(w: &Bauteil, f: &Value) -> Resultat<Self> {
        let chord = w.laenge();
        let mut bow = num(f, "bow")?;
        if !(0.04..=1000.).contains(&chord) || bow.abs() > 200. || bow.abs() > 0.49 * chord {
            return Err("Bogen oder Sehne unzulässig".into());
        }
        if bow.abs() < 1e-8 {
            bow = 0.;
        }
        let k = 8. * bow / (chord * chord + 4. * bow * bow);
        let len = if k == 0. {
            chord
        } else {
            4. * (2. * bow / chord).atan() / k
        };
        let depth = [
            w.dicke,
            if f["end_depth"].is_null() {
                w.dicke
            } else {
                num(f, "end_depth")?
            },
        ];
        if depth.iter().any(|d| !(0.025..=3.).contains(d)) {
            return Err("Wanddicke prüfen".into());
        }
        Ok(Self {
            a: xy(w.a),
            dir: [(w.b.x - w.a.x) / chord, (w.b.y - w.a.y) / chord],
            chord,
            bow,
            k,
            len,
            depth,
        })
    }
    fn station(&self, s: f64) -> (XY, XY) {
        let n = left(self.dir);
        if self.k == 0. {
            return (plus(self.a, self.dir, s), n);
        }
        let t = (s - self.len / 2.) * self.k;
        let centre = plus(self.a, self.dir, self.chord / 2. + t.sin() / self.k);
        let v = plus([n[0] * t.cos(), n[1] * t.cos()], self.dir, t.sin());
        (
            plus(centre, n, self.bow - 2. * (t / 2.).sin().powi(2) / self.k),
            v,
        )
    }
    fn thickness(&self, s: f64) -> f64 {
        self.depth[0] + (self.depth[1] - self.depth[0]) * s / self.len
    }
    fn opening(&self, p: &Plan, f: &Value, o: &Bauteil, q: f64) -> Resultat<[Option<f64>; 4]> {
        let (id, sill) = p.laibungen.get(&o.token).ok_or("Öffnungskennung fehlt")?;
        let mid = [(o.a.x + o.b.x) / 2., (o.a.y + o.b.y) / 2.];
        let centre = dot(plus(mid, self.a, -1.), self.dir) * self.len / self.chord;
        if !f["openings"].is_null() && !f["openings"].is_object() {
            return Err("Laibungen unlesbar".into());
        }
        let (start, end) = if let Some(sp) = f["openings"].get(id.to_string()) {
            (num(sp, "start")?, num(sp, "end")?)
        } else {
            (0., 0.)
        };
        let a = centre - o.laenge() / 2. - start * (1. - q);
        let b = centre + o.laenge() / 2. + end * (1. - q);
        if a < 0.
            || b > self.len
            || b - a < 0.01
            || o.hoehe <= 0.
            || start.abs() > 2.
            || end.abs() > 2.
        {
            return Err("Laibungen außerhalb der Wand oder widersprüchlich".into());
        }
        Ok([
            Some(a),
            sill.filter(|s| *s >= 0.),
            Some(b - a),
            Some(o.hoehe),
        ])
    }
}

enum Head {
    Linear([f64; 2]),
    Roof {
        normal: XY,
        ridge: f64,
        slope: f64,
        peak: f64,
        lean: f64,
        side: f64,
        id: String,
    },
}
impl Head {
    fn at(&self, a: &Axis, s: f64, q: f64) -> (f64, XY) {
        let (p, v) = a.station(s);
        let foot = plus(p, v, (q - 0.5) * a.thickness(s));
        match self {
            Self::Linear([x, y]) => (*x + (*y - *x) * s / a.len, foot),
            Self::Roof {
                normal,
                ridge,
                slope,
                peak,
                lean,
                side,
                ..
            } => {
                // Intersect the leaning surface with the underside of one roof slope.
                let h = (peak - side * slope * (dot(foot, *normal) - ridge))
                    / (1. + side * slope * lean * dot(v, *normal));
                (h, plus(foot, v, h * lean))
            }
        }
    }
    fn new(p: &Plan, w: &Bauteil, f: &Value, a: &Axis, z: Option<f64>) -> Resultat<Self> {
        if f["head"].is_null() {
            let end = if f["end_height"].is_null() {
                w.hoehe
            } else {
                num(f, "end_height")?
            };
            if [w.hoehe, end].iter().any(|h| !(0.05..=100.).contains(h)) {
                return Err("Kopfhöhen fehlen".into());
            }
            return Ok(Self::Linear([w.hoehe, end]));
        }
        let id = f["head"]["roof"]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or("Dachbezug fehlt")?;
        let gap = num(&f["head"], "gap")?;
        let lean = num(f, "lean")?;
        let mut bodies = p.dachkoerper.iter().filter(|r| r["id"] == id);
        let r = bodies.next().ok_or("Dachkörper fehlt")?;
        if bodies.next().is_some()
            || r["kind"] != "roof"
            || !f["end_height"].is_null()
            || !r["cuts"].as_array().is_some_and(Vec::is_empty)
        {
            return Err(
                "Dachbindung mehrdeutig, mit Aussparung oder konkurrierender Endhöhe".into(),
            );
        }
        let level = match r.get("level") {
            Some(Value::Null) => 0.,
            Some(Value::String(name)) => {
                let mut matching = p.hoehen.geschosse.iter().filter(|e| {
                    e.storey.as_ref().is_some_and(|t| {
                        t == name || t.strip_prefix("storey/") == Some(name.as_str())
                    })
                });
                let base = matching
                    .next()
                    .and_then(|e| e.z)
                    .ok_or("Dachgeschoss nicht auflösbar")?;
                if matching.next().is_some() {
                    return Err("Dachgeschoss mehrdeutig".into());
                }
                base
            }
            _ => return Err("Dachbezug offen".into()),
        };
        let pitch = num(r, "pitch")?;
        let angle = num(r, "angle")?;
        let depth = num(r, "depth")?;
        let ratio = num(r, "ridge")?;
        let ring: Vec<Pt> =
            serde_json::from_value(r["ring"].clone()).map_err(|_| "Dachkontur fehlt")?;
        if !(1. ..=80.).contains(&pitch)
            || !(0. ..=180.).contains(&angle)
            || !(0.02..=3.).contains(&depth)
            || !(0. ..=0.95).contains(&ratio)
            || !(0. ..=2.).contains(&gap)
            || lean.abs() > 0.65
            || !(3..=128).contains(&ring.len())
        {
            return Err("Dachparameter unzulässig".into());
        }
        let slope = pitch.to_radians().tan();
        if slope * lean.abs() >= 0.95 {
            return Err("Dach und Wand fast parallel".into());
        }
        let (sn, c) = angle.to_radians().sin_cos();
        let normal = [-sn, c];
        let (lo, hi) = ring
            .iter()
            .map(|b| dot(xy(*b), normal))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| {
                (l.min(x), h.max(x))
            });
        if hi - lo < 1e-8 {
            return Err("Dachbreite fehlt".into());
        }
        let ridge = lo + ratio * (hi - lo);
        let side = (dot(a.station(a.len / 2.).0, normal) - ridge).signum();
        let peak = level + num(r, "z")?
            - z.ok_or("Fußbodenhöhe offen")?
            - depth / pitch.to_radians().cos()
            - gap
            + slope * (ridge - lo).max(hi - ridge);
        let head = Self::Roof {
            normal,
            ridge,
            slope,
            peak,
            lean,
            side,
            id: id.into(),
        };
        let steps = (a.len / 0.025).ceil() as usize;
        if steps * ring.len() > 3_000_000 {
            return Err("Dachanschluss zu komplex".into());
        }
        for k in 0..=steps {
            for q in [0., 0.5, 1.] {
                let (h, point) = head.at(a, a.len * k as f64 / steps as f64, q);
                if !(0.05..=100.).contains(&h)
                    || side * (dot(point, normal) - ridge) < -1e-8
                    || !inside(&ring, point)
                {
                    return Err(
                        "Wandkopf außerhalb eines eindeutigen Dachfeldes oder Firstwechsel".into(),
                    );
                }
            }
        }
        Ok(head)
    }
}

fn inside(ring: &[Pt], p: XY) -> bool {
    let mut inside = false;
    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        let d = plus(xy(*b), xy(*a), -1.);
        let u = plus(p, xy(*a), -1.);
        if dot(left(d), u).abs() < 1e-8 && dot(u, plus(p, xy(*b), -1.)) <= 1e-8 {
            return true;
        }
        if (a.y > p[1]) != (b.y > p[1]) && a.x + d[0] * u[1] / d[1] > p[0] {
            inside = !inside;
        }
    }
    inside
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(super) struct Vergleich {
    binding: String,
    target: String,
    revision: String,
    reverse: Option<bool>,
    tolerance: Option<f64>,
    points: Vec<Station>,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Station {
    evidence: String,
    s: Option<f64>,
    side: Option<u8>,
    foot: Option<f64>,
    head: Option<f64>,
    depth: Option<f64>,
    depth_link: bool,
    opening: String,
    existing: String,
    // Abstände von der gewählten Achsseite, Brüstung relativ zur lokalen Fußhöhe.
    dimensions: [Option<f64>; 4],
}
fn binding(i: &Item, p: &Plan) -> String {
    sha(&(&p.bezug, &i.target, &i.level, &i.run, i.geom))
}
fn direction(i: &Item, w: &Bauteil) -> Resultat<bool> {
    let delta = review::axis_angle(i, w);
    if !delta.is_finite() || delta.to_radians().cos().abs() < 1e-6 {
        return Err("Messrichtung quer zur Sehne. Achse prüfen.".into());
    }
    Ok(delta.abs() > 90.)
}
fn ready(i: &Item, p: &Plan) -> Resultat<()> {
    let w = review::wall(i, p).ok_or("Profilwand im Geschoss nicht eindeutig")?;
    if i.kind != "Wand"
        || i.old_base.is_some()
        || i.correcting
        || !i.pending.is_empty()
        || i.vergleich.target != i.target
        || i.vergleich.revision != p.bezug.digest
        || i.vergleich.binding != binding(i, p)
    {
        return Err(
            "Bezug geändert oder Messvergleich ausstehend. Messstationen neu prüfen.".into(),
        );
    }
    if i.vergleich.reverse != Some(direction(i, w)?) {
        return Err("Achsrichtung bestätigen.".into());
    }
    Ok(())
}

fn line(
    out: &mut String,
    label: &str,
    nominal: Option<f64>,
    actual: Option<f64>,
    limit: Option<f64>,
) {
    let value = |n: Option<f64>| n.map_or_else(|| "offen".into(), |x| format!("{x:.4} m"));
    let _ = write!(
        out,
        "{label} · Soll {} · Ist {}",
        value(nominal),
        value(actual)
    );
    if let Some((a, b)) = nominal.zip(actual) {
        let delta = b - a;
        let status = match limit {
            Some(t) if delta.abs() <= t + 1e-9 => "innerhalb der Grenze",
            Some(_) => "über der Grenze",
            None => "Grenze offen",
        };
        let _ = write!(out, " · Δ {:+.2} mm · {status}", delta * 1000.);
    }
    out.push('\n');
}

fn report(i: &Item, p: &Plan) -> Resultat<String> {
    ready(i, p)?;
    let w = review::wall(i, p).ok_or("Profilwand fehlt")?;
    let f = p.formen.get(&w.token).ok_or("Profil fehlt")?;
    let a = Axis::new(w, f)?;
    let z = p
        .ebene(&i.level)
        .and_then(|e| e.z)
        .filter(|_| p.hoehen.zuordnung.is_none());
    let head = Head::new(p, w, f, &a, z);
    let c = &i.vergleich;
    let reverse = c.reverse.unwrap();
    let limit = c.tolerance.filter(|v| *v > 0. && v.is_finite());
    let mut out=format!("KIONOV.survey · BIM-10 · Soll-Ist-Vergleich · keine Freigabe\nProjekt {} · {} · {}\n{} · {} · Aufmaß {} · Messlauf {}\nAchse A ({:.4}, {:.4}) → B ({:.4}, {:.4}) · Länge {:.4} m · Messung ab {}\nIst minus Soll · Position entlang der PLAN-Achse\n",p.bezug.projekt_id,p.bezug.revision,p.bezug.digest,i.level,i.target,i.id,i.run,w.a.x,w.a.y,w.b.x,w.b.y,a.len,if reverse{"B"}else{"A"});
    if let Some(reason) = &p.hoehen.zuordnung {
        let _ = writeln!(out, "Höhenbezug offen · {reason}");
    }
    if p.bezug.beispiel {
        out.push_str("Beispieldaten\n");
    }
    if let Some(t) = limit {
        let _ = writeln!(out, "Vergleichsgrenze {:.2} mm", 1000. * t);
    } else {
        out.push_str("Vergleichsgrenze offen\n");
    }
    match &head {
        Ok(Head::Roof { id, .. }) => {
            let _ = writeln!(
                out,
                "Dachbindung {id} · Abstand {} m · Neigung der Wand {} m/m",
                f["head"]["gap"], f["lean"]
            );
        }
        Ok(Head::Linear(_)) => out.push_str("Linearer Wandkopf\n"),
        Err(e) => {
            let _ = writeln!(out, "Wandkopf offen · {e}");
        }
    }
    if c.points.is_empty() {
        out.push_str("Keine Messstationen eingegeben.\n");
    }
    for (index, r) in c.points.iter().enumerate() {
        let _ = writeln!(out, "\nStation {} · Beleg {}", index + 1, r.evidence.trim());
        if c.points
            .iter()
            .filter(|v| v.evidence.trim().eq_ignore_ascii_case(r.evidence.trim()))
            .count()
            > 1
            && !r.evidence.trim().is_empty()
        {
            out.push_str("Offen · eindeutige Punktnummer je Station ergänzen.\n");
            continue;
        }
        if r.depth_link && c.points.iter().filter(|point| point.depth_link).count() > 1 {
            out.push_str("Offen · dieselbe Dickenkontrolle mehreren Stationen zugeordnet.\n");
            continue;
        }
        if r.evidence.trim().is_empty() {
            out.push_str("Offen · Messbeleg fehlt.\n");
            continue;
        }
        let Some(dist) = r.s.filter(|x| *x >= 0. && *x <= a.len + 1e-9) else {
            out.push_str("Offen · Achsabstand fehlt oder liegt außerhalb der Wand.\n");
            continue;
        };
        let Some(side) = r.side.filter(|q| *q <= 2) else {
            out.push_str("Offen · Messseite wählen.\n");
            continue;
        };
        let q = side as f64 / 2.;
        let s = if reverse { a.len - dist } else { dist };
        let (pos, _) = a.station(s);
        let _ = writeln!(
            out,
            "{} · ab {} {:.4} m · PLAN-Station {:.4} m · Achspunkt ({:.4}, {:.4})",
            ["Außen", "Mitte", "Innen"][side as usize],
            if reverse { "B" } else { "A" },
            dist,
            s,
            pos[0],
            pos[1]
        );
        let top = head.as_ref().ok().map(|h| h.at(&a, s, q).0);
        line(&mut out, "Fuß Z", z, r.foot, limit);
        let valid = r.head.zip(r.foot).is_none_or(|(t, b)| t > b);
        if !valid {
            out.push_str("Offen · Kopf muss über dem Fuß liegen.\n");
        }
        line(
            &mut out,
            "Kopf Z",
            z.zip(top).map(|(z, h)| z + h),
            r.head.filter(|_| valid),
            limit,
        );
        line(
            &mut out,
            "Lokale Höhe",
            top,
            r.head.zip(r.foot).map(|(h, b)| h - b).filter(|h| *h > 0.),
            limit,
        );
        let depth = if r.depth_link {
            let _ = writeln!(out, "Dickenkontrolle · {}", i.proof.depth_control);
            (!i.proof.depth_control.trim().is_empty()).then_some(i.proof.measured[2])
        } else {
            r.depth
        };
        line(
            &mut out,
            "Dicke",
            Some(a.thickness(s)),
            depth.filter(|d| *d > 0.),
            limit,
        );
        if r.opening.is_empty() {
            continue;
        }
        let _ = writeln!(out, "PLAN-Öffnung {}", r.opening);
        let Some(o) = review::children(p, &i.target)
            .find(|o| o.token == r.opening && o.geschoss == w.geschoss)
        else {
            out.push_str("Offen · Öffnungsbezug prüfen.\n");
            continue;
        };
        let mut nominal = match a.opening(p, f, o, q) {
            Ok(v) => v,
            Err(e) => {
                let _ = writeln!(out, "Offen · {e}");
                continue;
            }
        };
        let mut measured = r.dimensions;
        let mut from_end = reverse;
        if !r.existing.is_empty() {
            let Some(h) = i.holes.iter().find(|h| {
                h.id == r.existing
                    && h.target == r.opening
                    && h.kind == o.art
                    && h.confirmed
                    && !h.evidence.trim().is_empty()
                    && !h.control.reference.trim().is_empty()
            }) else {
                out.push_str("Offen · Zugeordnete Öffnung, Sichtbeleg oder Maßkontrolle prüfen.\n");
                continue;
            };
            let _ = writeln!(
                out,
                "Messung {} · {} · {}",
                h.id, h.evidence, h.control.reference
            );
            measured = h.control.measured;
            from_end ^= h.control.from_end;
            if a.k != 0. {
                measured[0] = None;
                measured[2] = None;
                out.push_str("Bogen · Gerade Feldmaße für Lage und Breite nicht übertragbar. Achsmaße separat eingeben.\n");
            }
        }
        if from_end {
            nominal[0] = nominal[0].zip(nominal[2]).map(|(l, b)| a.len - l - b);
        }
        for (n, title) in [
            if from_end {
                "Laibung ab B"
            } else {
                "Laibung ab A"
            },
            "Brüstung",
            "Breite",
            "Öffnungshöhe",
        ]
        .iter()
        .enumerate()
        {
            let m =
                measured[n].filter(|v| *v >= 0. && (n < 2 || *v > 0.) && (n != 0 || *v <= a.len));
            line(&mut out, title, nominal[n], m, limit);
        }
        if measured[0]
            .zip(measured[2])
            .is_some_and(|(l, b)| l + b > a.len + 1e-8)
        {
            out.push_str(
                "Widerspruch · Öffnung reicht über das Wandende. Lage und Breite nachmessen.\n",
            );
        }
    }
    for o in review::children(p, &i.target) {
        if !c.points.iter().any(|r| r.opening == o.token) {
            let _ = writeln!(out, "{} · keine Öffnungsmessung zugeordnet", o.token);
        }
    }
    Ok(out)
}

fn edit_station(ui: &mut Ui, r: &mut Station, i: &Item, p: &Plan) {
    field(
        ui,
        crate::sprache::t("Messbeleg / Punktnummer"),
        &mut r.evidence,
    );
    ui.horizontal_wrapped(|ui| {
        for (q, name) in ["Außen", "Mitte", "Innen"].iter().enumerate() {
            ui.selectable_value(&mut r.side, Some(q as u8), *name);
        }
    });
    ui.horizontal_wrapped(|ui| {
        messung::optional(ui, "Achsabstand", &mut r.s);
        messung::optional(ui, "Fuß Z", &mut r.foot);
        messung::optional(ui, "Kopf Z", &mut r.head);
    });
    if i.proof.measured[2] > 0. && !i.proof.depth_control.trim().is_empty() || r.depth_link {
        ui.checkbox(
            &mut r.depth_link,
            crate::sprache::satz!(
                "Dickenkontrolle {} gehört zu dieser Station",
                i.proof.depth_control
            ),
        );
    }
    if !r.depth_link {
        ui.horizontal_wrapped(|ui| messung::optional(ui, "Dicke", &mut r.depth));
    }
    let old = r.opening.clone();
    ComboBox::from_label(crate::sprache::t("Öffnung vergleichen"))
        .selected_text(if old.is_empty() {
            crate::sprache::t("Keine")
        } else {
            &old
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut r.opening, String::new(), crate::sprache::t("Keine"));
            for o in review::children(p, &i.target) {
                ui.selectable_value(&mut r.opening, o.token.clone(), o.label());
            }
        });
    if old != r.opening {
        r.existing.clear();
        r.dimensions = Default::default();
    }
    if r.opening.is_empty() {
        return;
    }
    ComboBox::from_label(crate::sprache::t("Maßbeleg"))
        .selected_text(if r.existing.is_empty() {
            crate::sprache::t("Feldmaße")
        } else {
            &r.existing
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(
                &mut r.existing,
                String::new(),
                crate::sprache::t("Feldmaße"),
            );
            for h in i.holes.iter().filter(|h| h.target == r.opening) {
                ui.selectable_value(
                    &mut r.existing,
                    h.id.clone(),
                    format!("{} · {}", h.id, h.control.reference),
                );
            }
        });
    if r.existing.is_empty() {
        ui.label(crate::sprache::t(
            "Erste Laibung und Breite entlang der Achse. Brüstung ab lokalem Fuß.",
        ));
        for (k, name) in ["Erste Laibung", "Brüstung", "Breite", "Öffnungshöhe"]
            .iter()
            .enumerate()
        {
            ui.push_id(k, |ui| {
                ui.horizontal_wrapped(|ui| messung::optional(ui, name, &mut r.dimensions[k]))
            });
        }
    }
}

fn save(
    p: &Plan,
    i: &Item,
    runs: &BTreeMap<String, Run>,
    path: &std::path::Path,
) -> Resultat<String> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
    {
        return Err("Neuen Dateinamen mit .txt wählen.".into());
    }
    let mut text = report(i, p)?;
    for key in std::iter::once(&i.run).chain(i.supplements.keys()) {
        let r = runs.get(key).ok_or("Messlauf fehlt")?;
        if sha(r) != *key {
            return Err("Messlauf geändert".into());
        }
        r.verify()?;
        let _ = writeln!(
            text,
            "\nBezug {key} · {} · {} · {}",
            r.area, r.origin, r.witness
        );
    }
    current(p)?;
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("Neuen Berichtsnamen wählen. {e}"))?;
    file.write_all(text.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    Ok("Profilvergleich lokal gespeichert.".into())
}

pub(super) fn show(
    ui: &mut Ui,
    p: &Plan,
    i: &mut Item,
    runs: &BTreeMap<String, Run>,
) -> Option<Resultat<String>> {
    let f = p.formen.get(&i.target)?;
    i.accepted = false;
    let mut result = None;
    ui.push_id(("BIM10",&i.id.clone()),|ui|{
 ui.separator();
 ui.strong(crate::sprache::t("Profilwand · Soll-Ist-Vergleich"));
 let Some(w)=review::wall(i,p)else{ui.label(crate::sprache::t("Wand und Geschoss prüfen."));return};
 let axis=match Axis::new(w,f){Ok(a)=>a,Err(e)=>{ui.label(crate::sprache::meldung(e));return}};
 ui.label(crate::sprache::satz!("{} · A ({:.3}, {:.3}) → B ({:.3}, {:.3}) · Achslänge {:.4} m · Richtungsdifferenz {:+.2}°",w.token,w.a.x,w.a.y,w.b.x,w.b.y,axis.len,review::axis_angle(i,w)));
 let reverse=match direction(i,w){Ok(v)=>v,Err(e)=>{ui.label(crate::sprache::meldung(e));return}};
 if i.old_base.is_some()||i.correcting||!i.pending.is_empty(){ui.label(crate::sprache::t("Zuerst Revision und offene Messvergleiche klären."));return}
 let key=binding(i,p);
 if i.vergleich.binding!=key||i.vergleich.reverse!=Some(reverse){
    if !i.vergleich.points.is_empty(){
        ui.colored_label(crate::design::WARNUNG,crate::sprache::satz!("Bisherige Messstationen zu {} · {}. Bezug geändert. Abstände und Belege vor neuer Zuordnung prüfen.",i.vergleich.target,i.vergleich.revision));
        ui.collapsing(crate::sprache::t("Bisherige Eingaben"),|ui|{ui.monospace(serde_json::to_string_pretty(&i.vergleich.points).unwrap());});
    }
    if ui.button(if reverse{crate::sprache::t("Bezug bestätigen · ab PLAN-Ende B zurück messen")}else{crate::sprache::t("Bezug bestätigen · ab PLAN-Anfang A messen")}).clicked(){
        let c=&mut i.vergleich;
        if c.reverse!=Some(reverse) || c.target!=i.target{
            for r in &mut c.points{r.s=None;r.dimensions[0]=None;}
        }
        if c.target!=i.target||c.revision!=p.bezug.digest{
            for r in &mut c.points{r.opening.clear();r.existing.clear();r.depth_link=false;}
        }
        c.binding=key;c.target=i.target.clone();c.revision=p.bezug.digest.clone();c.reverse=Some(reverse);
    }else{return}
 }
 ui.label(crate::sprache::satz!("Messung ab {} entlang der Achse · Z absolut im PLAN-System · alle Eingaben in m",if reverse{"B"}else{"A"}));
 ui.horizontal_wrapped(|ui|messung::optional(ui,"Vergleichsgrenze",&mut i.vergleich.tolerance));
 if ui.button(crate::sprache::t("Messstation ergänzen")).clicked(){i.vergleich.points.push(Default::default());}
 controls(ui,&axis,i,p,runs,reverse);
 let mut points=std::mem::take(&mut i.vergleich.points);
 let mut remove=None;
 for (n,r) in points.iter_mut().enumerate(){
    ui.push_id(n,|ui|{
        ui.strong(crate::sprache::satz!("Station {}",n+1));
        edit_station(ui,r,i,p);
        if ui.button(crate::sprache::t("Station entfernen")).clicked(){remove=Some(n);}
    });
 }
 if let Some(n)=remove{points.remove(n);}
 i.vergleich.points=points;
 let cache=ui.id().with(("report",sha(i),&p.bezug.digest));
 let cached=ui.data_mut(|d|d.get_temp::<Resultat<String>>(cache));
 let calculated=cached.unwrap_or_else(||{
    let result=report(i,p);ui.data_mut(|d|d.insert_temp(cache,result.clone()));result
 });
 match calculated{
    Ok(text)=>{
        ui.label(crate::sprache::meldung(text));
        if !i.vergleich.points.is_empty()&&ui.button(crate::sprache::t("Vergleich als Text speichern")).clicked(){
            if let Some(path)=rfd::FileDialog::new().set_file_name("Profilvergleich.txt").save_file(){result=Some(save(p,i,runs,&path));}
        }
    }
    Err(e)=>{ui.colored_label(crate::design::WARNUNG,crate::sprache::meldung(e));}
 }
 });
    result
}

// Inverse of Axis::station. A point displaced along the radial normal has
// the same angle as its foot on the axis.
impl Axis {
    fn locate(&self, point: XY) -> Option<f64> {
        let d = plus(point, self.a, -1.);
        let u = dot(d, self.dir);
        let s = if self.k == 0. {
            u
        } else {
            let sin = (u - self.chord / 2.) * self.k;
            let cos = 1. + (dot(d, left(self.dir)) - self.bow) * self.k;
            if sin.hypot(cos) < 1e-8 {
                return None;
            }
            self.len / 2. + sin.atan2(cos) / self.k
        };
        (s >= -1e-8 && s <= self.len + 1e-8).then(|| s.clamp(0., self.len))
    }
}
fn from_control(
    a: &Axis,
    xyz: [f64; 3],
    side: u8,
    lean: f64,
    z: f64,
    limit: f64,
    top: bool,
    reverse: bool,
) -> Resultat<Station> {
    let point = [xyz[0], xyz[1]];
    let s = a.locate(point).ok_or("Punkt außerhalb der Achse")?;
    let (loc, n) = a.station(s);
    let expected = (side as f64 / 2. - 0.5) * a.thickness(s) + lean * (xyz[2] - z);
    if side > 2
        || !limit.is_finite()
        || limit <= 0.
        || lean.abs() > 0.65
        || (dot(plus(point, loc, -1.), n) - expected).abs() > limit + 1e-9
    {
        return Err("Seitlicher Abstand über der Messlaufgrenze".into());
    }
    Ok(Station {
        s: Some(if reverse { a.len - s } else { s }),
        side: Some(side),
        foot: (!top).then_some(xyz[2]),
        head: top.then_some(xyz[2]),
        ..Default::default()
    })
}

fn controls(
    ui: &mut Ui,
    a: &Axis,
    i: &mut Item,
    p: &Plan,
    runs: &BTreeMap<String, Run>,
    reverse: bool,
) {
    if p.hoehen.zuordnung.is_some() {
        return;
    }
    let Some(z) = p.ebene(&i.level).and_then(|e| e.z) else {
        return;
    };
    let Some(lean) = p.formen[&i.target]["lean"].as_f64() else {
        return;
    };
    ui.collapsing(crate::sprache::t("Station aus unabhängigem Kontrollpunkt"),|ui|{
    ui.label(crate::sprache::t("Nur Punkte am gemessenen Fuß oder Kopf der Wand wählen. Die Messlaufgrenze gilt für den seitlichen Abstand."));
    for key in std::iter::once(&i.run).chain(i.supplements.keys()){
        let Some(run)=runs.get(key)else{continue};
        for (g,registration) in run.registration.iter().enumerate(){
            for row in registration["errors"].as_array().into_iter().flatten().filter(|v|v["check"]==true){
                let Ok(point)=serde_json::from_value::<[f64;3]>(row["alignedM"].clone())else{continue};
                let id=format!("{} · Gruppe {} · {} #{}",key.chars().take(12).collect::<String>(),g+1,row["label"].as_str().unwrap_or(""),row["index"]);
                ui.push_id(&id,|ui|{
                    ui.label(format!("{id} · XYZ {:.4}, {:.4}, {:.4}",point[0],point[1],point[2]));
                    let mut available=false;
                    for (q,name) in ["Außen","Mitte","Innen"].iter().enumerate(){
                        ui.horizontal_wrapped(|ui|{
                            for top in [false,true]{
                                if let Ok(mut r)=from_control(a,point,q as u8,lean,z,run.limit,top,reverse){
                                    available=true;
                                    let label=if top{"Kopf"}else{"Fuß"};
                                    if ui.button(format!("{name} · {label}")).clicked(){
                                        r.evidence=id.clone();
                                        i.vergleich.points.push(r);
                                    }
                                }
                            }
                        });
                    }
                    if !available{ui.label(crate::sprache::t("Keine eindeutige Lage auf dieser Wand."));}
                });
            }
        }
    }
 });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project() -> Plan {
        let mut p = Plan::beispiel();
        p.hoehen
            .geschosse
            .resize_with(p.ebenen.len(), Default::default);
        p.hoehen.geschosse[0].z = Some(1.);
        p.hoehen.geschosse[0].storey = Some("storey/0".into());
        for (id, kind, l, r, h, host) in [
            ("P", "Wand", 0., 6., 3., None),
            ("F", "Fenster", 1., 2., 1.4, Some("P")),
        ] {
            p.teile.push(Bauteil {
                token: id.into(),
                art: kind.into(),
                geschoss: 0,
                a: Pt { x: l, y: 1. },
                b: Pt { x: r, y: 1. },
                hoehe: h,
                dicke: 0.2,
                bezug: host.map(String::from),
            });
        }
        p.laibungen.insert("F".into(), (11, Some(0.8)));
        p.formen.insert("P".into(),json!({"key":"P","bow":0.0,"lean":0.1,"end_depth":0.4,"head":{"roof":"Dach","gap":0.1},"openings":{"11":{"start":0.1,"end":0.2}}}));
        p.dachkoerper.push(json!({"id":"Dach","kind":"roof","level":"0","z":3.0,"pitch":45.0,"angle":0.0,"depth":0.2,"ridge":0.5,"cuts":[],
        "ring":[{"x":-1.0,"y":0.0},{"x":7.0,"y":0.0},{"x":7.0,"y":6.0},{"x":-1.0,"y":6.0}]}));
        p
    }
    #[test]
    fn dach_und_bogen() {
        let mut p = project();
        let w = &p.teile[p.index("P").unwrap()];
        let f = &p.formen["P"];
        let a = Axis::new(w, f).unwrap();
        let roof = Head::new(&p, w, f, &a, Some(1.)).unwrap();
        let h = roof.at(&a, 3., 0.).0;
        assert!((h - (3. + 0.85 - 0.1 - 0.2 * 2_f64.sqrt()) / 0.9).abs() < 1e-10);
        assert!((a.thickness(3.) - 0.3).abs() < 1e-9);
        p.dachkoerper[0]["ridge"] = json!(0.24);
        assert!(Head::new(&p, w, f, &a, Some(1.)).is_err());
        let curved = json!({"bow":1.0,"end_height":4.0});
        let arc = Axis::new(w, &curved).unwrap();
        assert!(arc.len > 6.);
        assert_eq!(arc.station(arc.len / 2.).0, [3., 2.]);
        let (pt, n) = arc.station(arc.len * 0.25);
        let point = plus(pt, n, 0.1);
        let row = from_control(
            &arc,
            [point[0], point[1], 1.],
            2,
            0.,
            1.,
            0.005,
            false,
            true,
        )
        .unwrap();
        assert!((row.s.unwrap() - 0.75 * arc.len).abs() < 1e-8);
        assert!(from_control(
            &arc,
            [point[0], point[1], 1.],
            0,
            0.,
            1.,
            0.005,
            false,
            true
        )
        .is_err());
        assert_eq!(
            Head::new(&p, w, &curved, &arc, Some(1.))
                .unwrap()
                .at(&arc, arc.len / 2., 1.)
                .0,
            3.5
        );
    }
    #[test]
    fn profilbericht() {
        let mut p = project();
        let mut stand = crate::entwurf::Stand::default();
        stand.fach.sichten(std::iter::empty());
        let s = &mut stand.fach.survey;
        s.area = "Testfeld".into();
        s.level = p.ebenen[0].clone();
        s.origin = "Test".into();
        s.consent = true;
        s.witness = "Testmessung".into();
        s.limit = 0.01;
        s.form=serde_json::from_value(json!({"reference":"A","control":"B","slab":false,"values":[6,1,1,0,1,3],"check":[6,1,1,0,1,1]})).unwrap();
        s.direct(s.form.detection(s).unwrap()).unwrap();
        let i = &mut s.items[0];
        i.target = "P".into();
        i.vergleich = Vergleich {
            binding: binding(i, &p),
            target: "P".into(),
            revision: p.bezug.digest.clone(),
            reverse: Some(true),
            tolerance: Some(0.01),
            points: vec![
                Station {
                    evidence: "K1".into(),
                    s: Some(3.),
                    side: Some(0),
                    foot: Some(1.002),
                    depth: Some(0.32),
                    opening: "F".into(),
                    dimensions: [3.8, 0.8, 1.3, 1.4].map(Some),
                    ..Default::default()
                },
                Station {
                    evidence: "K2".into(),
                    s: Some(0.),
                    side: Some(2),
                    ..Default::default()
                },
            ],
        };
        assert!(review::association(i, &p).is_err());
        let dir = std::env::temp_dir().join(format!(
            "profil-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("Messung.json");
        crate::entwurf::speichern(&file, &p, &stand).unwrap();
        let saved = crate::entwurf::lesen(&file, &p).unwrap().fach.survey;
        let item = &saved.items[0];
        let path = dir.join("Vergleich.txt");
        save(&p, item, &saved.runs, &path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("Laibung ab B · Soll 3.8000 m"));
        assert!(text.contains("Breite · Soll 1.3000 m"));
        assert!(text.contains("+20.00 mm · über der Grenze"));
        assert!(text.contains("Station 2") && text.contains("Ist offen"));
        p.bezug.revision.push('2');
        assert!(report(item, &p).is_err());
        assert!(crate::entwurf::lesen(&file, &p).is_err());
        std::fs::remove_file(file).unwrap();
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
