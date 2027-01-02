//! Kontrollen, Achsrichtung und explizite Objektverweise im aktuellen PLAN-Stand.
use super::*;
use crate::plan::Bauteil;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub(super) struct Proof {
    pub reference: String,
    pub measured: [f64; 3],
    pub depth_ref: String,
    pub depth_control: String,
    pub tolerance: f64,
    pub opposite: Option<Value>,
    pub alignment: String,
    pub station: Option<[f64; 3]>,
    pub unresolved: Vec<Value>,
    pub reversed: bool,
    #[serde(default)]
    pub decisions: Vec<Value>,
}

fn blank(s: &str) -> bool {
    s.trim().is_empty()
}
fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

pub(super) fn axis_angle(i: &Item, wall: &Bauteil) -> f64 {
    let angle = (wall.b.y - wall.a.y)
        .atan2(wall.b.x - wall.a.x)
        .to_degrees();
    (i.geom[3] - angle + 180.).rem_euclid(360.) - 180.
}
pub(super) fn wall<'a>(i: &Item, p: &'a Plan) -> Option<&'a Bauteil> {
    p.teile.iter().find(|t| {
        t.art == "Wand" && t.token == i.target && p.ebenen.get(t.geschoss) == Some(&i.level)
    })
}
pub(super) fn children<'a>(p: &'a Plan, parent: &'a str) -> impl Iterator<Item = &'a Bauteil> {
    p.teile.iter().filter(move |t| {
        !parent.is_empty()
            && t.bezug.as_deref() == Some(parent)
            && matches!(t.art.as_str(), "Fenster" | "Tür")
    })
}
pub(super) fn can_turn(i: &Item) -> bool {
    i.kind == "Wand"
        && !i.locked
        && i.geom[6] > 0.
        && i.geom[4] > 0.
        && i.proof.unresolved.is_empty()
        && i.holes.iter().all(|h| {
            !h.locked
                && h.rect[0] >= 0.
                && h.rect[2] > 0.
                && h.rect[0] + h.rect[2] <= i.geom[4] + 1e-9
        })
}
pub(super) fn turn(i: &mut Item) {
    let [x, y, _, angle, width, _, depth] = i.geom;
    if !can_turn(i) {
        return;
    }
    let (s, c) = angle.to_radians().sin_cos();
    i.geom[0] = x + width * c - depth * s;
    i.geom[1] = y + width * s + depth * c;
    i.geom[3] = (angle + 180.).rem_euclid(360.);
    for h in &mut i.holes {
        h.rect[0] = (width - h.rect[0] - h.rect[2]).max(0.);
        h.control.from_end = !h.control.from_end;
        h.confirmed = false;
    }
    i.proof.reversed = !i.proof.reversed;
    i.changed();
}
pub(super) fn association(i: &Item, p: &Plan) -> Resultat<()> {
    if !i.target.is_empty() && p.formen.contains_key(&i.target) {
        return Err("BIM-10 · variable Wandform in PLAN prüfen. Ein gerader Umriss darf diese Wand nicht ersetzen.".into());
    }
    let mut used = BTreeSet::new();
    if !i.target.is_empty() && i.kind == "Wand" {
        let w = wall(i, p).ok_or("Wandbezug prüfen.")?;
        if w.laenge() < 1e-8 || axis_angle(i, w).abs() >= 90. {
            return Err("Achse weicht um mindestens 90° ab. Richtung und Zuordnung prüfen.".into());
        }
    }
    for h in &i.holes {
        if !h.target.is_empty()
            && (!used.insert(&h.target)
                || !children(p, &i.target).any(|t| {
                    t.token == h.target
                        && t.art == h.kind
                        && p.ebenen.get(t.geschoss) == Some(&i.level)
                }))
        {
            return Err("Öffnungsbezug doppelt, falscher Typ oder andere Wand.".into());
        }
        if h.kind == "Tür" && h.rect[1] != 0. {
            return Err("Die Tür muss am Wandfuß beginnen.".into());
        }
        if blank(&h.evidence) {
            return Err("Sichtbeleg für jede Öffnung ergänzen.".into());
        }
    }
    Ok(())
}

