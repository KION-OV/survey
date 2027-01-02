//! Konturen aus gemessenen Vorderseiten. Numerische Schnitte verändern keine Wand.
use super::*;
use crate::{
    atelier::konturen::messraeume,
    design::{TEAL, WARNUNG},
};
type P = [f64; 2];
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn length(a: P) -> f64 {
    a[0].hypot(a[1])
}
fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn point(a: P, d: P, u: f64) -> P {
    [a[0] + u * d[0], a[1] + u * d[1]]
}
#[derive(Clone, Debug)]
struct Face {
    index: usize,
    a: P,
    b: P,
    z: P,
    // Anschlussfehler an der beobachteten Kante. None bedeutet freies Ende.
    join: [Option<f64>; 2],
}
#[derive(Clone, Debug, Serialize)]
struct Loop {
    boundary_m: Vec<P>,
    projected_m2: f64,
    perimeter_m: f64,
    faces: Vec<usize>,
    max_extension_m: f64,
    shared_z_m: P,
}
#[derive(Clone, Default)]
struct Study {
    walls: Vec<Face>,
    loops: Vec<Loop>,
    conflict: bool,
}
fn klein_und_offen(i: &Item) -> bool {
    !i.checked && i.source.quality["patch"]["limited"] == true
}

fn study(items: &[&Item], tol: f64) -> Study {
    let mut walls = vec![];
    for (n, &i) in items.iter().enumerate() {
        if i.kind != "Wand" || i.old_base.is_some() || klein_und_offen(i) {
            continue;
        }
        let [x, y, z, angle, w, h, _] = i.geom;
        if !i.geom.iter().all(|v| v.is_finite())
            || w <= 1e-6
            || h <= 0.
            || !i.pending.is_empty()
            || i.correcting
        {
            return Study {
                conflict: true,
                ..Default::default()
            };
        }
        let (s, c) = angle.to_radians().sin_cos();
        walls.push(Face {
            index: n,
            a: [x, y],
            b: [x + w * c, y + w * s],
            z: [z, z + h],
            join: [None; 2],
        });
    }
    let mut result = Study {
        walls,
        ..Default::default()
    };
    let ws = &mut result.walls;
    // The limit is supplied by the measurement, never inferred from gap width.
    if !(0.0..=0.15).contains(&tol) || ws.len() > 1500 {
        result.conflict = true;
        return result;
    }
    let mut ends = vec![[0., 1.]; ws.len()];
    for j in 0..ws.len() {
        let v = sub(ws[j].b, ws[j].a);
        let b = length(v);
        for i in 0..j {
            let u = sub(ws[i].b, ws[i].a);
            let a = length(u);
            let delta = sub(ws[j].a, ws[i].a);
            let det = cross(u, v);
            let height = ws[i].z[1].min(ws[j].z[1]) - ws[i].z[0].max(ws[j].z[0]);
            if height <= 1e-6 {
                continue;
            }
            if det.abs() <= 1e-8 * a * b {
                // A coincident stretch would give a single edge two sources.
                if cross(u, delta).abs() / a < 1e-6 {
                    let along = |p: P| {
                        let v = sub(p, ws[i].a);
                        (u[0] * v[0] + u[1] * v[1]) / a
                    };
                    let (p, q) = (along(ws[j].a), along(ws[j].b));
                    if a.min(p.max(q)) - 0f64.max(p.min(q)) > 1e-6 {
                        result.conflict = true;
                    }
                    for (k, t) in [p, q].into_iter().enumerate() {
                        for (l, d) in [0., a].into_iter().enumerate() {
                            if (t - d).abs() < 1e-6 {
                                ws[i].join[l] = Some(0.);
                                ws[j].join[k] = Some(0.)
                            }
                        }
                    }
                }
                continue;
            }
            let t = cross(delta, v) / det;
            let r = cross(delta, u) / det;
            let outside = |t: f64, len: f64| (t - t.clamp(0., 1.)).abs() * len;
            if outside(t, a) > tol + 1e-7 || outside(r, b) > tol + 1e-7 {
                continue;
            }
            // Almost parallel walls cannot be extended to an ill-conditioned corner.
            if det.abs() < 0.1 * a * b && outside(t, a).max(outside(r, b)) > 1e-6 {
                continue;
            }
            for (k, f, l) in [(i, t, a), (j, r, b)] {
                let end = usize::from(f > 0.5);
                let d = ((end as f64 - f) * l).abs();
                if d > tol + 1e-7 {
                    continue;
                }
                if ws[k].join[end].is_none_or(|old| d < old) {
                    ws[k].join[end] = Some(d);
                    ends[k][end] = if end == 1 { f.max(1.) } else { f.min(0.) };
                }
            }
        }
    }
    if result.conflict {
        return result;
    }
    let lines = ws
        .iter()
        .zip(&ends)
        .map(|(f, t)| t.map(|u| point(f.a, sub(f.b, f.a), u)))
        .collect::<Vec<_>>();
    for room in messraeume(&lines) {
        let faces = &room.waende;
        let lo = faces
            .iter()
            .map(|&i| ws[i].z[0])
            .fold(f64::NEG_INFINITY, f64::max);
        let hi = faces
            .iter()
            .map(|&i| ws[i].z[1])
            .fold(f64::INFINITY, f64::min);
        if hi - lo <= tol || room.flaeche <= tol * tol || room.rand.len() < 3 {
            continue;
        }
        let perimeter = room
            .rand
            .iter()
            .zip(room.rand.iter().cycle().skip(1))
            .map(|(&p, &q)| length(sub(p, q)))
            .sum();
        let extension = faces
            .iter()
            .map(|&i| (-ends[i][0]).max(ends[i][1] - 1.) * length(sub(ws[i].b, ws[i].a)))
            .fold(0., f64::max);
        result.loops.push(Loop {
            boundary_m: room.rand,
            projected_m2: room.flaeche,
            perimeter_m: perimeter,
            faces: faces.iter().map(|&i| ws[i].index).collect(),
            max_extension_m: extension,
            shared_z_m: [lo, hi],
        });
    }
    result
}

