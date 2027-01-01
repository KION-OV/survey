//! Konservative Verdeckung für Achsbilder mit und ohne Beton. Alle Daten bleiben auf
//! dem Gerät. Die CPU liest weder Z-Puffer noch Zeichenzähler zurück.
//! SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use w::util::DeviceExt;
const GRUPPE: usize = 16;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Strecke {
    a: [f32; 3],
    id: u32,
    b: [f32; 3],
    rgb: u32,
}
pub(super) struct Satz {
    pub stand: Arc<()>,
    pub size: [usize; 2],
    pub anzahl: usize,
    pub beton: u32,
    pub radius: f32,
    pub fehler: f64,
    pub daten: Arc<OnceLock<Bild>>,
}
pub(super) struct Pipelines {
    probe: w::RenderPipeline,
    beton: w::RenderPipeline,
    zeichnen: w::RenderPipeline,
    reduzieren: w::ComputePipeline,
    test: w::ComputePipeline,
    ordnen: w::ComputePipeline,
    lese: w::BindGroupLayout,
    schreibe: w::BindGroupLayout,
    count: u32,
}
struct Seite {
    lesen: w::BindGroup,
    schreiben: w::BindGroup,
    befehl: w::Buffer,
    gruppen: u32,
    proben: u32,
}
pub(super) struct Bild {
    tiefe: w::TextureView,
    reduzieren: w::BindGroup,
    seiten: Vec<Seite>,
    // Einfügeposition der Bauteile zwischen den Seiten für stabile Tiefengleichstände.
    beton: Vec<(usize, w::Buffer)>,
    size: [u32; 2],
}
fn layout(d: &w::Device, stufe: w::ShaderStages, eintraege: &[(u32, bool)]) -> w::BindGroupLayout {
    d.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
        label: Some("Verdeckung"),
        entries: &eintraege
            .iter()
            .map(|&(binding, read_only)| w::BindGroupLayoutEntry {
                binding,
                visibility: stufe,
                ty: w::BindingType::Buffer {
                    ty: w::BufferBindingType::Storage { read_only },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect::<Vec<_>>(),
    })
}
fn bindung(
    d: &w::Device,
    layout: &w::BindGroupLayout,
    puffer: &[(u32, &w::Buffer)],
) -> w::BindGroup {
    d.create_bind_group(&w::BindGroupDescriptor {
        label: None,
        layout,
        entries: &puffer
            .iter()
            .map(|&(binding, b)| w::BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            })
            .collect::<Vec<_>>(),
    })
}
impl Pipelines {
    pub fn neu(
        d: &w::Device,
        kamera: &w::BindGroupLayout,
        format: w::TextureFormat,
        count: u32,
    ) -> Option<Self> {
        let limits = d.limits();
        if limits.max_storage_buffers_per_shader_stage < 4
            || limits.max_compute_invocations_per_workgroup < 64
            // Eine Seite und das Tiefenmaximum bei 4096² brauchen je bis zu 64 MiB.
            || limits.max_storage_buffer_binding_size < 64 * 1024 * 1024
            || limits.max_buffer_size < 64 * 1024 * 1024
            || limits.max_compute_workgroups_per_dimension < 2048
            || limits.max_compute_workgroup_storage_size < 512
            || limits.max_compute_workgroup_size_x < 64
            || limits.max_compute_workgroup_size_y < 8
            || !matches!(count, 1 | 4)
        {
            return None;
        }
        let lese = layout(
            d,
            w::ShaderStages::VERTEX,
            &[(0, true), (1, true), (6, true)],
        );
        let schreibe = layout(
            d,
            w::ShaderStages::COMPUTE,
            &[(2, true), (3, true), (4, false), (5, false)],
        );
        let shader = d.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Stabgruppen"),
            source: w::ShaderSource::Wgsl(
                format!(
                    "{}\nconst N={GRUPPE}u;\n{}",
                    include_str!("../staebe.wgsl"),
                    include_str!("fern.wgsl")
                )
                .into(),
            ),
        });
        let pl = |b: &w::BindGroupLayout| {
            d.create_pipeline_layout(&w::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[kamera, b],
                push_constant_ranges: &[],
            })
        };
        let ziele = [Some(w::ColorTargetState {
            format,
            blend: None,
            write_mask: w::ColorWrites::ALL,
        })];
        let ecken = w::vertex_attr_array![0=>Float32x3,1=>Float32,3=>Uint32,4=>Uint32];
        let bauteile = [w::VertexBufferLayout {
            array_stride: std::mem::size_of::<Ecke>() as u64,
            step_mode: w::VertexStepMode::Vertex,
            attributes: &ecken,
        }];
        let flaeche = d.create_pipeline_layout(&w::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[kamera],
            push_constant_ranges: &[],
        });
        let achse = pl(&lese);
        let render = |name: &str| {
            let beton = name == "beton";
            d.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some("Stabgruppen"),
                layout: Some(if beton { &flaeche } else { &achse }),
                vertex: w::VertexState {
                    module: &shader,
                    entry_point: Some(name),
                    buffers: if beton { &bauteile } else { &[] },
                    compilation_options: Default::default(),
                },
                fragment: if name != "sichtbar" {
                    None
                } else {
                    Some(w::FragmentState {
                        module: &shader,
                        entry_point: Some("malen"),
                        targets: &ziele,
                        compilation_options: Default::default(),
                    })
                },
                primitive: w::PrimitiveState {
                    topology: if beton {
                        w::PrimitiveTopology::TriangleList
                    } else {
                        w::PrimitiveTopology::TriangleStrip
                    },
                    ..Default::default()
                },
                depth_stencil: Some(w::DepthStencilState {
                    format: w::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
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
        let probe = render("probe");
        let beton = render("beton");
        let zeichnen = render("sichtbar");
        let compute = |name| {
            d.create_compute_pipeline(&w::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&pl(&schreibe)),
                module: &shader,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        // Größte Tiefe aller Proben eines Pixels. Ein einziges
        // unbelegtes Subpixel (Tiefe 1) verhindert das Verwerfen.
        let quelle = if count == 1 {
            "texture_depth_2d"
        } else {
            "texture_depth_multisampled_2d"
        };
        let reduzieren = d.create_compute_pipeline(&w::ComputePipelineDescriptor {
            label: Some("Tiefenmaximum"),
            layout: None,
            module: &d.create_shader_module(w::ShaderModuleDescriptor {
                label: None,
                source: w::ShaderSource::Wgsl(
                    format!(
                        r#"
@group(0) @binding(0) var z:{quelle};
@group(0) @binding(1) var<storage,read_write> grob:array<f32>;
@compute @workgroup_size(8,8)
fn maximum(@builtin(global_invocation_id) id:vec3u){{
    let size=textureDimensions(z);
    let p=id.xy;
    if any(p>=size){{return;}}
    var m=0.;
    for(var i=0;i<{count};i++){{
        m=max(m,textureLoad(z,p,i));
    }}
    grob[id.y*size.x+id.x]=m;
}}"#
                    )
                    .into(),
                ),
            }),
            entry_point: Some("maximum"),
            compilation_options: Default::default(),
            cache: None,
        });
        Some(Self {
            probe,
            beton,
            zeichnen,
            reduzieren,
            test: compute("pruefe"),
            ordnen: compute("ordnen"),
            lese,
            schreibe,
            count,
        })
    }
}
impl Bild {
    pub fn neu(d: &w::Device, p: &Pipelines, a: &Auftrag) -> Self {
        let size = [a.uniform.pixels[0], a.uniform.pixels[1]].map(|x| (2. / x).round() as u32);
        let tiefe = d
            .create_texture(&w::TextureDescriptor {
                label: Some("Achsproben"),
                size: w::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: p.count,
                dimension: w::TextureDimension::D2,
                format: w::TextureFormat::Depth32Float,
                usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let grob = d.create_buffer(&w::BufferDescriptor {
            label: Some("Tiefenmaximum"),
            size: u64::from(size[0] * size[1] * 4),
            usage: w::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let reduzieren = d.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &p.reduzieren.get_bind_group_layout(0),
            entries: &[
                w::BindGroupEntry {
                    binding: 0,
                    resource: w::BindingResource::TextureView(&tiefe),
                },
                w::BindGroupEntry {
                    binding: 1,
                    resource: grob.as_entire_binding(),
                },
            ],
        });
        let mut seiten = Vec::new();
        let mut beton = Vec::new();
        let mut radien = Vec::new();
        // Aufeinanderfolgende Betonblöcke gemeinsam zeichnen. An einer
        // Stabseite oder vor Überschreiten der Puffergröße endet die Folge.
        let mut ecken = Vec::new();
        let mut abschliessen = |ecken: &mut Vec<Ecke>, nr: usize| {
            if !ecken.is_empty() {
                beton.push((nr, geometriepuffer(d, "Betonfolge", ecken, false)));
                ecken.clear();
            }
        };
        // Eine Seite enthält nur ganze Gruppen, außer am Modellende.
        let limit = 2_097_152 / GRUPPE * GRUPPE;
        let mut liste = Vec::with_capacity(if a.uniform.keys[2] == 0 { limit } else { 65536 });
        let lokal = |q| {
            let V(x, y, z) = welt(q, a.mitte);
            [x, y, z]
        };
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for (s, ..) in &a.sichtbar {
            let lo = lokal(s.block.min);
            let hi = lokal(s.block.max);
            for j in 0..3 {
                min[j] = min[j].min(lo[j]);
                max[j] = max[j].max(hi[j]);
            }
        }
        let rahmen = [min, max];
        for (s, _, g, _) in &a.sichtbar {
            if let Inhalt::Flaechen(teile) = &s.block.inhalt {
                if !liste.is_empty() {
                    seiten.push(Seite::neu(d, p, &grob, &liste, &radien, rahmen));
                    liste.clear();
                    radien.clear();
                }
                for o in teile {
                    if ecken.len() + 3 * o.dreiecke.len() > 1_048_576 {
                        abschliessen(&mut ecken, seiten.len());
                    }
                    beton_ecken(o, a.mitte, &mut ecken);
                }
                continue;
            }
            abschliessen(&mut ecken, seiten.len());
            let mut add = |t: &Stab| {
                if a.uniform.keys[2] != 0 {
                    radien.push(t.radius);
                }
                let [rot, gruen, blau] = s
                    .marken
                    .as_ref()
                    .and_then(|m| m.get(&t.id))
                    .copied()
                    .unwrap_or(t.farbe);
                liste.push(Strecke {
                    a: lokal(t.achse[0]),
                    id: t.id,
                    b: lokal(t.achse[1]),
                    rgb: u32::from_le_bytes([rot, gruen, blau, 255]),
                });
                if liste.len() == limit {
                    seiten.push(Seite::neu(d, p, &grob, &liste, &radien, rahmen));
                    radien.clear();
                    liste.clear()
                }
            };
            match &s.block.inhalt {
                Inhalt::Gerade(st) => st.iter().for_each(add),
                Inhalt::Gebogen(st, _) => {
                    for k in st {
                        k.teile(*g == 1, |t, _| add(&t))
                    }
                }
                _ => unreachable!(),
            }
        }
        if !liste.is_empty() {
            seiten.push(Seite::neu(d, p, &grob, &liste, &radien, rahmen))
        }
        abschliessen(&mut ecken, seiten.len());
        Self {
            tiefe,
            reduzieren,
            seiten,
            beton,
            size,
        }
    }
    pub fn vorbereiten(&self, encoder: &mut w::CommandEncoder, p: &Pipelines, k: &Kamera) {
        {
            let mut pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("Achsproben"),
                color_attachments: &[],
                depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                    view: &self.tiefe,
                    depth_ops: Some(w::Operations {
                        load: w::LoadOp::Clear(1.),
                        store: w::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(0, &k.bindung, &[]);
            if self.beton.is_empty() {
                pass.set_pipeline(&p.probe);
                for s in &self.seiten {
                    pass.set_bind_group(1, &s.lesen, &[]);
                    pass.draw(0..4, 0..s.proben)
                }
            } else {
                // Nur tatsächlich gerasterte Bauteile liefern Deckung.
                pass.set_pipeline(&p.beton);
                for (_, s) in &self.beton {
                    zeichne_beton(&mut pass, s);
                }
            }
        }
        let mut pass = encoder.begin_compute_pass(&w::ComputePassDescriptor {
            label: Some("Verdeckung"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&p.reduzieren);
        pass.set_bind_group(0, &self.reduzieren, &[]);
        pass.dispatch_workgroups(self.size[0].div_ceil(8), self.size[1].div_ceil(8), 1);
        pass.set_pipeline(&p.test);
        pass.set_bind_group(0, &k.bindung, &[]);
        for s in &self.seiten {
            pass.set_bind_group(1, &s.schreiben, &[]);
            pass.dispatch_workgroups(s.gruppen.div_ceil(64), 1, 1)
        }
        pass.set_pipeline(&p.ordnen);
        for s in &self.seiten {
            pass.set_bind_group(1, &s.schreiben, &[]);
            pass.dispatch_workgroups(s.gruppen.div_ceil(2048), 1, 1)
        }
    }
    pub fn zeichnen(
        &self,
        pass: &mut w::RenderPass<'static>,
        p: &Pipelines,
        beton: &w::RenderPipeline,
    ) {
        let mut teile = self.beton.iter().peekable();
        for i in 0..=self.seiten.len() {
            if teile.peek().is_some_and(|(nr, _)| *nr == i) {
                pass.set_pipeline(beton);
                while let Some((_, s)) = teile.next_if(|(nr, _)| *nr == i) {
                    zeichne_beton(pass, s);
                }
            }
            if let Some(s) = self.seiten.get(i) {
                pass.set_pipeline(&p.zeichnen);
                pass.set_bind_group(1, &s.lesen, &[]);
                pass.draw_indirect(&s.befehl, 0);
            }
        }
    }
}
fn zeichne_beton(pass: &mut w::RenderPass<'_>, ecken: &w::Buffer) {
    pass.set_vertex_buffer(0, ecken.slice(..));
    pass.draw(
        0..(ecken.size() / std::mem::size_of::<Ecke>() as u64) as u32,
        0..1,
    );
}
impl Seite {
    fn neu(
        d: &w::Device,
        p: &Pipelines,
        grob: &w::Buffer,
        liste: &[Strecke],
        radien: &[f32],
        [min, max]: [[f32; 3]; 2],
    ) -> Self {
        let boxen: Vec<_> = liste
            .chunks(GRUPPE)
            .map(|g| {
                let mut min = g[0].a;
                let mut max = min;
                for t in g {
                    for j in 0..3 {
                        min[j] = min[j].min(t.a[j]).min(t.b[j]);
                        max[j] = max[j].max(t.a[j]).max(t.b[j])
                    }
                }
                let mut b = [0f32; 8];
                for j in 0..3 {
                    b[j] = (min[j] + max[j]) * 0.5;
                    b[j + 4] = (max[j] - min[j]) * 0.5;
                }
                b
            })
            .collect();
        let speicher = |daten: &[u8]| {
            d.create_buffer_init(&w::util::BufferInitDescriptor {
                label: None,
                contents: daten,
                usage: w::BufferUsages::STORAGE,
            })
        };
        let seg = speicher(bytemuck::cast_slice(liste));
        // Am Rand liegen die meisten Verdeckungen einer dichten Übersicht.
        // Die Verteilung beeinflusst nur den Aufwand. Für die spätere
        // Sichtprüfung bleibt jede Gruppe samt allen Achsen im Speicher.
        let mut proben = Vec::new();
        if radien.is_empty() {
            for (i, g) in liste.chunks(GRUPPE).enumerate() {
                let b = boxen[i];
                let rand = |anteil: f32| {
                    (0..3).any(|j| {
                        let abstand = (b[j] - min[j]).min(max[j] - b[j]);
                        abstand <= anteil * (max[j] - min[j])
                    })
                };
                let schritt = if rand(0.015) {
                    GRUPPE / 2
                } else if i % 8 == 0 || rand(0.075) {
                    GRUPPE
                } else {
                    continue;
                };
                for s in g.iter().step_by(schritt) {
                    proben.extend(s.a);
                    proben.extend(s.b);
                }
            }
        }
        let zusatz = speicher(bytemuck::cast_slice(if radien.is_empty() {
            &proben
        } else {
            radien
        }));
        let huellen = speicher(bytemuck::cast_slice(&boxen));
        let index = d.create_buffer(&w::BufferDescriptor {
            label: Some("Sichtbare Gruppen"),
            size: (boxen.len() + 2 * boxen.len().div_ceil(64)) as u64 * 4,
            usage: w::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let befehl = d.create_buffer_init(&w::util::BufferInitDescriptor {
            label: Some("Zeichenauftrag"),
            contents: bytemuck::cast_slice(&[4u32, 0, 0, 0]),
            usage: w::BufferUsages::STORAGE | w::BufferUsages::INDIRECT,
        });
        Self {
            lesen: bindung(d, &p.lese, &[(0, &seg), (1, &index), (6, &zusatz)]),
            schreiben: bindung(
                d,
                &p.schreibe,
                &[(2, &huellen), (3, grob), (4, &index), (5, &befehl)],
            ),
            befehl,
            gruppen: boxen.len() as u32,
            proben: (proben.len() / 6) as u32,
        }
    }
}