pub(super) fn proof(i: &Item) -> Resultat<()> {
    let m = &i.proof;
    if blank(&m.reference)
        || !m.tolerance.is_finite()
        || m.tolerance <= 0.
        || m.measured.iter().any(|n| !n.is_finite())
        || m.measured[..2].iter().any(|v| *v <= 0.)
    {
        return Err("Unabhängige Kontrolle für beide Flächenmaße und Toleranz ergänzen.".into());
    }
    if i.geom[6] > 0.
        && (blank(&m.depth_ref)
            || blank(&m.depth_control)
            || same(&m.depth_ref, &m.depth_control)
            || m.measured[2] <= 0.)
    {
        return Err("Dicke benötigt einen Messbeleg und eine separate Kontrollmessung.".into());
    }
    if let Some(v) = &m.opposite {
        for edge in ["min", "max"] {
            if v[edge].as_f64().is_none_or(|t| {
                (t - i.geom[6]).abs() > m.tolerance || (t - m.measured[2]).abs() > m.tolerance
            }) {
                return Err("Gegenfläche außerhalb der Toleranz. Zugehörigkeit prüfen oder getrennt messen.".into());
            }
        }
    }
    for k in 0..3 {
        if i.geom[k + 4] > 0. && (i.geom[k + 4] - m.measured[k]).abs() > m.tolerance + 1e-9 {
            return Err(format!("{} außerhalb der Kontrollgrenze.", LABELS[k + 4]));
        }
    }
    if !m.unresolved.is_empty() {
        return Err("Offene Sichtbefunde prüfen.".into());
    }
    if (i.source.error > m.tolerance
        || i.source.quality["sparse"] == true
        || i.source.quality["x"]["weak"] == true
        || i.source.quality["z"]["weak"] == true
        || i.source.quality["alternatives"]
            .as_array()
            .is_some_and(|a| !a.is_empty()))
        && blank(&m.alignment)
    {
        return Err("Abweichende oder unsichere Kanten begründen.".into());
    }
    Ok(())
}
pub(super) fn target_ui(ui: &mut Ui, i: &mut Item, p: &Plan) {
    if i.kind != "Wand" {
        return;
    }
    let old = i.target.clone();
    let geschuetzt = i.holes.iter().any(|h| h.locked && !h.target.is_empty());
    if geschuetzt {
        ui.label(crate::sprache::t(
            "Die Wandzuordnung ist durch eine fixierte PLAN-Öffnung geschützt.",
        ));
    }
    ui.add_enabled_ui(!geschuetzt, |ui| {
        ComboBox::from_label(crate::sprache::t("PLAN-Wand"))
            .selected_text(if old.is_empty() {
                crate::sprache::t("Neu anlegen")
            } else {
                &old
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut i.target,
                    String::new(),
                    crate::sprache::t("Neu anlegen"),
                );
                for w in p
                    .teile
                    .iter()
                    .filter(|w| w.art == "Wand" && p.ebenen.get(w.geschoss) == Some(&i.level))
                {
                    ui.selectable_value(
                        &mut i.target,
                        w.token.clone(),
                        if p.formen.contains_key(&w.token) {
                            crate::sprache::satz!("{} · BIM-10 · Form prüfen", w.token)
                        } else {
                            format!("{} · {:.3} m", w.token, w.laenge())
                        },
                    );
                }
            });
    });
    if i.target != old {
        for h in &mut i.holes {
            h.target.clear();
            h.confirmed = false;
        }
    }
    if let Some(profile) = p.formen.get(&i.target) {
        ui.colored_label(
            crate::design::WARNUNG,
            crate::sprache::t("BIM-10 · Profilwand nur vergleichen. Die vereinfachte Wand bleibt für die Übergabe gesperrt."),
        );
        ui.collapsing(crate::sprache::t("Wandprofil und Laibungen"), |ui| {
            ui.monospace(serde_json::to_string_pretty(profile).unwrap());
        });
        return;
    }
    if let Some(w) = wall(i, p) {
        let delta = axis_angle(i, w);
        ui.label(crate::sprache::satz!(
            "PLAN von ({:.3}, {:.3}) nach ({:.3}, {:.3}) · Differenz {:.2}°",
            w.a.x,
            w.a.y,
            w.b.x,
            w.b.y,
            delta
        ));
        if delta.abs() >= 90. {
            ui.colored_label(
                crate::design::WARNUNG,
                crate::sprache::t(
                    "Achse entgegengesetzt. Vor dem Export wenden oder Bezug korrigieren.",
                ),
            );
        }
    }
    ui.label(if i.proof.reversed {
        crate::sprache::t("Gewendete Achse · Stationsmaße gespiegelt")
    } else {
        crate::sprache::t("Achse in Messrichtung")
    });
    if ui.add_enabled(can_turn(i),Button::new(crate::sprache::t("Achse mit Gegenfläche wenden"))).on_hover_text(crate::sprache::t("Erhält die Wandmitte und spiegelt Öffnungen. Dicke erforderlich. Zuerst Sichtlücken klären, Grenzen prüfen und Sperren lösen.")).clicked(){turn(i)}
}
pub(super) fn oeffnungsziel(ui: &mut Ui, h: &mut Hole, parent: &str, p: &Plan) {
    if !parent.is_empty() {
        let old = h.target.clone();
        ComboBox::from_label(crate::sprache::t("PLAN-Öffnung"))
            .selected_text(if old.is_empty() {
                crate::sprache::t("Neu anlegen")
            } else {
                &old
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut h.target,
                    String::new(),
                    crate::sprache::t("Neu anlegen"),
                );
                for t in children(p, parent).filter(|t| t.art == h.kind) {
                    ui.selectable_value(&mut h.target, t.token.clone(), t.label());
                }
            });
        if old != h.target {
            h.confirmed = false
        }
    }
}
pub(super) fn hole_ui(ui: &mut Ui, h: &mut Hole, parent: &str, p: &Plan) {
    oeffnungsziel(ui, h, parent, p);
    field(
        ui,
        crate::sprache::t("Beleg · Foto, Zeit oder Laibungsmessung"),
        &mut h.evidence,
    );
}
pub(super) fn controls(ui: &mut Ui, i: &mut Item) {
    let prev = i.proof.clone();
    ui.collapsing(crate::sprache::t("Maßkontrolle und Unsicherheit"), |ui| {
        field(
            ui,
            crate::sprache::t("Unabhängiges Protokoll"),
            &mut i.proof.reference,
        );
        number(
            ui,
            crate::sprache::t("Toleranz in m"),
            &mut i.proof.tolerance,
        );
        for k in 0..3 {
            if k == 2 && i.geom[6] <= 0. {
                ui.label(crate::sprache::t("Dicke offen · kein IFC"));
                continue;
            }
            let label = if i.kind == "Decke" && k == 1 {
                "Tiefe"
            } else {
                LABELS[k + 4]
            };
            if k == 2 {
                field(
                    ui,
                    crate::sprache::t("Dicke · Quellbeleg"),
                    &mut i.proof.depth_ref,
                );
                field(
                    ui,
                    crate::sprache::t("Dicke · unabhängiger Beleg"),
                    &mut i.proof.depth_control,
                );
            }
            ui.horizontal_wrapped(|ui| {
                number(ui, label, &mut i.proof.measured[k]);
                if i.proof.measured[k] > 0. {
                    ui.label(crate::sprache::satz!(
                        "Differenz {:+.1} mm",
                        (i.geom[k + 4] - i.proof.measured[k]) * 1000.
                    ));
                } else {
                    ui.label(crate::sprache::t("offen"));
                }
            });
        }
        field(
            ui,
            crate::sprache::t("Kantenprüfung · Sichtbarkeit und Abweichungen"),
            &mut i.proof.alignment,
        );
        if let Some(v) = &i.proof.opposite {
            ui.label(crate::sprache::satz!(
                "Gegenfläche {} · Abstand {:.1} bis {:.1} mm",
                v["id"],
                v["min"].as_f64().unwrap_or_default() * 1000.,
                v["max"].as_f64().unwrap_or_default() * 1000.
            ));
            if ui
                .button(crate::sprache::t("Gegenfläche lösen und Dicke neu belegen"))
                .clicked()
                && !i.locked
            {
                i.proof.opposite = None;
                i.proof.depth_ref.clear();
                i.proof.depth_control.clear();
                i.proof.measured[2] = 0.;
                i.geom[6] = 0.;
            }
        }
    });
    if prev != i.proof {
        i.changed();
    }
}
pub(super) fn evidence_check(i: &Item, run: &Run) -> Resultat<()> {
    if i.proof.tolerance > run.limit {
        return Err("Bauteiltoleranz überschreitet die Messlaufgrenze.".into());
    }
    for group in &run.registration {
        for e in group["errors"]
            .as_array()
            .ok_or("Kontrollbelege fehlen")?
            .iter()
            .chain(group["distances"].as_array().into_iter().flatten())
        {
            let label = e["label"].as_str().unwrap_or("");
            if blank(label) {
                return Err("Pass- und Kontrollpunktkennungen ergänzen und neu einpassen.".into());
            }
            if i.holes.iter().any(|h| same(&h.control.reference, label))
                || [i.proof.reference.as_str(), i.proof.depth_control.as_str()]
                    .iter()
                    .any(|s| same(s, label))
            {
                return Err("Streckenkontrolle benötigt einen getrennten Beleg.".into());
            }
        }
    }
    Ok(())
}
pub(super) fn depth(a: &Item, b: &Detection) -> Option<(f64, f64)> {
    let [x, y, z, angle, w, h, _] = a.geom;
    let [u, v, k, theta, l, r, _] = b.geom;
    let (s, c) = angle.to_radians().sin_cos();
    let delta = (theta - angle).to_radians();
    let offset = (u - x) * c + (v - y) * s;
    let end = offset + l * delta.cos();
    let left = offset.min(end).max(0.);
    let right = offset.max(end).min(w);
    if delta.sin().abs() > 0.02 || left >= right || z >= k + r || z + h <= k {
        return None;
    }
    let distance = (v - y) * c - (u - x) * s;
    let d1 = distance + (left - offset) * delta.tan();
    let d2 = distance + (right - offset) * delta.tan();
    if d1.min(d2) <= 0. {
        return None;
    }
    Some((d1.min(d2), d1.max(d2)))
}
pub(super) fn assign_depth(item: &mut Item, id: &str, key: &str, min: f64, max: f64) {
    item.geom[6] = (min + max) / 2.;
    item.proof.depth_ref = format!("{id} · {key}");
    item.proof.opposite = Some(json!({"id":id,"run":key,"min":min,"max":max}));
    item.proof.measured[2] = 0.;
    item.proof.depth_control.clear();
    item.note = format!("Dicke über Gegenfläche {id}. Zugehörigkeit und Versatz prüfen.");
    item.changed();
}