pub(super) fn hint(gap: &Value) -> Option<&'static str> {
    match gap["typeHint"].as_str() {
        Some("raised") => Some("Mögliches Fenster · Brüstung und Typ vor Ort prüfen"),
        Some("floor") => Some("Mögliche Tür · Schwelle und Durchgang offen"),
        _ => None,
    }
}
pub(super) fn status(i: &Item) -> (Color32, String) {
    let q = &i.source.quality;
    let mut max = None::<f64>;
    for v in q["edges"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|e| e["rims"].as_array().into_iter().flatten())
    {
        if let Some(t) = v["uncertaintyM"].as_f64() {
            max = Some(max.unwrap_or_default().max(t))
        }
    }
    let mut msg = vec![];
    if let Some(v) = q["controlMaxM"].as_f64() {
        msg.push(crate::sprache::satz!("Kontrolle {:.1} mm", 1000. * v))
    }
    if let Some(v) = max {
        msg.push(crate::sprache::satz!("Suchradius bis {:.1} mm", 1000. * v))
    }
    if !i.proof.unresolved.is_empty() {
        msg.push(crate::sprache::satz!(
            "{} Sichtlücken",
            i.proof.unresolved.len()
        ))
    }
    if i.geom[6] <= 0. || i.proof.depth_ref.trim().is_empty() {
        msg.push(crate::sprache::t("Dicke offen").into())
    }
    if !i.pending.is_empty() || i.correcting {
        msg.push(crate::sprache::t("Nachmessung offen").into())
    } else if !i.checked || !i.accepted {
        msg.push(crate::sprache::t("Entwurf").into())
    }
    let rim_open = q["sharedRims"].as_array().is_some_and(|r| !r.is_empty())
        && i.proof.alignment.trim().is_empty();
    if rim_open {
        msg.push(crate::sprache::t("Gemeinsame Kante prüfen").into());
    }
    let c = if rim_open || !i.pending.is_empty() || i.correcting || !i.proof.unresolved.is_empty() {
        Color32::from_rgb(180, 35, 24)
    } else if !i.accepted || !i.checked || i.geom[6] <= 0. || i.proof.depth_ref.trim().is_empty() {
        WARNUNG
    } else {
        TEAL
    };
    (c, msg.join(" · "))
}
fn draw(ui: &mut Ui, analysis: &Study, items: &[&Item], index: Option<usize>) -> Option<usize> {
    let mut bounds = Rect::NOTHING;
    let pos = |[x, y]: P| pos2(x as f32, y as f32);
    for f in &analysis.walls {
        bounds.extend_with(pos(f.a));
        bounds.extend_with(pos(f.b));
    }
    if !bounds.is_finite() || bounds.is_negative() {
        return None;
    }
    let (area, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 216.), Sense::click());
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 6., Color32::from_rgb(244, 248, 250));
    let scale = ((area.width() - 32.).max(1.) / bounds.width().max(0.1))
        .min((area.height() - 36.) / bounds.height().max(0.1));
    let at = |p: P| area.center() + (pos(p) - bounds.center()) * scale;
    let mut nearest = None;
    let mut distance = 14.;
    for f in &analysis.walls {
        let (a, b) = (at(f.a), at(f.b));
        let active = index == Some(f.index);
        let color = status(items[f.index]).0;
        painter.line_segment(
            [a, b],
            Stroke::new(if active { 4_f32 } else { 2_f32 }, color),
        );
        for (pt, st) in [a, b].into_iter().zip(f.join) {
            if st.is_none() {
                painter.circle_stroke(pt, 5., Stroke::new(1.8_f32, Color32::from_rgb(180, 35, 24)));
            }
        }
        let d = b - a;
        if let Some(q) = hit.hover_pos() {
            let frac = ((q - a).dot(d) / d.length_sq().max(1e-10)).clamp(0., 1.);
            let dist = (a + d * frac).distance(q);
            if dist < distance {
                distance = dist;
                nearest = Some(f.index)
            }
        }
        if d.length() > 27. {
            let u = d.normalized();
            painter.text(
                a + d * 0.5 + vec2(-u.y, u.x) * 10.,
                Align2::CENTER_CENTER,
                (f.index + 1).to_string(),
                FontId::proportional(12.),
                color,
            );
        }
    }
    if let Some(n) = nearest {
        hit.clone()
            .on_hover_text(format!("{} · {}", items[n].id, status(items[n]).1));
        if hit.clicked() {
            return Some(n);
        }
    }
    None
}

