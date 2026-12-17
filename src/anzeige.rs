//! Wiederverwendbare Anzeigeelemente. Maße der Arbeitsfläche bleiben relativ.
use crate::design::*;
use eframe::egui::*;
pub fn zahl(x: f64, stellen: usize) -> String {
    let s = format!("{x:.stellen$}");
    let (a, b) = s.split_once('.').unwrap_or((&s, ""));
    let mut v = if a.starts_with('-') {
        "−".to_owned()
    } else {
        String::new()
    };
    let a = a.trim_start_matches('-');
    for (i, c) in a.chars().enumerate() {
        if i > 0 && (a.len() - i) % 3 == 0 {
            v.push('.')
        }
        v.push(c)
    }
    if !b.is_empty() {
        v.push(',');
        v.push_str(b)
    }
    v
}
pub fn werte(ui: &mut Ui, values: &[(&str, String)]) {
    let cols = if ui.available_width() < 480. {
        2
    } else {
        values.len().min(4)
    };
    let w = (ui.available_width() - 8. * (cols as f32 - 1.)) / cols as f32;
    for row in values.chunks(cols.max(1)) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            for (name, value) in row {
                Frame::new()
                    .fill(PAPER)
                    .corner_radius(9)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width((w - 24.).max(40.));
                            ui.spacing_mut().item_spacing.y = 4.;
                            ui.add(Label::new(txt(*name)).wrap());
                            ui.add(
                                Label::new(bold(value, if w < 150. { 15. } else { 18. })).wrap(),
                            );
                        });
                    });
            }
        });
    }
    ui.add_space(5.);
}
pub fn textzeile(ui: &mut Ui, label: &str, value: &str) {
    let w = ui.available_width();
    ui.horizontal_top(|ui| {
        ui.allocate_ui(vec2((w * 0.42).min(160.), 17.), |ui| {
            ui.label(RichText::new(label).size(13.).color(SUB));
        });
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            ui.add(Label::new(bold(value, 13.)).wrap());
        });
    });
    ui.add_space(2.);
}
pub fn band(ui: &mut Ui, t: &str) {
    ui.add_space(3.);
    ui.label(bold(t, 15.));
    ui.add_space(2.);
}
pub fn flaeche(ui: &mut Ui, h: f32, dark: bool) -> (Painter, Rect, Response) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
    let p = ui.painter_at(r);
    p.rect_filled(r, 9, if dark { NAVY } else { PAPER });
    (p, r.shrink(12.), resp)
}
pub fn motiv(
    ui: &mut Ui,
    bytes: &'static [u8],
    name: &'static str,
    height: f32,
) -> (Painter, Rect, Response) {
    let key = Id::new(name);
    let tex = ui
        .ctx()
        .data(|d| d.get_temp::<TextureHandle>(key))
        .unwrap_or_else(|| {
            let t = texture(ui.ctx(), name, bytes);
            ui.ctx().data_mut(|d| d.insert_temp(key, t.clone()));
            t
        });
    let (p, r, resp) = flaeche(ui, height, name != "timber");
    let size = tex.size_vec2();
    let f = (r.width() / size.x).min(r.height() / size.y);
    let bild = Rect::from_center_size(r.center(), size * f);
    p.image(
        tex.id(),
        bild,
        Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
        WHITE,
    );
    (p, bild, resp)
}
pub fn flaechenhoehe(ui: &Ui) -> f32 {
    (ui.ctx().screen_rect().height() - 536.).clamp(218., 480.)
}
