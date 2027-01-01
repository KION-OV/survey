//! Softwarebild ohne Fenster, Textur oder egui-Kontext.
//! SPDX-License-Identifier: AGPL-3.0-only
use crate::{treffer::Index, Bild, Blick, Darstellung, Kennung, Modell, Punkt, Rgb, Schnitt};
use std::sync::OnceLock;

/// Ein fertiges Bild mit unveränderlicher Zuordnung zum gerenderten Modell.
/// Alle Abfragen verwenden Ausgabepixel ab links oben, X nach rechts, Y nach unten.
/// Der räumliche Index entsteht erst bei der ersten geometrischen Abfrage.
pub struct CpuBild<'m> {
    modell: &'m Modell,
    bild: Bild,
    farben: Vec<Rgb>,
    schnitt: Schnitt,
    index: OnceLock<Index>,
}

impl Modell {
    /// Rendert mit einer Probe pro Pixel, ohne Auswahl oder Transparenz.
    /// Die Auflösung muss je Seite zwischen 1 und 4096 Pixeln liegen.
    /// Ungültige Schnitte und nicht darstellbare Kamerawerte liefern einen Fehler.
    /// Vor der Ausgabe den Quellstand im Host prüfen, etwa mit [`crate::Ansicht::abgleichen`].
    pub fn rendern(
        &self,
        blick: Blick,
        size: [usize; 2],
        schnitt: Schnitt,
    ) -> Result<CpuBild<'_>, String> {
        if !size.iter().all(|n| (1..=4096).contains(n)) {
            return Err("Je Bildseite sind 1 bis 4096 Pixel möglich.".into());
        }
        if schnitt.is_some_and(|(i, h, _)| i >= 3 || !h.is_finite()) {
            return Err(
                "Die Schnittebene braucht eine Achse von 0 bis 2 und eine endliche Lage.".into(),
            );
        }
        let z = self.szene();
        let cam = blick.kamera(&z, size);
        // Extremwerte aus externen Kameradaten dürfen bei der Rasterung
        // weder überlaufen noch beliebig lange Linienläufe auslösen.
        if !blick.pitch.is_finite()
            || !blick.zoom.is_finite()
            || blick.zoom <= 0.
            || blick.ziel.is_some_and(|(_, s)| s <= 0.)
            || !(cam.scale > 0. && cam.scale.is_finite())
            || !cam.right.0.is_finite()
            || !cam.ox.is_finite()
            || !cam.oy.is_finite()
            || cam.ox.abs().max(cam.oy.abs()) + cam.scale * z.mass as f32 > 1e9
        {
            return Err(
                "Kamerawerte oder Bildausschnitt liegen außerhalb des darstellbaren Bereichs."
                    .into(),
            );
        }
        let k = Darstellung {
            size,
            ss: 1,
            wahl: None,
            glas: None,
            schnitt,
            gpu: false,
        };
        let raster = Bild::rastern(&z, &cam, k, size, 1, |_| {});
        Ok(CpuBild {
            modell: self,
            schnitt,
            index: OnceLock::new(),
            farben: raster.color,
            bild: Bild {
                cam,
                size,
                blick,
                ss: 1,
                texture: None,
                ids: raster.owner,
                tiefe: raster.depth,
                wahl: None,
                glas: None,
            },
        })
    }
}

impl<'m> CpuBild<'m> {
    /// RGB8 in Zeilenfolge ohne Füllbytes. Für Encoder liefert `farben().as_flattened()` die Bytes.
    pub fn farben(&self) -> &[Rgb] {
        &self.farben
    }

    /// Kamera, Größe, IDs und Tiefen desselben Bildes. Die Textur bleibt leer.
    pub fn bild(&self) -> &Bild {
        &self.bild
    }

    fn offset(&self, [x, y]: [usize; 2]) -> Option<usize> {
        let [w, h] = self.bild.size;
        (x < w && y < h).then(|| y * w + x)
    }

    /// Liefert den sichtbaren Rasterbesitzer und seine Puffertiefe in Metern.
    /// Hintergrund und Pixel außerhalb des Bildes haben keinen Besitzer.
    pub fn pixel(&self, xy: [usize; 2]) -> Option<(&'m Kennung, f32)> {
        let i = self.offset(xy)?;
        Some((self.modell.kennung(self.bild.ids[i])?, self.bild.tiefe[i]))
    }

    /// Wählt wie der Viewer am Pixelzentrum, einschließlich Fangradius für Linien und Punkte.
    /// Am Rand kann das Ergebnis von [`Self::pixel`] abweichen. Zum Messen den Weltpunkt
    /// verwenden, da die Rastertiefe bei Linien einen Toleranzbereich hat.
    pub fn auswahl(&self, xy: [usize; 2]) -> Option<(&'m Kennung, Punkt)> {
        self.offset(xy)?;
        let z = self.modell.szene();
        let index = self.index.get_or_init(|| Index::neu(&z));
        let p = egui::vec2(xy[0] as f32 + 0.5, xy[1] as f32 + 0.5);
        let (id, _, ort) = index.punkt(&z, &self.bild, p, self.schnitt, true);
        Some((self.modell.kennung(id)?, ort?))
    }
}