pub(super) fn duplicate(a: &Item, b: &Item, tolerance: f64) -> bool {
    if a.level != b.level || a.kind != b.kind {
        return false;
    }
    let [x, y, z, ang, w, h, t] = a.geom;
    let [u, v, k, theta, l, r, d] = b.geom;
    let (s, c) = ang.to_radians().sin_cos();
    let (sn, cn) = theta.to_radians().sin_cos();
    if (s * cn - c * sn).abs() > 0.035 {
        return false;
    }
    let left = (u - x) * c + (v - y) * s;
    let right = left + l * (c * cn + s * sn);
    let distance = (v - y) * c - (u - x) * s;
    let axis = distance + (d * (c * cn + s * sn) - t) / 2.;
    let overlap = left.max(right).min(w) - left.min(right).max(0.);
    if a.kind == "Decke" {
        return (z - k).abs() <= tolerance
            && overlap > 0.8 * w.min(l)
            && distance.abs() < tolerance;
    }
    overlap > 0.8 * w.min(l)
        && (z + h).min(k + r) - z.max(k) > 0.8 * h.min(r)
        && axis.abs() <= tolerance
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Pt;
    #[test]
    fn wall_direction_and_station() {
        let mut p = Plan::beispiel();
        for (key, kind, parent) in [
            ("wall", "Wand", None),
            ("window", "Fenster", Some("wall")),
            ("other", "Fenster", Some("elsewhere")),
        ] {
            p.teile.push(Bauteil {
                token: key.into(),
                art: kind.into(),
                geschoss: 0,
                a: Pt { x: 1., y: 2. },
                b: Pt { x: 1., y: 7. },
                dicke: 0.3,
                hoehe: 3.,
                bezug: parent.map(String::from),
            });
        }
        let mut item = Item {
            level: p.ebenen[0].clone(),
            target: "wall".into(),
            kind: "Wand".into(),
            geom: [0.85, 7., 0., 270., 5., 3., 0.3],
            holes: vec![Hole {
                target: "window".into(),
                kind: "Fenster".into(),
                rect: [0.5, 1., 1., 1.],
                confirmed: true,
                evidence: "Test".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(association(&item, &p).is_err());
        turn(&mut item);
        assert!(association(&item, &p).is_ok());
        assert!((item.geom[0] - 1.15).abs() < 1e-8 && (item.geom[1] - 2.).abs() < 1e-8);
        assert_eq!(item.geom[3], 90.);
        assert_eq!(item.holes[0].rect[0], 3.5);
        assert!(!item.holes[0].confirmed);
        item.holes[0].target = "other".into();
        assert!(association(&item, &p).is_err());
        item.holes[0].target.clear();
        assert!(association(&item, &p).is_ok());
        assert!(serde_json::to_value(&item.holes[0])
            .unwrap()
            .get("target")
            .is_none());
    }
}

/// Project a measured rectangle into the station system of the edited wall.
pub(super) fn projected(geom: [f64; 7], d: &Detection, rect: [f64; 4]) -> Option<[f64; 4]> {
    let [x, y, z, theta, _, _, _] = geom;
    let [u, v, k, angle, _, _, _] = d.geom;
    let [left, sill, width, height] = rect;
    let (s, c) = theta.to_radians().sin_cos();
    let cosine = (angle - theta).to_radians().cos();
    if cosine.abs() < 0.99 {
        return None;
    }
    let station = (u - x) * c + (v - y) * s + left * cosine;
    Some([
        station.min(station + width * cosine),
        k - z + sill,
        width * cosine.abs(),
        height,
    ])
}

pub(super) fn section(ui: &mut Ui, i: &mut Item) {
    if i.kind != "Wand" || i.geom[4] <= 0. || i.geom[5] <= 0. {
        return;
    }
    ui.collapsing(
        crate::sprache::t("Wandschnitt · Laibungen bearbeiten"),
        |ui| draw_section(ui, i),
    );
}

fn draw_section(ui: &mut Ui, i: &mut Item) {
    ui.label(crate::sprache::t("Weiß zeigt den Entwurf, Türkis die gemessenen Ränder und Gelb Nachaufnahmen. Ziehpunkte verändern einzelne Kanten. Fixierte Öffnungen bleiben grün."));
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 250.), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 6., crate::design::NAVY);
    let [w, h] = [i.geom[4], i.geom[5]];
    let scale = ((area.width() - 24.).max(1.) / w as f32).min(226. / h as f32);
    let origin = area.center() + vec2(-w as f32, h as f32) * scale * 0.5;
    let map = |[x, z, width, height]: [f64; 4]| {
        Rect::from_two_pos(
            origin + vec2(x as f32, -z as f32) * scale,
            origin + vec2((x + width) as f32, -(z + height) as f32) * scale,
        )
    };
    let outline = |r, color| {
        p.rect_stroke(map(r), 0., Stroke::new(1.5_f32, color), StrokeKind::Inside);
    };
    outline([0., 0., w, h], Color32::WHITE);
    let mut add = None;
    for (key, d) in std::iter::once((&i.run, &i.source))
        .chain(i.supplements.iter())
        .chain(i.pending.iter())
    {
        let color = if key == &i.run {
            Color32::from_rgb(125, 194, 208)
        } else {
            Color32::GOLD
        };
        for (n, r) in d.holes.iter().enumerate() {
            if let Some(q) = projected(i.geom, d, *r) {
                outline(q, color);
                let id = format!("{}/M{}-{n}", i.id, &sha(key)[..12]);
                if !i.locked
                    && !i.pending.contains_key(key)
                    && !i.holes.iter().any(|o| {
                        o.id == id || o.rect.iter().zip(q).all(|(a, b)| (a - b).abs() < 1e-6)
                    })
                    && ui
                        .button(crate::sprache::satz!(
                            "{} · Rand {} ab {:.3} m als Öffnung prüfen",
                            key.chars().take(8).collect::<String>(),
                            n + 1,
                            q[0]
                        ))
                        .clicked()
                {
                    add = Some((q, id));
                }
            }
        }
    }
    for hole in &mut i.holes {
        let r = map(hole.rect);
        let fixed = i.locked || hole.locked;
        outline(
            hole.rect,
            if fixed {
                Color32::LIGHT_GREEN
            } else {
                Color32::WHITE
            },
        );
        if fixed {
            continue;
        }
        for (index, center) in [
            r.left_center(),
            r.center_bottom(),
            r.right_center(),
            r.center_top(),
        ]
        .iter()
        .enumerate()
        {
            if !area.contains(*center) {
                continue;
            }
            p.circle_filled(*center, 3.5, Color32::WHITE);
            let response = ui.interact(
                Rect::from_center_size(*center, vec2(13., 13.)),
                ui.id().with((&hole.id, index)),
                Sense::drag(),
            );
            if response.dragged() {
                let delta = response.drag_delta() / scale;
                let axis = index % 2;
                let shift = if axis == 0 { delta.x } else { -delta.y } as f64;
                let limit = if axis == 0 { w } else { h };
                let start = hole.rect[axis];
                let end = start + hole.rect[axis + 2];
                if start < 0. || end > limit || end - start < 0.001 {
                    continue;
                }
                if index < 2 {
                    let pos = (start + shift).clamp(0., (end - 0.001).max(0.));
                    hole.rect[axis] = pos;
                    hole.rect[axis + 2] = end - pos;
                } else {
                    hole.rect[axis + 2] =
                        (end + shift).clamp((start + 0.001).min(limit), limit) - start;
                }
                hole.confirmed = false;
            }
        }
    }
    if let Some((rect, id)) = add {
        if !i.holes.iter().any(|o| o.id == id) {
            i.holes.push(Hole {
                id,
                kind: "Öffnung".into(),
                rect,
                ..Default::default()
            });
        }
    }
}

/// Keep the camera suggestion separate from measured positions and PLAN targets.
pub(super) fn inspection(ui: &mut Ui, item: &mut Item) -> bool {
    if item.kind != "Wand" {
        return false;
    }
    let mut shot = None;
    let [x, y, z, theta, width, height, _] = item.geom;
    let mut checks = Vec::new();
    for (number, obs) in item.proof.unresolved.iter().enumerate() {
        let Ok([l, b, w, h]) = serde_json::from_value::<[f64; 4]>(obs["rect"].clone()) else {
            continue;
        };
        let mut why = Vec::new();
        let mut aim = [l + w / 2., b + h / 2.];
        let mut action="Laibungen und Wandfläche von beiden Seiten schräg mit Maßstab erfassen. Freie Breite und Höhe separat messen.";
        for edge in obs["secondaryEdges"].as_array().into_iter().flatten() {
            if let Some(point) = edge["competingIndex"].as_u64() {
                why.push(format!("Gleiche Tiefenkante am ungesicherten Rand einer anderen Sichtlücke · Gruppe {} Punkt {point}",edge["competingGroup"].as_u64().unwrap_or_default()+1));
            }
            let axis = if edge["axis"] == 0 { 0 } else { 1 };
            if let Some(position) = edge["positionM"].as_f64() {
                aim[axis] = position;
            }
            why.push(format!("Weitere {} Kante in {} von 10 Streifen · Tiefenversatz {:+.0} mm · Gruppe {} Punkt {}",
                if axis==0{"senkrechte"}else{"waagrechte"},edge["bins"],1000.*edge["offsetM"].as_f64().unwrap_or_default(),edge["group"].as_u64().unwrap_or_default()+1,edge["index"]));
            action="Den Zwischenrand von links und rechts aufnehmen. Freie Öffnung, Rahmen und mögliche Verdeckung getrennt messen.";
        }
        let sides = ["linker Rand", "rechter Rand", "Unterkante", "Oberkante"];
        for (k, v) in obs["support"]
            .as_array()
            .into_iter()
            .flatten()
            .take(4)
            .enumerate()
        {
            if v.as_f64().is_some_and(|s| s < 0.6) {
                aim[k / 2] = [l, l + w, b, b + h][k];
                why.push(format!(
                    "{} · nur {:.0} % Randabdeckung",
                    sides[k],
                    100. * v.as_f64().unwrap()
                ));
            }
        }
        for rim in obs["displacedRims"].as_array().into_iter().flatten() {
            let Some(label) = rim["side"].as_u64().and_then(|n| sides.get(n as usize)) else {
                continue;
            };
            why.push(format!("{} · abgesetzte Fläche mit {:+.0} mm Versatz zur Messebene in {} von 10 Streifen · Gruppe {} Punkt {}",
                label,1000.*rim["offsetM"].as_f64().unwrap_or_default(),rim["bins"],rim["group"].as_u64().unwrap_or_default()+1,rim["index"]));
            action="Versetzten Rand von innen und außen schräg erfassen. Abstand zur Fassade und Höhe der tatsächlichen Öffnungskante über dem Wandfuß unabhängig messen.";
        }
        let retake = &obs["retake"];
        if let Some(reason) = retake["reason"].as_str() {
            why.push(reason.to_owned());
        }
        if let Some(hint) = retake["action"].as_str() {
            action = hint;
        }
        if let Ok([u, v]) = serde_json::from_value::<[f64; 2]>(retake["aimM"].clone()) {
            if (0.0..=width).contains(&u) && (0.0..=height).contains(&v) {
                aim = [u, v];
            }
        }
        if why.is_empty() {
            why.push(
                "Randstreuung, Verdeckung oder widersprechende Punkte im Ausschnitt prüfen".into(),
            );
        }
        checks.push((
            format!("Sichtlücke {} · {}", number + 1, why.join(" · ")),
            aim,
            action,
        ));
    }
    if let Some(ends) = item.source.quality["verticalEnds"].as_array() {
        for (k, end) in ends.iter().take(2).enumerate() {
            let Some(count) = end["bins"].as_u64() else {
                continue;
            };
            let label = if k == 0 { "Wandfuß" } else { "Wandabschluss" };
            let station = end["stationM"].as_f64().unwrap_or(width / 2.);
            let level =
                end["heightM"]
                    .as_f64()
                    .unwrap_or(if k == 0 { 0. } else { item.source.geom[5] });
            let Some([u, v, _, _]) = projected(item.geom, &item.source, [station, level, 0., 0.])
            else {
                continue;
            };
            if count < 6
                || item.source.quality["z"]["weak"] == true
                || item.source.error > item.proof.tolerance
            {
                let location = if count == 0 {
                    "kein Randpunkt in der Messebene".to_string()
                } else {
                    format!(
                        "Gruppe {} Punkt {}",
                        end["group"].as_u64().unwrap_or_default() + 1,
                        end["index"]
                    )
                };
                checks.push((format!("{label} · {count} von 10 Streifen an der Messgrenze · {location}. Die Punktwolke kann dort abgeschnitten sein."),[u,v],
                    "Wandfuß und oberen Abschluss an beiden Enden aus einem zweiten Standpunkt mit Überstand erfassen. Höhe an derselben Station unabhängig messen."));
            }
        }
    }
    if !checks.is_empty() {
        ui.label(crate::sprache::t(
            "Offene Sichtprüfung · Station und Höhe ab Wandanfang in Metern",
        ));
        for (n, (reason, [u, v], action)) in checks.iter().enumerate() {
            ui.push_id(("inspection", n), |ui| {
                ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(reason));
                ui.label(crate::sprache::meldung(*action));
                if ui
                    .button(crate::sprache::satz!(
                        "Nachaufnahme bei {:.3} m · Höhe {:.3} m",
                        u,
                        v
                    ))
                    .clicked()
                {
                    shot = Some((*u, *v, reason.clone(), *action));
                }
            });
        }
    }
    if let Some((u, v, reason, action)) = shot {
        let (s, c) = theta.to_radians().sin_cos();
        let offset = (width / 2.).clamp(1., 4.);
        let tx = x + u * c;
        let ty = y + u * s;
        item.proof.station = Some([tx + s * offset, ty - c * offset, z + height.min(1.6)]);
        item.note = format!(
            "{} · {} · Ziel XYZ ({tx:.3}, {ty:.3}, {:.3}) m · {reason} {action}",
            item.level,
            item.id,
            z + v
        );
        return true;
    }
    false
}

