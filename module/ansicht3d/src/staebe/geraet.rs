//! Ein Kamerapuffer pro Viewer und unveränderliche Geometrie je Block und Detailstufe.
use super::*;
mod fern;
use crate::gpu::{geometriepuffer, Uniform};
use bytemuck::{Pod, Zeroable};
use eframe::{egui_wgpu as bridge, wgpu as w};
use std::sync::OnceLock;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instanz {
    a: [f32; 3],
    radius: f32,
    b: [f32; 3],
    id: u32,
    rgb: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Ecke {
    punkt: [f32; 3],
    licht: f32,
    id: u32,
    rgb: u32,
}
struct Daten {
    geometrie: w::Buffer,
    ringe: Option<w::Buffer>,
    // Grenzen im Instanz- bzw. Vertexpuffer. Leere Tabelle bei Geraden (1:1).
    grenzen: Vec<u32>,
}
struct Stapel {
    block: Arc<Block>,
    marken: Option<Arc<HashMap<u32, Rgb>>>,
    puffer: [OnceLock<Daten>; 2],
}
struct Kamera {
    daten: w::Buffer,
    bindung: w::BindGroup,
}
struct Programme {
    layout: w::BindGroupLayout,
    mantel: w::Buffer,
    pass: [w::RenderPipeline; 10],
    fern: OnceLock<Option<fern::Pipelines>>,
    count: u32,
}
impl Programme {
    fn neu(d: &w::Device, format: w::TextureFormat, count: u32) -> Self {
        let shader = d.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Stäbe"),
            source: w::ShaderSource::Wgsl(include_str!("staebe.wgsl").into()),
        });
        let layout = d.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("Stabkamera"),
            entries: &[w::BindGroupLayoutEntry {
                binding: 0,
                visibility: w::ShaderStages::VERTEX_FRAGMENT | w::ShaderStages::COMPUTE,
                ty: w::BindingType::Buffer {
                    ty: w::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pl = d.create_pipeline_layout(&w::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let attribute =
            w::vertex_attr_array![0=>Float32x3,1=>Float32,2=>Float32x3,3=>Uint32,4=>Uint32];
        let querschnitt = w::vertex_attr_array![5=>Float32x4];
        let ring = w::vertex_attr_array![6=>Float32x3,7=>Float32x3,8=>Float32x3,9=>Float32x3];
        let ecke = w::vertex_attr_array![0=>Float32x3,1=>Float32,3=>Uint32,4=>Uint32];
        let beton = [w::VertexBufferLayout {
            array_stride: std::mem::size_of::<Ecke>() as u64,
            step_mode: w::VertexStepMode::Vertex,
            attributes: &ecke,
        }];
        let layout_v = [
            w::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instanz>() as u64,
                step_mode: w::VertexStepMode::Instance,
                attributes: &attribute,
            },
            w::VertexBufferLayout {
                array_stride: 16,
                step_mode: w::VertexStepMode::Vertex,
                attributes: &querschnitt,
            },
            w::VertexBufferLayout {
                array_stride: 48,
                step_mode: w::VertexStepMode::Instance,
                attributes: &ring,
            },
        ];
        let pass = std::array::from_fn(|i| {
            let glas = i >= 8;
            let typ = if glas { 3 } else { i % 4 };
            d.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some("Bewehrung und Bauteile"),
                layout: Some(&pl),
                vertex: w::VertexState {
                    module: &shader,
                    entry_point: Some(["achse", "rund", "bogen", "beton"][typ]),
                    buffers: if typ == 3 {
                        &beton
                    } else {
                        &layout_v[..typ + 1]
                    },
                    compilation_options: Default::default(),
                },
                fragment: Some(w::FragmentState {
                    module: &shader,
                    entry_point: Some(if glas {
                        "glas"
                    } else if i >= 4 {
                        "schneiden"
                    } else {
                        "malen"
                    }),
                    targets: &[Some(w::ColorTargetState {
                        format,
                        blend: glas.then_some(w::BlendState::ALPHA_BLENDING),
                        write_mask: w::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: w::PrimitiveState {
                    topology: if typ == 0 {
                        w::PrimitiveTopology::TriangleStrip
                    } else {
                        w::PrimitiveTopology::TriangleList
                    },
                    ..Default::default()
                },
                depth_stencil: Some(w::DepthStencilState {
                    format: w::TextureFormat::Depth32Float,
                    depth_write_enabled: !glas,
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
        });
        Self {
            fern: OnceLock::new(),
            count,
            layout,
            mantel: geometriepuffer(d, "Einheitszylinder", raster::mantel(), false),
            pass,
        }
    }
}
#[derive(Default)]
pub(super) struct Cache {
    anzahl: Option<usize>,
    stapel: HashMap<u32, Arc<Stapel>>,
    fern: Option<fern::Satz>,
    kamera: Arc<OnceLock<Kamera>>,
}
struct Auftrag {
    uniform: Uniform,
    fern: Option<Arc<OnceLock<fern::Bild>>>,
    mitte: Punkt,
    format: w::TextureFormat,
    kamera: Arc<OnceLock<Kamera>>,
    sichtbar: Vec<(Arc<Stapel>, usize, usize, std::ops::Range<usize>)>,
}
impl Cache {
    pub(super) fn zeichnen(
        &mut self,
        maler: &egui::Painter,
        rect: egui::Rect,
        m: &Bestand,
        c: &Camera,
        size: [usize; 2],
        schnitt: Schnitt,
        wahl: Option<u32>,
        format: w::TextureFormat,
    ) -> usize {
        let mut uniform = Uniform::new(c, size, m.mass, format.is_srgb());
        uniform.keys = [
            wahl.unwrap_or(0),
            u32::from(m.kennfarben),
            0,
            u32::from(m.licht),
        ];
        uniform.lo = [-f32::MAX, -f32::MAX, -f32::MAX, 0.];
        uniform.hi = [f32::MAX; 4];
        if let Some(k) = m.kasten {
            uniform.lo[3] = 1.;
            for j in 0..3 {
                uniform.lo[j] = (k.min[j] - m.mitte[j]) as f32;
                uniform.hi[j] = (k.max[j] - m.mitte[j]) as f32;
            }
        }
        if let Some((j, x, rev)) = schnitt.filter(|(j, x, _)| *j < 3 && x.is_finite()) {
            uniform.lo[3] = 1.;
            let grenze = (x - m.mitte[j]) as f32;
            if rev {
                uniform.lo[j] = uniform.lo[j].max(grenze)
            } else {
                uniform.hi[j] = uniform.hi[j].min(grenze)
            }
        }
        // Der Tiefenvorlauf muss dasselbe Pixelraster wie egui treffen.
        // Bei angeschnittenen Viewports übernimmt der direkte Zeichenweg.
        let faktor = maler.ctx().pixels_per_point();
        let screen = maler.ctx().screen_rect().size();
        let vp = egui::epaint::ViewportInPixels::from_points(
            &rect,
            faktor,
            [screen.x, screen.y].map(|v| (v * faktor).round() as u32),
        );
        // Beim schrittweisen Laden nur die neuen Blöcke übertragen.
        // Der Sammelpuffer lohnt sich erst bei gleichbleibender Objektzahl.
        let stabil = self
            .anzahl
            .replace(m.anzahl())
            .is_none_or(|alt| alt == m.anzahl());
        let voll = stabil
            && !m.direkt
            && uniform.lo[3] == 0.
            && m.einzeln.is_none()
            && [vp.width_px as usize, vp.height_px as usize] == size;
        // Solange der komplette Rahmen ins Fenster passt und alle Bögen
        // schematisch bleiben, genügt bei Kamerabewegungen das neue Uniform.
        if let Some(s) = &self.fern {
            if voll
                && s.daten.get().is_some()
                && Arc::ptr_eq(&s.stand, &m.stand)
                && s.size == size
                && s.radius * c.scale < 0.5
                && s.fehler * f64::from(c.scale) < 0.5
                && m.rahmen.iter().all(|&e| {
                    let p = c.project(e);
                    p.0 >= 0. && p.1 >= 0. && p.0 <= size[0] as f32 && p.1 <= size[1] as f32
                })
            {
                uniform.keys[2] = s.beton;
                maler.add(bridge::Callback::new_paint_callback(
                    rect,
                    Auftrag {
                        uniform,
                        fern: Some(s.daten.clone()),
                        mitte: m.mitte,
                        format,
                        kamera: self.kamera.clone(),
                        sichtbar: Vec::new(),
                    },
                ));
                return s.anzahl;
            }
        }
        uniform.keys[2] = u32::from(m.mit_flaechen());
        // Identität des unveränderlichen Blocks statt Vergleich aller Stäbe.
        // Ein entfernter oder ersetzter Block gibt seinen Puffer wieder frei.
        self.stapel.retain(|nr, s| {
            m.bloecke.get(nr).is_some_and(|b| {
                Arc::ptr_eq(&s.block, b)
                    && match (&s.marken, m.marken.get(nr)) {
                        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                        (None, None) => true,
                        _ => false,
                    }
            })
        });
        let mut n = 0;
        let mut sichtbar: Vec<_> = m
            .kandidaten(c, [0.; 2], size.map(|v| v as f32), schnitt)
            .filter(|b| !m.kennfarben || !m.transparent(b))
            .map(|b| {
                let bereich = m.bereich(b);
                n += bereich.len();
                let s = self.stapel.entry(b.nummer).or_insert_with(|| {
                    Arc::new(Stapel {
                        block: b.clone(),
                        marken: m.marken.get(&b.nummer).cloned(),
                        puffer: Default::default(),
                    })
                });
                let typ = match &b.inhalt {
                    Inhalt::Flaechen(_) if m.transparent(b) => 4,
                    Inhalt::Flaechen(_) => 3,
                    _ if b.fern(c) => 0,
                    Inhalt::Gerade(_) => 1,
                    Inhalt::Gebogen(_, _) => 2,
                };
                (s.clone(), typ, usize::from(b.grob(c)), bereich)
            })
            .collect();
        // Erst deckende Geometrie, dann durchsichtige Flächen ohne Tiefenschreibzugriff.
        if !m.glas.is_empty() {
            sichtbar.sort_by_key(|s| s.1 == 4)
        }
        // Nur vollständige Ansichten mit schematischen Stäben. Eine Änderung
        // der sichtbaren Teilmenge darf keinen alten Sammelpuffer verwenden.
        let geeignet = voll
            && n >= 500_000
            && sichtbar
                .iter()
                .filter(|(_, typ, ..)| *typ == 0)
                .map(|(.., bereich)| bereich.len())
                .sum::<usize>()
                >= 500_000
            && sichtbar.len() == m.bloecke.len() - m.ausgeblendet.len()
            && sichtbar.iter().all(|(s, typ, grob, _)| {
                *typ == 3
                    || (*typ == 0 && (*grob == 1 || matches!(s.block.inhalt, Inhalt::Gerade(_))))
            });
        if self
            .fern
            .as_ref()
            .is_some_and(|s| !Arc::ptr_eq(&s.stand, &m.stand) || s.size != size)
        {
            self.fern = None
        }
        let fern = geeignet.then(|| {
            self.fern
                .get_or_insert_with(|| fern::Satz {
                    stand: m.stand.clone(),
                    size,
                    anzahl: n,
                    beton: uniform.keys[2],
                    radius: sichtbar
                        .iter()
                        .map(|(s, ..)| s.block.radius)
                        .fold(0., f32::max),
                    fehler: sichtbar
                        .iter()
                        .map(|(s, ..)| match &s.block.inhalt {
                            Inhalt::Gebogen(_, f) => *f,
                            _ => 0.,
                        })
                        .fold(0., f64::max),
                    daten: Default::default(),
                })
                .daten
                .clone()
        });
        maler.add(bridge::Callback::new_paint_callback(
            rect,
            Auftrag {
                uniform,
                fern,
                mitte: m.mitte,
                format,
                kamera: self.kamera.clone(),
                sichtbar,
            },
        ));
        n
    }
}
impl bridge::CallbackTrait for Auftrag {
    fn prepare(
        &self,
        d: &w::Device,
        queue: &w::Queue,
        _: &bridge::ScreenDescriptor,
        encoder: &mut w::CommandEncoder,
        r: &mut bridge::CallbackResources,
    ) -> Vec<w::CommandBuffer> {
        if r.get::<Programme>().is_none() {
            let count = r.get::<crate::gpu::Proben>().map_or(1, |p| p.0);
            r.insert(Programme::neu(d, self.format, count));
        }
        let p = r.get::<Programme>().unwrap();
        let k = self.kamera.get_or_init(|| {
            let daten = d.create_buffer(&w::BufferDescriptor {
                label: Some("Stabkamera"),
                size: std::mem::size_of::<Uniform>() as u64,
                usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bindung = d.create_bind_group(&w::BindGroupDescriptor {
                label: None,
                layout: &p.layout,
                entries: &[w::BindGroupEntry {
                    binding: 0,
                    resource: daten.as_entire_binding(),
                }],
            });
            Kamera { daten, bindung }
        });
        queue.write_buffer(&k.daten, 0, bytemuck::bytes_of(&self.uniform));
        if let Some((f, pipeline)) = self.fern.as_ref().and_then(|f| {
            let pipeline = p
                .fern
                .get_or_init(|| fern::Pipelines::neu(d, &p.layout, self.format, p.count));
            pipeline.as_ref().map(|pipeline| (f, pipeline))
        }) {
            let bild = f.get_or_init(|| fern::Bild::neu(d, pipeline, self));
            bild.vorbereiten(encoder, pipeline, k);
            return Vec::new();
        }
        for (s, _, grob, _) in &self.sichtbar {
            s.puffer[*grob].get_or_init(|| {
                Daten::laden(d, &s.block, self.mitte, *grob == 1, s.marken.as_deref())
            });
        }
        Vec::new()
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut w::RenderPass<'static>,
        r: &bridge::CallbackResources,
    ) {
        let p = r.get::<Programme>().unwrap();
        pass.set_bind_group(0, &self.kamera.get().unwrap().bindung, &[]);
        if let Some(bild) = self.fern.as_ref().and_then(|f| f.get()) {
            bild.zeichnen(pass, p.fern.get().unwrap().as_ref().unwrap(), &p.pass[3]);
            return;
        }
        let mut aktiv = None;
        for (s, typ, grob, bereich) in &self.sichtbar {
            if aktiv != Some(*typ) {
                let clip = usize::from(self.uniform.lo[3] > 0.);
                let i = if *typ == 4 { 8 + clip } else { *typ + 4 * clip };
                pass.set_pipeline(&p.pass[i]);
                if matches!(*typ, 1 | 2) {
                    pass.set_vertex_buffer(1, p.mantel.slice(..))
                }
                aktiv = Some(*typ);
            }
            let daten = s.puffer[*grob].get().unwrap();
            pass.set_vertex_buffer(0, daten.geometrie.slice(..));
            let grenze = |i: usize| daten.grenzen.get(i).copied().unwrap_or(i as u32);
            let teile = grenze(bereich.start)..grenze(bereich.end);
            if *typ >= 3 {
                pass.draw(teile, 0..1);
            } else {
                if *typ == 2 {
                    pass.set_vertex_buffer(2, daten.ringe.as_ref().unwrap().slice(..))
                }
                pass.draw(
                    0..if *typ == 0 {
                        4
                    } else {
                        raster::mantel().len() as u32
                    },
                    teile,
                );
            }
        }
    }
}

fn beton_ecken(o: &Bauteil, mitte: Punkt, ecken: &mut Vec<Ecke>) {
    for &(punkte, [r, g, b]) in &o.dreiecke {
        let licht = block::helligkeit(punkte);
        ecken.extend(punkte.map(|q| {
            let V(x, y, z) = welt(q, mitte);
            Ecke {
                punkt: [x, y, z],
                licht,
                id: o.id,
                rgb: u32::from_le_bytes([r, g, b, 255]),
            }
        }));
    }
}
impl Daten {
    fn laden(
        d: &w::Device,
        b: &Block,
        mitte: Punkt,
        grob: bool,
        marken: Option<&HashMap<u32, Rgb>>,
    ) -> Self {
        let lokal = |q| {
            let V(x, y, z) = welt(q, mitte);
            [x, y, z]
        };
        let rgb = |[r, g, b]: Rgb, flags| u32::from_le_bytes([r, g, b, flags]);
        let mut grenzen = Vec::new();
        if let Inhalt::Flaechen(obj) = &b.inhalt {
            let mut ecken = Vec::new();
            grenzen.push(0);
            for o in obj {
                beton_ecken(o, mitte, &mut ecken);
                grenzen.push(ecken.len() as u32);
            }
            return Self {
                geometrie: geometriepuffer(d, "Bauteilflächen", &ecken, false),
                ringe: None,
                grenzen,
            };
        }
        let mut ringe = Vec::new();
        let instanz = |t: &Stab, flags| Instanz {
            a: lokal(t.achse[0]),
            b: lokal(t.achse[1]),
            radius: t.radius,
            id: t.id,
            rgb: rgb(
                marken
                    .and_then(|m| m.get(&t.id))
                    .copied()
                    .unwrap_or(t.farbe),
                flags,
            ),
        };
        let mut daten = Vec::with_capacity(b.len());
        match &b.inhalt {
            Inhalt::Gerade(st) => daten.extend(st.iter().map(|t| instanz(t, 255))),
            Inhalt::Gebogen(st, _) => {
                grenzen.push(0);
                for k in st {
                    k.teile(grob, |s, basis| {
                        let flags = if let Some(r) = basis {
                            ringe.push(r.basis);
                            u8::from(r.anfang) + 2 * u8::from(r.ende)
                        } else {
                            0
                        };
                        daten.push(instanz(&s, flags))
                    });
                    grenzen.push(daten.len() as u32);
                }
            }
            Inhalt::Flaechen(_) => unreachable!(),
        }
        Self {
            geometrie: geometriepuffer(d, "Stabblock", &daten, false),
            ringe: (!ringe.is_empty()).then(|| geometriepuffer(d, "Biegeringe", &ringe, false)),
            grenzen,
        }
    }
}
