//! Beide Zusatzfenster verwenden direkt die aktuelle Auswahl des Hauptfensters.
//! Einbettungen ohne native Zweitfenster zeigen denselben Inhalt angedockt.
use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Fenster {
    Tabelle,
    Detail,
}
impl Fenster {
    fn name(self) -> &'static str {
        match self {
            Self::Tabelle => "Modellwerte",
            Self::Detail => "Detail",
        }
    }
}
impl App {
    pub(super) fn andocktaste(&mut self, ui: &mut Ui, fenster: Fenster) {
        if ui.ctx().embed_viewports() || ui.available_width() < 99. {
            return;
        }
        let f = &mut self.ordnung.frei[fenster as usize];
        if ui
            .small_button(if *f {
                crate::sprache::t("Andocken")
            } else {
                crate::sprache::t("Zweitfenster")
            })
            .on_hover_text(if *f {
                crate::sprache::t("Zurück ins Hauptfenster · Strg+Enter")
            } else {
                crate::sprache::t("Als eigenes Fenster öffnen")
            })
            .clicked()
        {
            *f = !*f;
            self.platz.nav.sprung_tabelle = true;
            ui.ctx().request_repaint_of(ViewportId::ROOT);
        }
    }
    pub(super) fn zweitfenster(
        &mut self,
        c: &Context,
        fenster: Fenster,
        inhalt: impl Fn(&mut App, &mut Ui),
    ) -> bool {
        let ix = fenster as usize;
        if !self.ordnung.frei[ix] {
            return false;
        }
        if c.embed_viewports() {
            self.ordnung.frei[ix] = false;
            return false;
        }
        let name = fenster.name();
        let min = if fenster == Fenster::Tabelle {
            vec2(440., 235.)
        } else {
            vec2(285., 255.)
        };
        let [w, h] = self.ordnung.zweitgroesse[ix];
        let max = c
            .input(|i| i.viewport().monitor_size)
            .unwrap_or(vec2(1500., 1000.));
        let size = vec2(w, h).min(max - vec2(65., 96.)).max(min);
        let mut fensterbau = ViewportBuilder::default()
            .with_title(format!("{} · {name}", self.plan.name))
            .with_inner_size(size)
            .with_min_inner_size(min);
        if self.capture.is_some() {
            fensterbau = fensterbau
                .with_active(false)
                .with_position([-8192., 0.])
                .with_taskbar(false);
        }
        let gesperrt = self.suche.offen
            || self.pfad.is_some()
            || self.auftrag.is_some()
            || self.einrichtung.is_some()
            || self.bestaetigung.is_some()
            || self.platz.nav.mobilbaum;
        c.show_viewport_immediate(
            ViewportId::from_hash_of(("survey", name)),
            fensterbau,
            |ctx, klasse| {
                if klasse == ViewportClass::Embedded {
                    self.ordnung.frei[ix] = false;
                    return false;
                }
                if ctx.input(|i| i.viewport().close_requested())
                    || (!gesperrt
                        && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)))
                {
                    self.ordnung.frei[ix] = false;
                    self.platz.nav.sprung_tabelle = true;
                    ctx.request_repaint_of(ViewportId::ROOT);
                    return true;
                }
                let r = ctx.screen_rect();
                if r.width() >= min.x && r.height() >= min.y {
                    self.ordnung.zweitgroesse[ix] = [r.width(), r.height()];
                }
                if self.capture.is_some() && self.frame == 3 {
                    eprintln!(
                        "SURVEY · {name} · natives Zweitfenster · {:.0} × {:.0}",
                        r.width(),
                        r.height()
                    );
                }
                CentralPanel::default()
                    .frame(Frame::new().fill(WHITE).inner_margin(10))
                    .show(ctx, |ui| {
                        if gesperrt {
                            ui.disable();
                        }
                        kompakt(ui);
                        inhalt(self, ui);
                    });
                if ctx.input(|i| !i.events.is_empty()) {
                    ctx.request_repaint_of(ViewportId::ROOT);
                }
                true
            },
        )
    }
}
