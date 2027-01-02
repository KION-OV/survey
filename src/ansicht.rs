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
    pub(crate) fenster: crate::modellblick::Planfenster,
    pub liste: bool,
    pub maus: Option<[f64; 2]>,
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
        if self.raum {
            use ansicht3d::plan::Wahl;
            let b = &p.bezug;
            let groesse = ui.available_height().max(85.);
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
                    ui.colored_label(ui.visuals().error_fg_color, crate::sprache::meldung(e));
                }
            }
            return;
        }
        self.maus = None;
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
            ui.label(crate::sprache::t(
                "PLAN · Platte in Türkis, Treppenöffnungen in Orange, Dachplatte in Grau",
            ));
        }
        if self.liste {
            ui.add(
                TextEdit::singleline(&mut self.suchtext)
                    .hint_text(crate::sprache::t("Art oder Objektkennung filtern"))
                    .desired_width(270.),
            );
            let hit = idx
                .iter()
                .filter(|x| q.is_empty() || x.label().to_lowercase().contains(&q))
                .collect::<Vec<_>>();
            if hit.is_empty() {
                ui.label(crate::sprache::t(
                    "Keine passenden Objekte. Ändere Filter oder Geschoss.",
                ));
            }
            ScrollArea::vertical()
                .id_salt(("objektliste", p.aktiv))
                .max_height((ui.available_height() - 25.).max(40.))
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
            ui.label(crate::sprache::t(
                "Dieses Geschoss enthält keine lesbaren Zeichenobjekte.",
            ));
        } else {
            let (pen, r, a) = flaeche(ui, (ui.available_height() - 24.).max(70.), false);
            if let Some(pos) = a.hover_pos() {
                let delta = ui.input(|i| i.smooth_scroll_delta.y);
                let vorher = self.zoom;
                self.zoom = (vorher * (delta * 0.0035).exp()).clamp(0.35, 25.);
                self.verschiebung +=
                    (pos - r.center() - self.verschiebung) * (1. - self.zoom / vorher);
            }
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
            self.maus = a.hover_pos().filter(|_| scale > 0.).map(|pos| {
                let xy = extent.center() + (pos - r.center() - self.verschiebung) / scale;
                [xy.x as f64, xy.y as f64]
            });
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
                    if (d < best || d <= best + 0.1 && v.bezug.is_some()) && v.art != "Decke" {
                        best = d;
                        next = Some(v.token.clone());
                    }
                }
            }
            if pick.is_some() {
                *wahl = next;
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
        ui.label(txt(crate::sprache::satz!(
            "{count} Objekte im Geschoss   ·   {} im Modell   ·   Nur lesen",
            p.teile.len()
        )));
    }
}
