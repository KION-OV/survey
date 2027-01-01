use super::*;
use egui::{Color32, Rect, Sense, TextureHandle, TextureOptions, Ui, Vec2};
struct Textur {
    stand: Arc<()>,
    blick: Blick,
    schnitt: Schnitt,
    wahl: Option<u32>,
    size: [usize; 2],
    bild: TextureHandle,
    glatt: bool,
}
/// Ergebnis des aktuellen Frames. Ein leerer Klick hebt die Auswahl auf.
#[derive(Default)]
pub struct StabAktion {
    /// Primärklick im Bild einschließlich Hintergrund.
    pub geklickt: bool,
    /// Nur bei einem erfolgreichen Klick gesetzt.
    pub treffer: Option<StabTreffer>,
    /// True bei Verwendung des instanzierten WGPU-Passes.
    pub gpu: bool,
    /// Zahl der logischen Objekte in den zum Zeichnen zugelassenen Blöcken vor dem Tiefentest.
    pub instanzen: usize,
}
/// Zustand einer einzelnen Zeichenfläche. Für jedes Gerät und Fenster neu erzeugen.
/// Der Host prüft den Modellstand und verwaltet den fachlichen Rückweg über die ID.
#[derive(Default)]
pub struct StabViewer {
    /// Zoom, Drehung und Bildausschnitt wie im allgemeinen Viewer.
    pub blick: Blick,
    /// Optionaler sichtbarer Halbraum in Weltmetern.
    pub schnitt: Schnitt,
    /// Markierte Nummer, auch direkt aus einer Objektliste setzbar.
    pub wahl: Option<u32>,
    /// Erzwingt den Softwarepfad. Für große Übersichten WGPU verwenden.
    pub cpu: bool,
    /// Vier zusätzliche Softwareproben. WGPU verwendet die Abtastung des Fensters.
    pub glatt: bool,
    textur: Option<Textur>,
    #[cfg(feature = "gpu")]
    cache: geraet::Cache,
}
impl StabViewer {
    /// Fokussiert die Mitte der Objekthülle. Der Ausschnitt in Metern bezieht sich auf
    /// die kürzere Fensterseite. Filter und Schnitt bleiben erhalten.
    pub fn fokus(&mut self, m: &Bestand, id: u32, spanne: f32) -> bool {
        let Some(ziel) = m.zentrum(id) else {
            return false;
        };
        if !spanne.is_finite() || spanne <= 0. {
            return false;
        }
        self.blick.einpassen();
        self.blick.ziel = Some((ziel, spanne));
        self.wahl = Some(id);
        true
    }
    /// Zeichnet die aktuelle Auswahl, wertet Klicks aus und übernimmt die
    /// Kameragesten von [`Blick::steuern`]. Größe in logischen egui-Punkten.
    /// Bei WGPU im Fensterkonstruktor `gpu_init` aufrufen und 32 Bit Tiefe vorsehen.
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        m: &Bestand,
        groesse: Vec2,
    ) -> Result<StabAktion, String> {
        let (r, a) = ui.allocate_exact_size(groesse, Sense::click_and_drag());
        let mouse = a.hover_pos().filter(|p| r.contains(*p));
        self.blick.steuern(ui, &a, mouse, true);
        let faktor = ui.ctx().pixels_per_point();
        let limit = ui.input(|i| i.max_texture_side.clamp(1, 4096));
        let size =
            [r.width(), r.height()].map(|v| (v * faktor).round().clamp(1., limit as f32) as usize);
        let c = m.kamera(self.blick, size);
        if !c.scale.is_finite()
            || c.scale <= 0.
            || !c.ox.is_finite()
            || !c.oy.is_finite()
            || !c.right.0.is_finite()
        {
            return Err("Ungültige Stabkamera.".into());
        }
        let mut aktion = StabAktion {
            geklickt: a.clicked(),
            ..Default::default()
        };
        if self.wahl.is_some_and(|id| !m.objekt.contains_key(&id)) {
            self.wahl = None;
        }
        if aktion.geklickt {
            if let Some(p) = mouse {
                let q = (p - r.min) / r.size();
                let xy = [
                    (q.x * size[0] as f32) as usize,
                    (q.y * size[1] as f32) as usize,
                ];
                aktion.treffer = m.auswahl(&c, size, xy, self.schnitt);
            }
            self.wahl = aktion.treffer.map(|t| t.id);
            ui.ctx().request_repaint();
        }
        let maler = ui.painter_at(r);
        maler.rect_filled(r, 0., Color32::from_rgb(243, 247, 250));
        #[cfg(feature = "gpu")]
        if let Some(config) = crate::gpu::config(ui.ctx()).filter(|_| !self.cpu) {
            self.textur = None;
            aktion.gpu = true;
            aktion.instanzen = self.cache.zeichnen(
                &maler,
                r,
                m,
                &c,
                size,
                self.schnitt,
                self.wahl,
                config.format,
            );
            return Ok(aktion);
        }
        #[cfg(feature = "gpu")]
        {
            self.cache = geraet::Cache::default();
        }
        aktion.instanzen = m
            .kandidaten(&c, [0.; 2], size.map(|x| x as f32), self.schnitt)
            .map(|b| m.bereich(b).len())
            .sum();
        if self.textur.as_ref().is_none_or(|t| {
            !Arc::ptr_eq(&t.stand, &m.stand)
                || t.glatt != self.glatt
                || t.size != size
                || t.blick != self.blick
                || t.schnitt != self.schnitt
                || t.wahl != self.wahl
        }) {
            let raster = if self.glatt {
                m.rendern_glatt(&c, size, self.schnitt, self.wahl)?
            } else {
                m.rendern(&c, size, self.schnitt, self.wahl)?
            };
            let bild = ui.ctx().load_texture(
                "Stäbe",
                egui::ColorImage::from_rgb(size, raster.farben.as_flattened()),
                TextureOptions::LINEAR,
            );
            self.textur = Some(Textur {
                stand: m.stand.clone(),
                glatt: self.glatt,
                size,
                blick: self.blick,
                schnitt: self.schnitt,
                wahl: self.wahl,
                bild,
            });
        }
        maler.image(
            self.textur.as_ref().unwrap().bild.id(),
            r,
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            Color32::WHITE,
        );
        Ok(aktion)
    }
}
