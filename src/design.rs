//! Aus KIONOV.plan, Plan-Rust/src/app.rs und arbeitsplatz.rs, bf3fb6e.
//! Die Navigation und die eingebetteten Markenwerte sind offline verfügbar.
use eframe::egui::*;
pub const NAVY: Color32 = Color32::from_rgb(16, 27, 44);
pub const INK: Color32 = Color32::from_rgb(17, 32, 51);
pub const SUB: Color32 = Color32::from_rgb(82, 98, 120);
pub const EDGE: Color32 = Color32::from_rgb(215, 223, 232);
pub const PAPER: Color32 = Color32::from_rgb(247, 248, 250);
pub const TEAL: Color32 = Color32::from_rgb(0, 120, 140);
pub const AQUA: Color32 = Color32::from_rgb(67, 213, 230);
pub const SOFT: Color32 = Color32::from_rgb(222, 246, 248);
pub const WHITE: Color32 = Color32::WHITE;
pub const RED: Color32 = Color32::from_rgb(180, 35, 24);
pub const GUT: Color32 = Color32::from_rgb(8, 121, 83);
pub const WARNUNG: Color32 = Color32::from_rgb(145, 71, 7);
pub fn sem(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Semi".into()))
}
pub fn bold(txt: impl Into<String>, size: f32) -> RichText {
    let text = txt.into();
    RichText::new(crate::sprache::t(&text))
        .font(sem(size))
        .color(INK)
}
pub fn txt(t: impl Into<String>) -> RichText {
    let text = t.into();
    RichText::new(crate::sprache::t(&text)).size(12.).color(SUB)
}
pub fn style(ctx: &Context) {
    let mut f = FontDefinitions::default();
    for (name, bytes) in [
        (
            "Inter",
            include_bytes!("../assets/Inter-Regular.ttf").as_slice(),
        ),
        (
            "Semi",
            include_bytes!("../assets/Inter-SemiBold.ttf").as_slice(),
        ),
        (
            "Brand",
            include_bytes!("../assets/Montserrat-SemiBold.ttf").as_slice(),
        ),
    ] {
        f.font_data
            .insert(name.into(), FontData::from_static(bytes).into());
        if name == "Inter" {
            f.families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, name.into());
        } else {
            let mut fonts = f.families[&FontFamily::Proportional].clone();
            fonts.insert(0, name.into());
            f.families.insert(FontFamily::Name(name.into()), fonts);
        }
    }
    ctx.set_fonts(f);
    let mut v = Visuals::light();
    v.override_text_color = Some(INK);
    v.window_fill = WHITE;
    v.panel_fill = WHITE;
    v.selection.bg_fill = SOFT;
    v.selection.stroke = Stroke::new(1.5_f32, TEAL);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, EDGE);
    v.widgets.inactive.weak_bg_fill = PAPER;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, EDGE);
    v.widgets.hovered.weak_bg_fill = SOFT;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, TEAL);
    v.widgets.active.weak_bg_fill = SOFT;
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(9);
    }
    v.menu_corner_radius = CornerRadius::same(14);
    v.window_corner_radius = CornerRadius::same(18);
    v.window_stroke = Stroke::new(1.0_f32, EDGE);
    // macOS kann das Systemthema erst im ersten Eingabepaket liefern.
    // Beide Stile müssen bereits vor diesem Wechsel dieselben Maße haben.
    ctx.all_styles_mut(|s| {
        s.visuals = v.clone();
        s.animation_time = 0.0;
        s.spacing.item_spacing = vec2(6., 6.);
        s.spacing.button_padding = vec2(9., 6.);
        s.spacing.interact_size.y = 36.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        s.text_styles.insert(TextStyle::Button, sem(13.));
    });
}
pub(crate) const ACTIVE: Color32 = Color32::from_rgb(34, 56, 80);
pub(crate) const LINE: Color32 = Color32::from_rgb(45, 65, 84);
pub(crate) const ON_DARK: Color32 = Color32::from_rgb(222, 232, 241);
pub const QUIET: Color32 = Color32::from_rgb(157, 181, 200);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) enum Menu {
    #[default]
    Auto,
    Text,
    Symbole,
    Aus,
}
impl Menu {
    pub fn actual(self, width: f32, full: bool) -> Self {
        match self {
            Self::Aus => Self::Aus,
            Self::Auto if width < 960. || full && width < 1230. => Self::Aus,
            Self::Auto if width < 1280. || full => Self::Symbole,
            Self::Auto => Self::Text,
            Self::Text if width < 980. || full && width < 1380. => Self::Symbole,
            other => other,
        }
    }
    pub fn next(self, width: f32, full: bool) -> Self {
        match self.actual(width, full) {
            Self::Text => Self::Symbole,
            Self::Symbole => Self::Aus,
            _ if width < 980. || full && width < 1380. => Self::Symbole,
            _ => Self::Text,
        }
    }
    pub fn width(self) -> f32 {
        match self {
            Self::Text => 224.,
            Self::Symbole => 72.,
            _ => 0.,
        }
    }
}
pub(crate) fn texture(c: &Context, name: &str, data: &'static [u8]) -> TextureHandle {
    use std::sync::{Arc, OnceLock};
    // Die Wortmarken sind 2268 px breit. Das erste Fenster und die Bedienproben
    // melden teilweise nur 2048 px. Nur die beiden verkleinerten Fassungen teilen.
    static INVERS: OnceLock<Arc<ColorImage>> = OnceLock::new();
    static FARBE: OnceLock<Arc<ColorImage>> = OnceLock::new();
    let max = c.input(|i| i.max_texture_side) as u32;
    let decode = |limit: u32| {
        let t = eframe::icon_data::from_png_bytes(data).expect("KIONOV-Marke");
        let pixels = if t.width.max(t.height) > limit {
            let rgba = image::RgbaImage::from_raw(t.width, t.height, t.rgba).unwrap();
            let small = image::DynamicImage::ImageRgba8(rgba)
                .thumbnail(limit, limit)
                .into_rgba8();
            ColorImage::from_rgba_unmultiplied(
                [small.width() as usize, small.height() as usize],
                small.as_raw(),
            )
        } else {
            ColorImage::from_rgba_unmultiplied([t.width as usize, t.height as usize], &t.rgba)
        };
        Arc::new(pixels)
    };
    let pixels = match (name, max) {
        ("KIONOV", 1134..=2267) => INVERS.get_or_init(|| decode(1134)).clone(),
        ("KIONOV Farbe", 1134..=2267) => FARBE.get_or_init(|| decode(1134)).clone(),
        _ => decode(max),
    };
    c.load_texture(name, pixels, TextureOptions::LINEAR)
}

