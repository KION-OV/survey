//! Planansicht für die gelesenen Zeichenobjekte. X nach rechts, Y nach unten wie in PLAN.
use crate::{
    anzeige::*,
    design::*,
    plan::{Plan, Pt},
};
use eframe::egui::*;
#[derive(Default)]
pub struct Ansicht {
    pub raum: bool,
    pub(crate) fenster: ansicht3d::plan::Fenster,
    pub liste: bool,
    pub suchtext: String,
    pub zoom: f32,
    pub verschiebung: Vec2,
}
impl Ansicht {
    pub fn neu() -> Self {
        Self {
            zoom: 1.,
            ..Default::default()
        }
    }
    pub fn zeichnen(&mut self, ui: &mut Ui, p: &mut Plan, wahl: &mut Option<String>) {
        if !p.raummodell.vorhanden() {
            self.raum = false;
            self.fenster.verwerfen();
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(!self.raum && !self.liste, "Grundriss")
                .clicked()
            {
                self.raum = false;
                self.liste = false;
            }
            if p.raummodell.vorhanden()
                && ui
                    .selectable_label(self.raum, "3D")
                    .on_hover_text("Gebäudemodell aus KIONOV.plan")
                    .clicked()
            {
                self.raum = true;
                self.liste = false;
            }
            if ui
                .selectable_label(!self.raum && self.liste, "Objekte")
                .clicked()
            {
                self.raum = false;
                self.liste = true;
            }
            ComboBox::from_id_salt("geschoss")
                .width(180.)
                .selected_text(p.ebenentext(p.aktiv))
                .show_ui(ui, |ui| {
                    for i in 0..p.ebenen.len() {
                        let label = p.ebenentext(i);
                        if ui.selectable_value(&mut p.aktiv, i, label).changed() {
                            self.zoom = 1.;
                            self.verschiebung = Vec2::ZERO;
                            *wahl = p
                                .teile
                                .iter()
                                .find(|e| e.geschoss == i)
                                .map(|v| v.token.clone());
                        }
                    }
                });
            if !self.liste && !self.raum {
                if ui.button("−").on_hover_text("Verkleinern").clicked() {
                    self.zoom = (self.zoom / 1.2).max(0.35)
                }
                if ui.button("+").on_hover_text("Vergrößern").clicked() {
                    self.zoom = (self.zoom * 1.2).min(25.)
                }
                if ui.button("Einpassen").clicked() {
                    self.zoom = 1.;
                    self.verschiebung = Vec2::ZERO
                }
            }
        });
        if self.raum {
            use ansicht3d::plan::Wahl;
            let b = &p.bezug;
            let rest = ui.clip_rect().bottom() - ui.cursor().min.y - 22.;
            let groesse = rest
                .min(ui.ctx().screen_rect().height() - 235.)
                .clamp(194., 1400.);
            let stand = (
                b.projekt_id.as_str(),
                p.raumkennung.as_str(),
                b.revision.as_str(),
                b.digest.as_str(),
            );
            match self
                .fenster
                .zeigen(ui, &p.raummodell, stand, p.aktiv, wahl.as_deref(), groesse)
            {
                Ok(Wahl::Objekt { token, ebene }) => {
                    // Ergänzende Hüllflächen haben nicht immer einen Eintrag
                    // in der 2D-Liste. Nie einen fremden Eintrag auswählen.
                    let teil = p.teile.iter().find(|t| t.token == token);
                    *wahl = teil.map(|t| t.token.clone());
                    let ziel = teil.map_or(ebene, |t| t.geschoss);
                    if ziel < p.ebenen.len() {
                        p.aktiv = ziel;
                    }
                }
                Ok(Wahl::Leer) => *wahl = None,
                Ok(Wahl::Unveraendert) => {}
                Err(e) => {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
            }
            return;
        }
        let q = self.suchtext.to_lowercase();
        let idx = p
            .teile
            .iter()
            .filter(|v| v.geschoss == p.aktiv)
            .collect::<Vec<_>>();
        let count = idx.len();
        let floor = p.hoehen.geschosse.get(p.aktiv);
        let mut contours = Vec::new();
        if let Some(e) = floor {
            if let Some(plate) = &e.plate {
                contours.push((&plate.outline, TEAL));
            }
            for hole in &e.holes {
                contours.push((hole, WARNUNG));
            }
            if p.aktiv + 1 == p.ebenen.len() {
                if let Some(roof) = &p.hoehen.dach {
                    contours.push((&roof.outline, SUB));
                }
            }
        }
        contours.retain(|(line, _)| {
            line.len() >= 3
                && line
                    .iter()
                    .all(|q| q.x.abs() <= 100000. && q.y.abs() <= 100000.)
        });
        if !self.liste && !contours.is_empty() {
            ui.label("PLAN · Platte in Türkis, Treppenöffnungen in Orange, Dachplatte in Grau");
        }
        if self.liste {
            ui.add(
                TextEdit::singleline(&mut self.suchtext)
                    .hint_text("Art oder Objektkennung filtern")
                    .desired_width(270.),
            );
            let hit = idx
                .iter()
                .filter(|x| q.is_empty() || x.label().to_lowercase().contains(&q))
                .collect::<Vec<_>>();
            if hit.is_empty() {
                ui.label("Keine passenden Objekte. Ändere Filter oder Geschoss.");
            }
            ScrollArea::vertical()
                .id_salt(("objektliste", p.aktiv))
                .max_height(flaechenhoehe(ui) + 30.)
                .show_rows(ui, 38., hit.len(), |ui, range| {
                    for i in range {
                        let v = hit[i];
                        let label = format!(
                            "{}    ·    {}    ·    {} m",
                            v.art,
                            v.token,
                            zahl(v.laenge(), 2)
                        );
                        let sel = wahl.as_ref() == Some(&v.token);
                        if ui
                            .add_sized(
                                [ui.available_width(), 38.],
                                SelectableLabel::new(sel, label),
                            )
                            .clicked()
                        {
                            *wahl = Some(v.token.clone());
                        }
                    }
                });
        } else if count == 0 && contours.is_empty() {
            ui.label("Dieses Geschoss enthält keine lesbaren Zeichenobjekte.");
        } else {
            let (pen, r, a) = flaeche(
                ui,
                (ui.ctx().screen_rect().height() - 322.).clamp(260., 760.),
                false,
            );
            if a.dragged() {
                self.verschiebung += a.drag_delta()
            }
            let mut extent = Rect::NOTHING;
            let xy = |p: Pt| pos2(p.x as f32, p.y as f32);
            for v in &idx {
                extent.extend_with(xy(v.a));
                extent.extend_with(xy(v.b));
            }
            for (line, _) in &contours {
                for point in *line {
                    extent.extend_with(xy(*point));
                }
            }
            let scale = ((r.width() - 28.) / extent.width().max(1.))
                .min((r.height() - 28.) / extent.height().max(1.))
                * self.zoom;
            self.verschiebung = self
                .verschiebung
                .clamp(-r.size() * self.zoom, r.size() * self.zoom);
            let at = |p: Pt| r.center() + self.verschiebung + (xy(p) - extent.center()) * scale;
            for (line, color) in contours {
                pen.add(Shape::closed_line(
                    line.iter().copied().map(at).collect(),
                    Stroke::new(1.3_f32, color),
                ));
            }
            let pick = a.interact_pointer_pos().filter(|_| a.clicked());
            let mut best = 11.;
            let mut next = None;
            let mut selected = None;
            for v in &idx {
                let u = at(v.a);
                let b = at(v.b);
                let delta = b - u;
                let width = (v.dicke as f32 * scale).clamp(1.25, 18.);
                let tone = match v.art.as_str() {
                    "Wand" => INK,
                    "Träger" => Color32::from_rgb(44, 100, 123),
                    "Fenster" | "Tür" => TEAL,
                    "Decke" => EDGE,
                    _ => SUB,
                };
                if v.art == "Decke" {
                    pen.rect_stroke(
                        Rect::from_two_pos(u, b),
                        0,
                        Stroke::new(1_f32, EDGE),
                        StrokeKind::Inside,
                    );
                } else if u.distance(b) < 1. {
                    pen.circle_filled(u, width.max(3.), tone);
                } else {
                    pen.line_segment([u, b], Stroke::new(width, tone));
                }
                if wahl.as_ref() == Some(&v.token) {
                    selected = Some((u, b, width, &v.token))
                }
                if let Some(mouse) = pick {
                    let nearest = u + delta
                        * ((mouse - u).dot(delta) / delta.length_sq().max(0.001)).clamp(0., 1.);
                    let d = mouse.distance(nearest);
                    if d < best && v.art != "Decke" {
                        best = d;
                        next = Some(v.token.clone());
                    }
                }
            }
            if next.is_some() {
                *wahl = next
            }
            if let Some((u, b, width, key)) = selected {
                pen.line_segment([u, b], Stroke::new(width + 2., TEAL));
                pen.circle_filled(u, 4., AQUA);
                pen.text(
                    r.left_top() + vec2(4., 4.),
                    Align2::LEFT_TOP,
                    key,
                    sem(13.),
                    TEAL,
                );
            }
        }
        ui.label(txt(format!(
            "{count} Objekte im Geschoss   ·   {} im Modell   ·   Nur lesen",
            p.teile.len()
        )));
    }
}