pub(super) fn zeige(
    ui: &mut Ui,
    items: &[&Item],
    resolution: f64,
    limit: f64,
    index: Option<usize>,
) -> Option<usize> {
    if items.iter().all(|i| i.kind != "Wand") {
        return None;
    }
    let eps = resolution.min(limit).clamp(0., 0.15);
    let mut target = None;
    ui.push_id(("raumkontur",index.is_some()),|ui|{
        let key=ui.id().with(sha(&(eps,items.iter().map(|i|(&i.kind,i.geom,i.old_base.is_some(),i.correcting,!i.pending.is_empty(),klein_und_offen(i))).collect::<Vec<_>>())));
        let data=ui.data_mut(|d| d.get_temp::<Arc<Study>>(key)).unwrap_or_else(||{
            let s=Arc::new(study(items,eps));ui.data_mut(|d|d.insert_temp(key,s.clone()));s
        });
        let issues=data.walls.iter().flat_map(|w|w.join).filter(Option::is_none).count();
        let title=if data.conflict {crate::sprache::t("Raumkontur · Messflächen abgleichen").to_owned()}else{
            crate::sprache::satz!("Raumkonturen · {} geschlossen · {} freie Wandenden",data.loops.len(),issues)
        };
        CollapsingHeader::new(title).id_salt("kontur").show(ui,|ui|{
            if data.conflict{
                ui.colored_label(WARNUNG,crate::sprache::t("Überlagerte, ungültige oder noch nicht abgeglichene Messflächen. Bereich eingrenzen und Nachmessungen prüfen."));
                return
            }
            ui.label(crate::sprache::satz!("Gemessene Vorderseiten · höchstens {:.1} mm Verlängerung bis zum Eckpunkt. Entwurfsfläche ohne Abzug für Bauteile.",eps*1000.));
            if items.iter().any(|i|i.kind=="Wand" && klein_und_offen(i)){
                ui.small(crate::sprache::t("Ungeprüfte kleine Teilflächen schließen keine Raumkontur."));
            }
            if let Some(n)=draw(ui,&data,items,index){target=Some(n)}
            if issues>0{
                ui.label(crate::sprache::t("Kreis am freien Ende · Ecke von beiden Seiten mit Übergang zur nächsten Wand aufnehmen."));
            }
            for (j,r) in data.loops.iter().enumerate(){
                ui.strong(crate::sprache::satz!("Kontur {} · {:.3} m² · Umfang {:.3} m",j+1,r.projected_m2,r.perimeter_m));
                ui.label(crate::sprache::satz!("Gemeinsam beobachteter Höhenbereich {:.3} bis {:.3} m · größte Verlängerung {:.1} mm",r.shared_z_m[0],r.shared_z_m[1],r.max_extension_m*1000.));
                ui.horizontal_wrapped(|ui|{
                    for &n in &r.faces {
                        if ui.selectable_label(index==Some(n),crate::sprache::satz!("Wand {}",n+1)).clicked(){target=Some(n);}
                    }
                });
            }
            for f in &data.walls{
                let i=items[f.index];
                let (color,s)=status(i);
                let name=if i.id.is_empty(){crate::sprache::satz!("Wand {}",f.index+1)}else{format!("{} · {}",f.index+1,i.id)};
                if ui.selectable_label(index==Some(f.index),RichText::new(format!("{name} · {s}")).color(color)).clicked(){target=Some(f.index)}
                for (id,r) in i.source.quality["edges"].as_array().into_iter().flatten().chain(&i.proof.unresolved).enumerate(){
                    if let Some(label)=hint(r){ui.label(format!("{} · {}",id+1,crate::sprache::t(label)));}
                    if let Some(next)=r["retake"]["action"].as_str(){ui.label(crate::sprache::meldung(next));}
                }
            }
            if index.is_some() && !data.loops.is_empty() && ui.button(crate::sprache::t("Konturbericht speichern …")).clicked(){
                if let Some(dir)=rfd::FileDialog::new().pick_folder(){
                    let references=items.iter().enumerate().map(|(n,i)|json!({"index":n,"id":i.id,"level":i.level,"run":i.run,"geometry":i.geom,"errorM":i.source.error,"controlMaxM":i.source.quality["controlMaxM"],"open":i.proof.unresolved.len(),"sharedRims":i.source.quality["sharedRims"],"edgeCheck":i.proof.alignment})).collect::<Vec<_>>();
                    let report=json!({"schemaVersion":"kionov.survey-outlines/1","draft":true,"maxExtensionM":eps,"loops":data.loops,"references":references});
                    let status=protokoll::neu(&dir.join("survey.outlines.json"),&serde_json::to_vec_pretty(&report).unwrap()).map(|_|"Konturbericht gespeichert und wieder gelesen.".to_owned()).unwrap_or_else(|e|e);
                    ui.data_mut(|d|d.insert_temp(key.with("save"),status));
                }
            }
            if let Some(msg)=ui.data(|d|d.get_temp::<String>(key.with("save"))){ui.label(crate::sprache::meldung(msg));}
        });
    });
    target
}
impl Survey {
    pub(super) fn raumstand(&self, ui: &mut Ui) -> Option<usize> {
        let active = self.items.get(self.selected)?;
        let base = self.runs.get(&active.run)?;
        if active.old_base.is_some() {
            return None;
        }
        let mut rows = vec![];
        let mut tol = base.limit;
        let mut eps = base.resolution;
        for (n, i) in self.items.iter().enumerate() {
            let Some(run) = self.runs.get(&i.run) else {
                continue;
            };
            if i.level == active.level && i.old_base.is_none() && mobil::same_area(run, base) {
                tol = tol.min(run.limit);
                eps = eps.min(run.resolution);
                rows.push(n);
            }
        }
        let active = rows.iter().position(|&n| n == self.selected)?;
        // Keep only the geometry and quality needed by the report. Source paths and
        // image data are never copied to an export.
        let small = rows.iter().map(|&n| &self.items[n]).collect::<Vec<_>>();
        let row = zeige(ui, &small, eps, tol, Some(active))?;
        rows.get(row).copied()
    }
}
#[test]
fn offene_ecke_ist_kein_raum() {
    let wall = |x, y, d, w| Item {
        kind: "Wand".into(),
        geom: [x, y, 0., d, w, 3., 0.],
        ..Default::default()
    };
    let mut list = vec![
        wall(0., 0., 0., 4.),
        wall(4., 0., 90., 3.),
        wall(4., 3., 180., 4.),
        wall(0., 3., -90., 2.8),
    ];
    let check = |rows: &[Item]| study(&rows.iter().collect::<Vec<_>>(), 0.01);
    assert!(check(&list).loops.is_empty());
    list[3].geom[4] = 2.995;
    list[3].source.quality = json!({"patch":{"limited":true}});
    assert!(check(&list).loops.is_empty());
    list[3].checked = true;
    let room = check(&list);
    assert_eq!(room.loops.len(), 1);
    let r = &room.loops[0];
    assert!((r.projected_m2 - 12.).abs() < 1e-8 && (r.max_extension_m - 0.005).abs() < 1e-8);
    list.push(wall(2., 0., 90., 3.));
    assert_eq!(check(&list).loops.len(), 2);
    list[1].geom[2] = 3.;
    assert_eq!(check(&list).loops.len(), 1);
    list[0].correcting = true;
    assert!(check(&list).loops.is_empty());
}