pub struct Workspace {
    logo: TextureHandle,
    sprites: TextureHandle,
}
pub struct Link {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: usize,
}
impl Workspace {
    pub fn new(c: &Context) -> Self {
        Self {
            logo: texture(
                c,
                "KIONOV Farbe",
                include_bytes!("../assets/KIONOV-Farbe.png"),
            ),
            sprites: texture(
                c,
                "KIONOV Bereiche",
                include_bytes!("../assets/KIONOV-Symbole.png"),
            ),
        }
    }
    pub fn brand(&self, ui: &mut Ui, product: &str, grat: bool, klein: bool) -> Response {
        let font = FontId::proportional(if klein { 18. } else { 23. });
        let breite = if grat {
            0.
        } else if klein {
            99.
        } else {
            126.
        };
        let text = ui.painter().layout_no_wrap(product.into(), font, INK);
        let (r, a) = ui.allocate_exact_size(vec2(breite + text.size().x, 36.), Sense::click());
        if !grat {
            ui.painter().image(
                self.logo.id(),
                Rect::from_center_size(
                    r.left_center() + vec2(breite * 0.5, 0.),
                    vec2(breite, breite * 28. / 126.),
                ),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                WHITE,
            );
        }
        ui.painter().galley(
            r.left_center() + vec2(breite, -text.size().y * 0.5),
            text,
            INK,
        );
        access(a, crate::sprache::t("Projektstand"), None)
            .on_hover_text(crate::sprache::t("Projektstand öffnen"))
    }
    pub(crate) fn icon(&self, p: &Painter, q: Pos2, i: usize, size: f32, color: Color32) {
        let uv = pos2((i % 8) as f32 / 8., (i / 8) as f32 / 3.);
        p.image(
            self.sprites.id(),
            Rect::from_center_size(q, Vec2::splat(size)),
            Rect::from_min_size(uv, vec2(1. / 8., 1. / 3.)),
            color,
        );
    }
    pub fn control(&self, ui: &mut Ui, icon: usize, title: &str, active: bool) -> Response {
        let title = crate::sprache::t(title);
        let (r, a) = ui.allocate_exact_size(Vec2::splat(36.), Sense::click());
        if a.hovered() || a.has_focus() || active {
            ui.painter()
                .rect_filled(r, 9, if active { SOFT } else { PAPER });
        }
        self.icon(
            ui.painter(),
            r.center(),
            icon,
            20.,
            if active { TEAL } else { INK },
        );
        access(a, title, Some(active)).on_hover_text(title)
    }
    pub fn search(&self, ui: &mut Ui, width: f32) -> Response {
        if width < 150. {
            return self.control(
                ui,
                1,
                crate::sprache::t("Im Projekt suchen · Strg+K"),
                false,
            );
        }
        let (r, a) = ui.allocate_exact_size(vec2(width, 36.), Sense::click());
        let p = ui.painter();
        p.rect(
            r,
            9,
            PAPER,
            Stroke::new(
                1f32,
                if a.hovered() || a.has_focus() {
                    TEAL
                } else {
                    EDGE
                },
            ),
            StrokeKind::Inside,
        );
        self.icon(p, r.left_center() + vec2(18., 0.), 1, 17., SUB);
        p.text(
            r.left_center() + vec2(34., 0.),
            Align2::LEFT_CENTER,
            if width >= 242. {
                crate::sprache::t("Befehl oder Bauteil")
            } else {
                crate::sprache::t("Suchen")
            },
            FontId::proportional(13.),
            SUB,
        );
        p.text(
            r.right_center() - vec2(12., 0.),
            Align2::RIGHT_CENTER,
            crate::sprache::t("Strg+K"),
            sem(11.5),
            SUB,
        );
        access(a, crate::sprache::t("Befehl oder Bauteil suchen"), None)
    }
    pub fn destination(&self, ui: &mut Ui, link: Link, active: bool, text: bool) -> Response {
        let name = crate::sprache::t(link.title);
        let row = 42.;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), row), Sense::hover());
        let a = ui.interact(r, Id::new(("KIONOV-Bereich", link.id)), Sense::click());
        let p = ui.painter();
        let ink = if active { WHITE } else { ON_DARK };
        if active || a.hovered() || a.has_focus() {
            p.rect_filled(r, 9, if active { ACTIVE } else { LINE });
        }
        if active {
            p.rect_filled(
                Rect::from_center_size(r.left_center() + vec2(1.5, 0.), vec2(3., 26.)),
                2,
                AQUA,
            );
        }
        self.icon(
            p,
            if text {
                r.left_center() + vec2(22., 0.)
            } else {
                r.center()
            },
            link.icon,
            19.,
            if active { AQUA } else { ON_DARK },
        );
        if text {
            p.text(
                r.left_center() + vec2(42., 0.),
                Align2::LEFT_CENTER,
                name,
                if active {
                    sem(14.)
                } else {
                    FontId::proportional(14.)
                },
                ink,
            );
        }
        #[cfg(test)]
        ui.ctx().data_mut(|d| {
            d.insert_temp(Id::new(("Ziel", link.title)), r.intersect(ui.clip_rect()))
        });
        let a = access(a, name, Some(active));
        // Ein dynamisch gemessener Tooltip kann im allerersten Frame die
        // Schaltfläche blockieren. Der Hinweis sitzt außerhalb der Leiste
        // und hat selbst keine anklickbare Fläche.
        if !text && (a.hovered() || a.has_focus()) {
            let pen = ui
                .ctx()
                .layer_painter(LayerId::new(Order::Tooltip, Id::new(("Zielname", link.id))));
            let galley = pen.layout_no_wrap(name.into(), sem(13.), WHITE);
            let area = Rect::from_min_size(
                pos2(r.right() + 18., r.center().y - 16.),
                vec2(galley.size().x + 22., 32.),
            );
            pen.rect_filled(area, 6, NAVY);
            pen.galley(area.center() - galley.size() * 0.5, galley, WHITE);
        }
        a
    }
}
pub fn access(a: Response, label: &str, selected: Option<bool>) -> Response {
    a.widget_info(|| {
        if let Some(current) = selected {
            WidgetInfo::selected(WidgetType::SelectableLabel, a.enabled(), current, label)
        } else {
            WidgetInfo::labeled(WidgetType::Button, a.enabled(), label)
        }
    });
    if a.has_focus() {
        a.ctx.layer_painter(a.layer_id).rect_stroke(
            a.rect.expand(1.),
            6,
            Stroke::new(2f32, TEAL),
            StrokeKind::Outside,
        );
    }
    a.on_hover_cursor(CursorIcon::PointingHand)
}
pub fn title(s: &str, n: f32) -> RichText {
    RichText::new(crate::sprache::t(s))
        .font(FontId::new(n, FontFamily::Name("Brand".into())))
        .color(INK)
}
pub fn card() -> Frame {
    Frame::new()
        .fill(WHITE)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .corner_radius(14)
        .inner_margin(16)
}
pub fn primary(ui: &mut Ui, name: &str) -> Response {
    ui.add_sized(
        [ui.available_width(), 42.],
        Button::new(RichText::new(name).font(sem(14.)).color(WHITE)).fill(INK),
    )
}
