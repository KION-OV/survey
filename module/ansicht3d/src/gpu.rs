//! Nativer Renderpass aus KIONOV.plan e37726a, Plan-Rust/src/raum/gpu.rs.
//! SPDX-License-Identifier: AGPL-3.0-only
//! Der Renderpass zeichnet freie Dreiecke und Linien im selben Tiefenpuffer.
//! Die Geometrie liegt bis zum Szenenwechsel auf dem Gerät.
use super::{treffer::Index, welt, Camera, Szene, V};
use bytemuck::{Pod, Zeroable};
use eframe::{egui, egui_wgpu as bridge, wgpu as w};
use std::sync::{Arc, Mutex, OnceLock};
use w::util::DeviceExt;
#[derive(Clone)]
/// WGPU-Konfiguration des aktuellen eframe-Kontexts.
pub struct Config {
    /// Farbformat der Zielfläche.
    pub format: w::TextureFormat,
    /// Gerätegrenze pro Puffer in Bytes.
    pub max_bytes: u64,
    /// Der Adapter meldet den Gerätetyp CPU.
    pub software: bool,
    /// Lokale Adapter- und Backendbezeichnung für Diagnosen.
    pub name: String,
}
pub(crate) struct Proben(pub u32);
fn id() -> egui::Id {
    egui::Id::new("KIONOV/ansicht3d/wgpu/1")
}
/// Im eframe-Konstruktor aufrufen. Hinterlegt die Konfiguration, falls ein WGPU-Gerät vorhanden ist.
pub fn gpu_init(cc: &eframe::CreationContext<'_>) {
    if let Some(state) = &cc.wgpu_render_state {
        let config = Config {
            format: state.target_format,
            name: format!(
                "{} · {:?}",
                state.adapter.get_info().name,
                state.adapter.get_info().backend
            ),
            max_bytes: state.device.limits().max_buffer_size,
            software: state.adapter.get_info().device_type == w::DeviceType::Cpu,
        };
        if std::env::var_os("KIONOV_3D_DIAGNOSE").is_some() {
            eprintln!(
                "KIONOV 3D · WGPU · {} · Software={}",
                config.name, config.software
            );
        }
        cc.egui_ctx.data_mut(|d| d.insert_temp(id(), config));
    } else if std::env::var_os("KIONOV_3D_DIAGNOSE").is_some() {
        eprintln!("KIONOV 3D · CPU");
    }
}
/// Liest die von [`gpu_init`] registrierte Konfiguration.
pub fn config(c: &egui::Context) -> Option<Config> {
    c.data(|d| d.get_temp(id()))
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
/// Speicherlayout des View-Blocks im WGSL-Shader. Alle Orte sind relativ zur Szenenmitte.
pub struct Uniform {
    /// Affine Zeile für horizontale Clipkoordinaten.
    pub right: [f32; 4],
    /// Vertikale Clipkoordinate mit umgekehrter Bildschirm-Y-Achse.
    pub up: [f32; 4],
    /// Bildet lokale Tiefe auf WGPU-Tiefe ab. Kleinere Werte liegen vorn.
    pub depth: [f32; 4],
    /// Clipbreite und -höhe pro Pixel, Maßstab und sRGB-Schalter.
    pub pixels: [f32; 4],
    /// Lokale Untergrenzen in Metern. Die vierte Komponente aktiviert den Schnitt.
    pub lo: [f32; 4],
    /// Lokale Obergrenzen in Metern.
    pub hi: [f32; 4],
    /// Gruppennummer der Auswahl, Direktfarbe, Fachfarben und transparente Gruppe. Für den Viewer alle vier setzen.
    pub keys: [u32; 4],
}
impl Uniform {
    /// Erzeugt die Orthoprojektion mit Tiefenspanne aus dem Szenenradius in Metern.
    pub fn new(c: &Camera, [w, h]: [usize; 2], radius: f32, srgb: bool) -> Self {
        let (w, h) = (w.max(1) as f32, h.max(1) as f32);
        let row = |a: V, k: f32, d: f32| [a.0 * k, a.1 * k, a.2 * k, d];
        Self {
            right: row(c.right, 2. * c.scale / w, 2. * c.ox / w - 1.),
            up: row(c.down, -2. * c.scale / h, 1. - 2. * c.oy / h),
            depth: row(c.eye, -0.48 / radius.max(1.), 0.5),
            pixels: [2. / w, 2. / h, c.scale, if srgb { 1. } else { 0. }],
            lo: [0.; 4],
            hi: [0.; 4],
            keys: [0, 0, 0, 3],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// Austauschbare Schnitt- und Farbparameter für [`Uniform::with`].
pub struct Visual {
    /// Untere Schnittgrenzen wie bei [`Uniform::lo`].
    pub lo: [f32; 4],
    /// Obere Schnittgrenzen wie bei [`Uniform::hi`].
    pub hi: [f32; 4],
    /// Darstellungsparameter wie bei [`Uniform::keys`].
    pub keys: [u32; 4],
}
impl Default for Visual {
    fn default() -> Self {
        Self {
            lo: [0.; 4],
            hi: [0.; 4],
            keys: [0, 0, 0, 3],
        }
    }
}
impl Uniform {
    /// Ersetzt Schnitt und Darstellungsschlüssel.
    pub fn with(mut self, mode: Visual) -> Self {
        self.lo = mode.lo;
        self.hi = mode.hi;
        self.keys = mode.keys;
        self
    }
    /// Zentriert einen Einzelpixelpass auf normierten Bildkoordinaten von links oben.
    pub fn point(mut self, normalized: [f32; 2]) -> Self {
        for (row, size, x) in [
            (&mut self.right, self.pixels[0], 2. * normalized[0] - 1.),
            (&mut self.up, self.pixels[1], 1. - 2. * normalized[1]),
        ] {
            row[3] -= x;
            for v in row.iter_mut() {
                *v *= 2. / size
            }
        }
        self.pixels[0] = 2.;
        self.pixels[1] = 2.;
        self
    }
}
/// Einmaliger Upload. Änderbare CAD-Geometrie braucht zusätzlich COPY_DST.
pub fn geometriepuffer<T: Pod>(
    d: &w::Device,
    label: &str,
    data: &[T],
    aenderbar: bool,
) -> w::Buffer {
    let mut usage = w::BufferUsages::VERTEX;
    if aenderbar {
        usage |= w::BufferUsages::COPY_DST;
    }
    d.create_buffer_init(&w::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(data),
        usage,
    })
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Item {
    a: [f32; 3],
    b: [f32; 3],
    c: [f32; 3],
    rgb: u32,
    group_id: u32,
    breite_oder_licht: f32,
}
struct Batch {
    data: w::Buffer,
    count: u32,
    line: bool,
}
struct Buffers {
    camera: w::Buffer,
    group: w::BindGroup,
    batches: Vec<Batch>,
}
struct Pipelines {
    layout: w::BindGroupLayout,
    face: w::RenderPipeline,
    line: w::RenderPipeline,
    glas: w::RenderPipeline,
    rand: w::RenderPipeline,
}
/// Gerätegeometrie einer Zeichenfläche. Der erste Zeichenvorgang lädt die Daten hoch.
pub struct Model {
    config: Config,
    pending: Mutex<Option<[Vec<Item>; 2]>>,
    buffers: OnceLock<Buffers>,
    groups: std::collections::HashMap<String, u32>,
    /// CPU-Index derselben Szene für Auswahl und Messung ohne GPU-Rücklesung.
    pub index: Index,
}
impl Model {
    /// Prüft das interne Limit von 320 MiB Instanzdaten. Freier Gerätespeicher ist damit nicht garantiert.
    pub fn moeglich(z: &Szene) -> bool {
        let n = z
            .flaechen
            .len()
            .saturating_add(z.linien.len())
            .saturating_add(z.marken.len());
        n < (320 << 20) / std::mem::size_of::<Item>()
    }
    /// Bereitet Instanzdaten und Index vor. Vorher [`Self::moeglich`] prüfen.
    pub fn new(config: Config, z: &Szene) -> Arc<Self> {
        let mut groups = std::collections::HashMap::new();
        let mut ids = Vec::with_capacity(z.obj.anzahl() + 1);
        ids.push(0);
        for i in 1..=z.obj.anzahl() {
            let id = z.obj.gruppe_fuer(i as u32).unwrap_or_default();
            let g = if id.is_empty() {
                0
            } else {
                *groups.entry(id.to_owned()).or_insert(ids.len() as u32)
            };
            ids.push(g);
        }
        let p = |v| {
            let V(x, y, z) = welt(v, z.mitte);
            [x, y, z]
        };
        let group = |id: u32| ids.get(id as usize).copied().unwrap_or_default();
        let rgb = |[r, g, b]: [u8; 3]| u32::from_le_bytes([r, g, b, 255]);
        let face = z
            .flaechen
            .iter()
            .filter_map(|&([a, b, c], f, i)| {
                let v = super::kreuz(super::minus(b, a), super::minus(c, a));
                let l = super::norm(v);
                if l < 1e-14 {
                    return None;
                }
                Some(Item {
                    a: p(a),
                    b: p(b),
                    c: p(c),
                    rgb: rgb(f),
                    group_id: group(i),
                    breite_oder_licht: super::bild::licht(super::mal(v, 1. / l)),
                })
            })
            .collect();
        let line = z
            .linien
            .iter()
            .map(|&([a, b], f, i, w)| Item {
                a: p(a),
                b: p(b),
                c: [0.; 3],
                rgb: rgb(f),
                group_id: group(i),
                breite_oder_licht: w,
            })
            .chain(z.marken.iter().filter(|m| m.symbol == "·").map(|m| Item {
                a: p(m.p),
                b: p(m.p),
                c: [0.; 3],
                rgb: rgb(m.farbe),
                group_id: group(m.id),
                breite_oder_licht: 3.3,
            }))
            .collect();
        Arc::new(Self {
            config,
            pending: Mutex::new(Some([face, line])),
            buffers: OnceLock::new(),
            groups,
            index: Index::neu(z),
        })
    }
    /// Plant den Renderpass im egui-Rechteck ein. Bild und Szene müssen zum hochgeladenen Modell gehören.
    pub fn paint(
        self: &Arc<Self>,
        p: &egui::Painter,
        r: egui::Rect,
        b: &super::bild::Bild,
        z: &Szene,
        schnitt: Option<(usize, f64, bool)>,
    ) {
        let mut u = Uniform::new(&b.cam, b.size, z.mass as f32, self.config.format.is_srgb());
        u.keys = [0; 4];
        u.keys[0] = b
            .wahl
            .as_ref()
            .and_then(|id| self.groups.get(id))
            .copied()
            .unwrap_or(0);
        u.keys[3] = b
            .glas
            .as_ref()
            .and_then(|id| self.groups.get(id))
            .copied()
            .unwrap_or(0);
        u.keys[1] = u32::from(z.direktfarbe);
        u.keys[2] = u32::from(z.fachfarben);
        if let Some((j, h, rev)) = schnitt.filter(|(axis, z, _)| *axis < 3 && z.is_finite()) {
            u.lo = [-f32::MAX, -f32::MAX, -f32::MAX, 1.];
            u.hi = [f32::MAX; 4];
            let t = (h - z.mitte[j]) as f32;
            if rev {
                u.lo[j] = t
            } else {
                u.hi[j] = t
            }
        }
        p.add(bridge::Callback::new_paint_callback(
            r,
            Draw {
                model: self.clone(),
                uniform: u,
            },
        ));
    }
}
impl Buffers {
    fn new(d: &w::Device, p: &Pipelines, m: &Model, data: [Vec<Item>; 2]) -> Self {
        let camera = d.create_buffer(&w::BufferDescriptor {
            label: Some("KIONOV 3D · Kamera"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = d.create_bind_group(&w::BindGroupDescriptor {
            label: Some("KIONOV 3D · Ansicht"),
            layout: &p.layout,
            entries: &[w::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        let mut batches = vec![];
        let limit =
            (m.config.max_bytes.min(64 << 20) as usize / std::mem::size_of::<Item>()).max(1);
        for (i, items) in data.into_iter().enumerate() {
            for c in items.chunks(limit) {
                let buffer = geometriepuffer(d, "KIONOV 3D · Geometrie", c, false);
                batches.push(Batch {
                    data: buffer,
                    count: c.len() as u32,
                    line: i == 1,
                });
            }
        }
        Self {
            camera,
            group,
            batches,
        }
    }
}
impl Pipelines {
    fn new(d: &w::Device, format: w::TextureFormat, count: u32) -> Self {
        let shader = d.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("KIONOV 3D · Modell"),
            source: w::ShaderSource::Wgsl(include_str!("ansicht.wgsl").into()),
        });
        let layout = d.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("KIONOV · Kamera"),
            entries: &[w::BindGroupLayoutEntry {
                binding: 0,
                visibility: w::ShaderStages::VERTEX_FRAGMENT,
                ty: w::BindingType::Buffer {
                    ty: w::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pl = d.create_pipeline_layout(&w::PipelineLayoutDescriptor {
            label: Some("KIONOV · 3D"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = |vertex: &str,
                        fragment: &str,
                        buf: &[w::VertexBufferLayout<'_>],
                        cull: bool,
                        blend: bool,
                        format: w::TextureFormat| {
            d.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(&pl),
                vertex: w::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    buffers: buf,
                    compilation_options: Default::default(),
                },
                fragment: Some(w::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    targets: &[Some(w::ColorTargetState {
                        format,
                        blend: blend.then_some(w::BlendState::ALPHA_BLENDING),
                        write_mask: w::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: w::PrimitiveState {
                    front_face: w::FrontFace::Cw,
                    cull_mode: cull.then_some(w::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(w::DepthStencilState {
                    format: w::TextureFormat::Depth32Float,
                    depth_write_enabled: fragment != "reference",
                    depth_compare: w::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: w::MultisampleState {
                    count,
                    ..Default::default()
                },
                multiview: None,
                cache: None,
            })
        };

        let attributes = w::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Uint32,4=>Uint32,5=>Float32];
        let buffers = [w::VertexBufferLayout {
            array_stride: std::mem::size_of::<Item>() as u64,
            step_mode: w::VertexStepMode::Instance,
            attributes: &attributes,
        }];
        let face = pipeline("face", "paint", &buffers, false, false, format);
        let line = pipeline("line", "paint", &buffers, false, true, format);
        let glas = pipeline("face", "reference", &buffers, false, true, format);
        let rand = pipeline("line", "reference", &buffers, false, true, format);
        Self {
            face,
            line,
            glas,
            rand,
            layout,
        }
    }
}
struct Draw {
    model: Arc<Model>,
    uniform: Uniform,
}
impl bridge::CallbackTrait for Draw {
    fn prepare(
        &self,
        device: &w::Device,
        queue: &w::Queue,
        _: &bridge::ScreenDescriptor,
        _: &mut w::CommandEncoder,
        r: &mut bridge::CallbackResources,
    ) -> Vec<w::CommandBuffer> {
        if r.get::<Pipelines>().is_none() {
            let count = r.get::<Proben>().map_or(1, |p| p.0);
            r.insert(Pipelines::new(device, self.model.config.format, count));
        }
        let p = r.get::<Pipelines>().unwrap();
        let gpu = self.model.buffers.get_or_init(|| {
            let data = self.model.pending.lock().unwrap().take().unwrap();

            Buffers::new(device, p, &self.model, data)
        });
        queue.write_buffer(&gpu.camera, 0, bytemuck::bytes_of(&self.uniform));
        Vec::new()
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut w::RenderPass<'static>,
        r: &bridge::CallbackResources,
    ) {
        let (Some(p), Some(g)) = (r.get::<Pipelines>(), self.model.buffers.get()) else {
            return;
        };
        pass.set_bind_group(0, &g.group, &[]);
        for transparent in [false, true] {
            if transparent && self.uniform.keys[3] == 0 {
                break;
            }
            for batch in &g.batches {
                pass.set_pipeline(match (batch.line, transparent) {
                    (false, false) => &p.face,
                    (true, false) => &p.line,
                    (false, true) => &p.glas,
                    (true, true) => &p.rand,
                });
                pass.set_vertex_buffer(0, batch.data.slice(..));
                pass.draw(0..if batch.line { 6 } else { 3 }, 0..batch.count);
            }
        }
    }
}
