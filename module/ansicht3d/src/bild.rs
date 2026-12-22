//! Orthografische Projektion, Schnitte und Softwareausgabe. Die Fläche
//! am Zeiger und die sichtbare Farbe benutzen denselben Tiefenpuffer.
//! SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use egui::{TextureHandle, TextureOptions, Vec2};
/// Richtungslicht für beide Renderwege. n und -n ergeben dieselbe Helligkeit.
/// Auf geneigten Flächen bleibt die Richtung des Firsts erkennbar.
pub(super) fn licht(n: Punkt) -> f32 {
    (0.76 + 0.21 * n[2].abs() + 0.09 * n[0].abs() + n[2] * (0.17 * n[0] + 0.11 * n[1])) as f32
}
// Canvas::edges vergleicht benachbarte Normalen. Beim Abschneiden würde
// dieselbe horizontale Fläche je nach Größe des Dreiecks 192 oder 193 liefern.
fn normalencode(n: Punkt) -> u8 {
    (1. + n[2].abs() * 192. + n[0].abs() * 61.).round() as u8
}

#[test]
fn ebene_flaechen_haben_keine_innere_kante() {
    let a = [0., 0., 3.];
    let b = [5.36, 0., 3.];
    let c = [5.36, 3.01, 3.];
    let richtung = |u, v| normalencode(einheit(kreuz(minus(u, a), minus(v, a))));
    let erste = richtung(b, c);
    for cm in 200..=440 {
        let d = [0., f64::from(cm) / 100., 3.];
        assert_eq!(richtung(c, d), erste, "Hintere Kante bei {cm} cm");
        assert_eq!(richtung(d, c), erste);
    }
    assert_ne!(richtung(b, [0., 0., 4.]), erste);
}