pub(super) fn levels(ui: &mut Ui, p: &Plan, name: &str) {
    if p.bezug.beispiel {
        return;
    }
    for d in p
        .decken
        .iter()
        .filter(|d| p.ebenen.get(d.ebene).is_some_and(|s| s == name))
    {
        let z = d.z.map_or_else(
            || crate::sprache::t("offen").to_owned(),
            |z| format!("{z:+.3} m"),
        );
        ui.collapsing(crate::sprache::satz!("BIM-12 · {} · Unterkante {z}",d.name),|ui|{
            ui.label(crate::sprache::t("Eigenständige Schichtdecke. Öffnungen, Gefälle und Randanschlüsse in PLAN prüfen. Kein Ersatz durch eine gemessene Rechteckfläche."));
            ui.monospace(serde_json::to_string_pretty(&d.daten).unwrap());
        });
    }
    if let Some(err) = &p.hoehen.zuordnung {
        ui.colored_label(crate::design::WARNUNG, crate::sprache::meldung(err));
    }
    if let Some(e) = p.ebene(name) {
        ui.collapsing(crate::sprache::t("PLAN · Höhen und Platten"), |ui| {
            let m = |v: Option<f64>| {
                v.map_or_else(
                    || crate::sprache::t("offen").to_owned(),
                    |x| format!("{x:.3} m"),
                )
            };
            ui.label(crate::sprache::satz!(
                "{} · OK Fertigfußboden {} · lichte Höhe {}",
                name,
                m(e.z),
                m(e.clear)
            ));
            if let Some(id) = &e.storey {
                ui.label(crate::sprache::satz!("Geschoss · {id}"));
            }
            if let Some(plate) = &e.plate {
                ui.label(crate::sprache::satz!(
                    "Platte {} · {} · Aufbau {} · {} · Unterkante {} · {} Treppenöffnungen",
                    e.slab.as_deref().unwrap_or(""),
                    m(plate.slab),
                    e.covering.as_deref().unwrap_or(""),
                    m(plate.finish),
                    m(e.z.zip(plate.tiefe()).map(|(z, d)| z - d)),
                    e.holes.len()
                ));
            }
            if let (Some(last), Some(roof)) = (p.hoehen.geschosse.last(), &p.hoehen.dach) {
                let bottom = last.z.zip(last.clear).map(|(z, h)| z + h);
                ui.label(crate::sprache::satz!(
                    "Dachplatte {} · Unterkante {} · Oberkante {}",
                    p.hoehen.dach_token.as_deref().unwrap_or(""),
                    m(bottom),
                    m(bottom.zip(roof.tiefe()).map(|(z, d)| z + d))
                ));
            }
            for (label, z) in &p.hoehen.arbeit {
                ui.label(crate::sprache::satz!("Arbeitsebene {label} · {}", m(*z)));
            }
        });
    } else if !name.is_empty() {
        ui.label(crate::sprache::t("Geschoss fehlt oder ist mehrdeutig."));
    }
}
pub(super) fn residual(ui: &mut Ui, label: &str, z: f64, base: f64) {
    let label = crate::sprache::t(label);
    let t = crate::sprache::satz!("{label} · Z {z:+.4} m · Δ {:+.2} mm", (z - base) * 1000.);
    if (z - base).abs() > 0.001 {
        ui.colored_label(crate::design::WARNUNG, t);
    } else {
        ui.label(t);
    }
}
pub(super) fn check_height(i: &Item, p: &Plan) -> Resultat<()> {
    if p.bezug.beispiel {
        return Ok(());
    }
    if let Some(err) = &p.hoehen.zuordnung {
        return Err(err.clone());
    }
    let e = p.ebene(&i.level).ok_or("PLAN-Geschoss nicht eindeutig")?;
    if i.kind == "Wand" {
        p.wandbezug(&i.level, i.geom[2], i.geom[5])?;
        if e.z.is_some_and(|z| (i.source.geom[2] - z).abs() > 0.001)
            && i.proof.alignment.trim().is_empty()
        {
            return Err(
                "Eingepasster Fußpunkt weicht ab. Höhenkorrektur unter Kantenprüfung belegen."
                    .into(),
            );
        }
    }
    Ok(())
}
pub(super) fn height(ui: &mut Ui, i: &Item, p: &Plan) {
    if p.bezug.beispiel {
        return;
    }
    if let Some(e) = p.ebene(&i.level) {
        if let Some(z) = e.z {
            if i.kind == "Wand" {
                ui.label(crate::sprache::satz!(
                    "PLAN · {} · OK Fertigfußboden {z:+.3} m · maximal 1 mm Abweichung",
                    i.level
                ));
                residual(ui, "Eingepasst", i.source.geom[2], z);
                for (key, d) in i.supplements.iter().chain(&i.pending) {
                    residual(
                        ui,
                        &crate::sprache::satz!(
                            "Zusatzmessung {}",
                            key.chars().take(8).collect::<String>()
                        ),
                        d.geom[2],
                        z,
                    );
                }
                residual(ui, "Entwurf", i.geom[2], z);
            } else if let Some(d) = e.plate.as_ref().and_then(|plate| plate.tiefe()) {
                ui.label(crate::sprache::satz!("UK Geschossplatte {:+.3} m · gemessene Fläche {:+.3} m. Bezug vor Übernahme klären.",z-d,i.source.geom[2]));
            }
        }
    }
    if let Err(msg) = check_height(i, p) {
        let msg = crate::sprache::meldung(msg);
        ui.colored_label(
            crate::design::WARNUNG,
            crate::sprache::satz!("PLAN gesperrt · {msg}"),
        );
    }
}