impl Survey {
    pub(super) fn eckenhinweise(&self, n: usize) -> Vec<String> {
        let Some(i) = self.items.get(n) else {
            return vec![];
        };
        let Some(base) = self.runs.get(&i.run) else {
            return vec![];
        };
        let rows = self
            .items
            .iter()
            .filter(|j| {
                j.level == i.level
                    && j.old_base.is_none()
                    && self
                        .runs
                        .get(&j.run)
                        .is_some_and(|r| mobil::same_area(base, r))
            })
            .collect::<Vec<_>>();
        let tol = rows
            .iter()
            .filter_map(|j| self.runs.get(&j.run))
            .map(|r| r.limit.min(r.resolution))
            .fold(0.15_f64, f64::min);
        let area = study(&rows, tol);
        let mut todo = vec![];
        if area.conflict {
            todo.push(format!("{} · Entgegengesetzte oder überlappende Messflächen vor dem Schließen des Raums prüfen.",base.area));
        }
        for face in &area.walls {
            for (k, v) in face.join.iter().enumerate() {
                if v.is_none() {
                    let xy = if k == 0 { face.a } else { face.b };
                    todo.push(format!("{} · {} · Ecke {} bei X {:.3} / Y {:.3} m aus zwei versetzten Positionen mit angrenzender Wand aufnehmen.",base.area,rows[face.index].id,if k==0{"A"}else{"B"},xy[0],xy[1]));
                }
            }
        }
        todo
    }
}