#[derive(Clone, Copy)]
pub struct Darstellung<'a> {
    pub size: [usize; 2],
    pub ss: usize,
    pub wahl: Option<&'a String>,
    pub glas: Option<&'a String>,
    pub schnitt: Schnitt,
    pub gpu: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blick {
    pub yaw: f32,
    pub pitch: f32,
    /// Weltkoordinate und Bildausschnitt in m an der kürzeren Fensterseite.
    /// So bleibt die Auswahl auch bei anderem Szenenursprung im Mittelpunkt.
    pub ziel: Option<(Punkt, f32)>,
    pub zoom: f32,
    pub pan: Vec2,
}
impl Default for Blick {
    fn default() -> Self {
        Self {
            yaw: -0.68,
            pitch: 0.54,
            ziel: None,
            zoom: 1.,
            pan: Vec2::ZERO,
        }
    }
}
impl Blick {
    pub fn kamera(self, z: &Szene, [w, h]: [usize; 2]) -> Camera {
        let mut cam = if let Some((ziel, spanne)) = self.ziel {
            let mut c = Camera::quelle(&[], self.yaw, self.pitch, w, h, z.herkunft);
            c.scale = w.min(h) as f32 / spanne;
            let p = welt(ziel, z.mitte);
            c.ox = w as f32 * 0.5 - p.dot(c.right) * c.scale;
            c.oy = h as f32 * 0.5 - p.dot(c.down) * c.scale;
            c
        } else {
            Camera::quelle(z.rahmen, self.yaw, self.pitch, w, h, z.herkunft)
        };
        cam.adjust(w, h, self.zoom, [self.pan.x, self.pan.y]);
        cam
    }
}
pub struct Bild {
    pub cam: Camera,
    pub texture: Option<TextureHandle>,
    pub ids: Vec<u32>,
    pub tiefe: Vec<f32>,
    pub ss: usize,
    pub blick: Blick,
    pub size: [usize; 2],
    pub wahl: Option<String>,
    pub glas: Option<String>,
}
pub fn abstand(p: Punkt, s: Option<(usize, f64, bool)>) -> f64 {
    s.filter(|(axis, z, _)| *axis < 3 && z.is_finite())
        .map_or(1., |(j, q, rev)| if rev { p[j] - q } else { q - p[j] })
}
fn clip<const N: usize>(t: [Punkt; N], s: Option<(usize, f64, bool)>, mut emit: impl FnMut(Punkt)) {
    for (a, b) in t.iter().zip(t.iter().cycle().skip(1)) {
        let (x, y) = (abstand(*a, s), abstand(*b, s));
        if x >= 0. {
            emit(*a)
        }
        if (x < 0.) != (y < 0.) {
            emit(plus(*a, mal(minus(*b, *a), x / (x - y))));
        }
    }
}
impl Bild {
    pub fn bauen(
        ctx: &egui::Context,
        z: &Szene,
        b: Blick,
        k: Darstellung<'_>,
        hintergrund: impl FnOnce(&mut dyn FnMut(Punkt, Punkt, Rgb)),
    ) -> Self {
        let wahl = k.wahl;
        let grenze = if k.gpu {
            4096
        } else {
            ctx.input(|i| i.max_texture_side.clamp(1, 4096))
        };
        let size = k.size.map(|x| x.clamp(1, grenze));
        let ss = if k.gpu || size[0] * size[1] > 2_000_000 {
            1
        } else {
            k.ss.clamp(1, 2)
        };
        let gpu = k.gpu;

        let [w, h] = size.map(|x| x * ss);
        let welt = |p| welt(p, z.mitte);

        let cam = b.kamera(z, [w, h]);
        if gpu {
            return Self {
                cam,
                size,
                ss,
                blick: b,
                wahl: wahl.cloned(),
                glas: k.glas.cloned(),
                ids: vec![],
                tiefe: vec![],
                texture: None,
            };
        }
        let mut img = Canvas::new(w, h, ss, &cam);
        let at = |p| cam.project(welt(p));
        let sel = |id| wahl.is_some_and(|s| z.obj.gruppe_fuer(id) == Some(s.as_str()));
        let mut linie = |a, b, c| img.linie(at(a), at(b), c, 0, 0.5);
        hintergrund(&mut linie);
        img.depth_reset();
        let glas = |i| {
            k.glas
                .is_some_and(|s| z.obj.gruppe_fuer(i) == Some(s.as_str()))
        };
        for referenz in [false, true] {
            if referenz && k.glas.is_none() {
                break;
            }
            img.referenz = referenz;
            for &(tri, c, id) in z.flaechen {
                if glas(id) != referenz {
                    continue;
                }
                let v = kreuz(minus(tri[1], tri[0]), minus(tri[2], tri[0]));
                if norm(v) < 1e-14 {
                    continue;
                }
                let n = einheit(v);
                let code = normalencode(n);
                let rgb = if z.direktfarbe {
                    c
                } else {
                    let hue = if sel(id) && !z.fachfarben {
                        [0, 160, 177]
                    } else {
                        c
                    };
                    let light = licht(n) as f64;
                    hue.map(|a| (a as f64 * light).round() as u8)
                };
                let mut poly = [V::default(); 4];
                let mut len = 0;
                clip(tri, k.schnitt, |v| {
                    poly[len] = at(v);
                    len += 1;
                });
                if len >= 3 {
                    if len == 3 {
                        poly[3] = poly[2];
                    }
                    img.face(poly, rgb, code, id);
                }
            }
            if !z.direktfarbe && !referenz {
                img.edges()
            }
            for &([mut a, mut b], c, id, width) in z.linien {
                if glas(id) != referenz {
                    continue;
                }
                let (x, y) = (abstand(a, k.schnitt), abstand(b, k.schnitt));
                if x < 0. && y < 0. {
                    continue;
                }
                if x < 0. {
                    a = plus(a, mal(minus(b, a), x / (x - y)))
                } else if y < 0. {
                    b = plus(a, mal(minus(b, a), x / (x - y)))
                }
                let selected = sel(id);
                let col = if selected && !z.fachfarben && !z.direktfarbe {
                    [0, 116, 132]
                } else {
                    c
                };
                img.linie(
                    at(a),
                    at(b),
                    col,
                    id,
                    width + if selected { 1. } else { 0. },
                );
            }
            for m in z.marken.iter().filter(|m| {
                m.symbol == "·" && glas(m.id) == referenz && abstand(m.p, k.schnitt) >= 0.
            }) {
                img.linie(at(m.p), at(m.p), m.farbe, m.id, 3.3);
            }
        }
        let texture = ctx.load_texture("KIONOV · 3D", img.image(), TextureOptions::LINEAR);
        Self {
            texture: Some(texture),
            ids: img.owner,
            tiefe: img.depth,
            cam,
            ss,
            blick: b,
            size,
            wahl: wahl.cloned(),
            glas: k.glas.cloned(),
        }
    }
    pub fn hit(&self, p: Vec2) -> u32 {
        if p.x < 0. || p.y < 0. || !p.is_finite() || p.y >= self.size[1] as f32 {
            return 0;
        }
        let x = (p.x * self.ss as f32) as usize;
        let y = (p.y * self.ss as f32) as usize;
        let w = self.size[0] * self.ss;
        if x >= w {
            return 0;
        }
        self.ids.get(y * w + x).copied().unwrap_or_default()
    }
}

impl Blick {
    pub fn einpassen(&mut self) {
        self.ziel = None;
        self.zoom = 1.;
        self.pan = egui::Vec2::ZERO;
    }
    /// Ziehen dreht, Mitte, rechts oder Umschalt verschieben. Das Rad
    /// vergrößert um den Zeiger. Rückgabe für die adaptive Kantenglättung.
    pub fn steuern(
        &mut self,
        ui: &egui::Ui,
        a: &egui::Response,
        mouse: Option<egui::Pos2>,
        einpassen: bool,
    ) -> f32 {
        use egui::PointerButton;
        let r = a.rect;
        if r.width() <= 0. || r.height() <= 0. {
            return 0.;
        }
        if a.dragged() {
            let d = a.drag_delta();
            if a.dragged_by(PointerButton::Middle)
                || a.dragged_by(PointerButton::Secondary)
                || ui.input(|i| i.modifiers.shift)
            {
                self.pan += d / r.size();
            } else {
                self.yaw += d.x * 0.009;
                self.pitch = (self.pitch + d.y * 0.009).clamp(-1.5707964, 1.5707964);
            }
        }
        if a.double_clicked() && einpassen {
            self.einpassen();
        }
        let scroll = if mouse.is_some() {
            ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta).y)
        } else {
            0.
        };
        if let Some(p) = mouse.filter(|_| scroll != 0.) {
            let zoom = (self.zoom * (scroll * 0.005).exp()).clamp(0.06, 80.);
            let v = (p - r.center()) / r.size();
            self.pan = v + (self.pan - v) * (zoom / self.zoom);
            self.zoom = zoom;
        }

        scroll
    }
}
