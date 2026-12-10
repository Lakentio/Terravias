//! Renderizador `wgpu` 2D vetorial + integração com `egui-wgpu`.
//!
//! Princípios (hardware de referência: Intel HD 2500, backend provável GL/Vulkan limitado):
//! - limites `downlevel`, sem MSAA, sem depth, um único pipeline;
//! - um único buffer de uniforms com offset dinâmico (um slot por desenho);
//! - malhas de vias em cache por (via, LOD), vértices locais `f32`; pan só muda o uniform;
//! - overlay dinâmico (grade, alças) em dois buffers reutilizados, crescidos em potências de 2.

use super::camera::Camera2D;
use super::layers::{LayerVisibility, VisualizationMode};
use super::overlay::Overlay;
use super::tess_cache::{camera_relative_offset, lod_for_tolerance, CacheStats, RoadMeshCache};
use super::tessellate::{fill_polygon, outline_polygon, stroke_polyline, tessellate_road};
use super::vertex::{MeshData, Vertex};
use super::viewport::Viewport;
use crate::buildings::{BuildingFootprint, ZoneArea};
use crate::geometry::{Aabb2D, Point2D};
use crate::infrastructure::{RoadId, RoadNetwork};
use crate::world::{Lake, River};
use bytemuck::{Pod, Zeroable};
use std::sync::Arc;
use tracing::{info, warn};
use wgpu::util::DeviceExt;

pub const WATER_COLOR: [f32; 4] = [0.66, 0.80, 0.93, 1.0];
pub const BACKGROUND_COLOR: [f32; 4] = [0.945, 0.937, 0.909, 1.0];
/// Abaixo deste zoom (px físicos/m) edificações individuais são omitidas.
const BUILDING_MIN_PX_PER_M: f64 = 0.25;

#[derive(Debug, Clone)]
pub struct GpuInfo {
    pub adapter_name: String,
    pub backend: String,
    pub device_type: String,
    pub driver: String,
    pub surface_format: String,
    pub present_mode: String,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct FrameStats {
    pub draw_calls: u32,
    pub visible_roads: u32,
    pub road_cache: CacheStats,
}

pub struct EguiFrame {
    pub paint_jobs: Vec<egui::ClippedPrimitive>,
    pub textures_delta: egui::TexturesDelta,
    pub pixels_per_point: f32,
}

pub struct FrameInput<'a> {
    pub camera: &'a Camera2D,
    pub viewport: Viewport,
    pub network: &'a RoadNetwork,
    pub layers: LayerVisibility,
    pub mode: VisualizationMode,
    pub grid: &'a Overlay,
    pub overlay: &'a Overlay,
    pub egui: Option<EguiFrame>,
}

/// Visão emprestada do conteúdo estático do mundo (não editado no protótipo 1).
pub struct StaticScene<'a> {
    pub lakes: &'a [Lake],
    pub rivers: &'a [River],
    pub zones: &'a [ZoneArea],
    pub buildings: &'a [BuildingFootprint],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ItemUniform {
    offset: [f32; 2],
    scale: [f32; 2],
    tint: [f32; 4],
}

struct GpuMesh {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    index_count: u32,
}

#[derive(Default)]
struct RoadGpu {
    casing: Option<GpuMesh>,
    fill: Option<GpuMesh>,
    center: Option<GpuMesh>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StaticKind {
    Water,
    Zone,
    Building,
}

struct StaticItem {
    kind: StaticKind,
    origin: Point2D,
    bounds: Aabb2D,
    mesh: GpuMesh,
}

#[derive(Clone, Copy)]
enum Part {
    Casing,
    Fill,
    Center,
}

#[derive(Clone, Copy)]
enum Target {
    Static(usize),
    Road(RoadId, u8, Part),
    Grid,
    Overlay,
}

struct DynMesh {
    vb: Option<wgpu::Buffer>,
    ib: Option<wgpu::Buffer>,
    vcap: u64,
    icap: u64,
    index_count: u32,
}

impl DynMesh {
    fn new() -> Self {
        Self { vb: None, ib: None, vcap: 0, icap: 0, index_count: 0 }
    }

    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, mesh: &MeshData, label: &str) {
        self.index_count = mesh.indices.len() as u32;
        if mesh.is_empty() {
            return;
        }
        let vbytes = (mesh.vertices.len() * std::mem::size_of::<Vertex>()) as u64;
        let ibytes = (mesh.indices.len() * 4) as u64;
        if self.vb.is_none() || vbytes > self.vcap {
            self.vcap = vbytes.next_power_of_two().max(4096);
            self.vb = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: self.vcap,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if self.ib.is_none() || ibytes > self.icap {
            self.icap = ibytes.next_power_of_two().max(4096);
            self.ib = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: self.icap,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        queue.write_buffer(self.vb.as_ref().unwrap(), 0, bytemuck::cast_slice(&mesh.vertices));
        queue.write_buffer(self.ib.as_ref().unwrap(), 0, bytemuck::cast_slice(&mesh.indices));
    }
}

fn gpu_mesh(device: &wgpu::Device, mesh: &MeshData, label: &str) -> Option<GpuMesh> {
    if mesh.is_empty() {
        return None;
    }
    let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(&mesh.vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(&mesh.indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    Some(GpuMesh { vb, ib, index_count: mesh.indices.len() as u32 })
}

fn backends_from_env() -> wgpu::Backends {
    match std::env::var("TERRAVIAS_BACKEND").ok().as_deref().map(str::to_ascii_lowercase).as_deref() {
        Some("vulkan") | Some("vk") => wgpu::Backends::VULKAN,
        Some("dx12") => wgpu::Backends::DX12,
        Some("gl") | Some("gles") | Some("opengl") => wgpu::Backends::GL,
        Some("metal") => wgpu::Backends::METAL,
        _ => wgpu::Backends::all(),
    }
}

/// Multiplicador de cor por camada conforme o modo de visualização.
fn tint_for(mode: VisualizationMode, kind: StaticKind) -> [f32; 4] {
    use VisualizationMode as M;
    match (mode, kind) {
        (M::Zoning, StaticKind::Zone) => [1.0, 1.0, 1.0, 2.4],
        (M::Zoning, StaticKind::Building) => [1.0, 1.0, 1.0, 0.45],
        (M::Geography, StaticKind::Water) => [0.9, 0.95, 1.0, 1.0],
        (M::Geography, StaticKind::Building) | (M::Geography, StaticKind::Zone) => [1.0, 1.0, 1.0, 0.25],
        (M::Density, StaticKind::Building) => [0.75, 0.6, 0.55, 1.0],
        _ => [1.0; 4],
    }
}

fn road_tint(mode: VisualizationMode) -> [f32; 4] {
    match mode {
        VisualizationMode::Geography => [1.0, 1.0, 1.0, 0.35],
        VisualizationMode::Zoning | VisualizationMode::Cadastral => [1.0, 1.0, 1.0, 0.6],
        _ => [1.0; 4],
    }
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    bind_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    uniform_buf: wgpu::Buffer,
    uniform_capacity: usize,
    uniform_stride: usize,
    staging: Vec<u8>,
    road_cache: RoadMeshCache<RoadGpu>,
    statics: Vec<StaticItem>,
    grid_dyn: DynMesh,
    overlay_dyn: DynMesh,
    draws: Vec<(Target, ItemUniform)>,
    egui_renderer: egui_wgpu::Renderer,
    info: GpuInfo,
    stats: FrameStats,
}

impl Renderer {
    pub fn new(window: Arc<winit::window::Window>) -> Result<Self, String> {
        pollster::block_on(Self::new_async(window))
    }

    async fn new_async(window: Arc<winit::window::Window>) -> Result<Self, String> {
        let backends = backends_from_env();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends, ..Default::default() });
        for a in instance.enumerate_adapters(backends) {
            let i = a.get_info();
            info!("adaptador disponível: {} | {:?} | {:?} | driver: {} {}", i.name, i.backend, i.device_type, i.driver, i.driver_info);
        }

        let surface = instance.create_surface(window.clone()).map_err(|e| format!("criar superfície: {e}"))?;
        let mut adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await;
        if adapter.is_none() {
            warn!("nenhum adaptador compatível; tentando adaptador de software (fallback)");
            adapter = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::LowPower,
                    compatible_surface: Some(&surface),
                    force_fallback_adapter: true,
                })
                .await;
        }
        let adapter = adapter.ok_or("nenhum adaptador gráfico compatível (tente TERRAVIAS_BACKEND=gl|vulkan|dx12)")?;
        let ai = adapter.get_info();
        info!("adaptador escolhido: {} | {:?} | {:?}", ai.name, ai.backend, ai.device_type);

        // Limites downlevel (compatíveis com GPUs antigas / GL); recorre ao perfil WebGL2 se necessário.
        let mut device_and_queue = None;
        for limits in [
            wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        ] {
            match adapter
                .request_device(
                    &wgpu::DeviceDescriptor {
                        label: Some("terravias-device"),
                        required_features: wgpu::Features::empty(),
                        required_limits: limits,
                        memory_hints: wgpu::MemoryHints::MemoryUsage,
                    },
                    None,
                )
                .await
            {
                Ok(dq) => {
                    device_and_queue = Some(dq);
                    break;
                }
                Err(e) => warn!("request_device falhou com um perfil de limites: {e}"),
            }
        }
        let (device, queue) = device_and_queue.ok_or("não foi possível criar o dispositivo gráfico")?;

        let caps = surface.get_capabilities(&adapter);
        // Preferimos formato não-sRGB: as cores do projeto já são sRGB normalizado.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .ok_or("superfície sem formatos suportados")?;
        let want_vsync = std::env::var("TERRAVIAS_VSYNC").map(|v| v != "0").unwrap_or(true);
        let present_mode = if want_vsync {
            wgpu::PresentMode::Fifo
        } else if caps.present_modes.contains(&wgpu::PresentMode::AutoNoVsync) {
            wgpu::PresentMode::AutoNoVsync
        } else {
            wgpu::PresentMode::Fifo
        };
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        // --- pipeline ---
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("terravias-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let item_size = std::mem::size_of::<ItemUniform>() as u64;
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("item-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(item_size),
                },
                count: None,
            }],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("terravias-pipeline-layout"),
            bind_group_layouts: &[&bind_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("terravias-pipeline"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None, // lyon não garante orientação consistente
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let align = device.limits().min_uniform_buffer_offset_alignment as usize;
        let uniform_stride = (item_size as usize).div_ceil(align) * align;
        let uniform_capacity = 256;
        let (uniform_buf, bind_group) = Self::make_uniforms(&device, &bind_layout, uniform_stride, uniform_capacity);

        let egui_renderer = egui_wgpu::Renderer::new(&device, format, None, 1, false);

        let info = GpuInfo {
            adapter_name: ai.name.clone(),
            backend: format!("{:?}", ai.backend),
            device_type: format!("{:?}", ai.device_type),
            driver: format!("{} {}", ai.driver, ai.driver_info).trim().to_string(),
            surface_format: format!("{format:?}"),
            present_mode: format!("{present_mode:?}"),
        };
        info!("renderer pronto: {info:?}");

        Ok(Self {
            surface,
            device,
            queue,
            config,
            pipeline,
            bind_layout,
            bind_group,
            uniform_buf,
            uniform_capacity,
            uniform_stride,
            staging: Vec::new(),
            road_cache: RoadMeshCache::new(),
            statics: Vec::new(),
            grid_dyn: DynMesh::new(),
            overlay_dyn: DynMesh::new(),
            draws: Vec::with_capacity(512),
            egui_renderer,
            info,
            stats: FrameStats::default(),
        })
    }

    fn make_uniforms(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        stride: usize,
        capacity: usize,
    ) -> (wgpu::Buffer, wgpu::BindGroup) {
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("item-uniforms"),
            size: (stride * capacity) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("item-bind-group"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buf,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<ItemUniform>() as u64),
                }),
            }],
        });
        (buf, group)
    }

    pub fn gpu_info(&self) -> &GpuInfo {
        &self.info
    }

    pub fn stats(&self) -> FrameStats {
        self.stats
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// Descarta as malhas em cache de uma via editada.
    pub fn invalidate_road(&mut self, id: RoadId) {
        self.road_cache.invalidate(id);
    }

    pub fn retain_roads(&mut self, alive: impl Fn(RoadId) -> bool) {
        self.road_cache.retain_roads(alive);
    }

    /// (Re)constrói as malhas estáticas (água, zonas, edificações) — uma única vez por cena.
    pub fn set_static_scene(&mut self, scene: &StaticScene) {
        self.statics.clear();
        let tol = 0.05;
        for lake in scene.lakes {
            let Some(b) = lake.polygon.bounding_box() else { continue };
            let origin = b.min;
            let mesh = fill_polygon(origin, &lake.polygon, WATER_COLOR, tol);
            if let Some(m) = gpu_mesh(&self.device, &mesh, "lake") {
                self.statics.push(StaticItem { kind: StaticKind::Water, origin, bounds: b, mesh: m });
            }
        }
        for river in scene.rivers {
            let Some(b) = Aabb2D::from_points(river.centerline.iter().copied()) else { continue };
            let b = b.expand(river.width_meters);
            let origin = river.centerline[0];
            let local = super::tess_cache::to_local_f32(origin, &river.centerline);
            let mesh = stroke_polyline(&local, river.width_meters as f32, WATER_COLOR, lyon::tessellation::LineCap::Round, false, 0.2);
            if let Some(m) = gpu_mesh(&self.device, &mesh, "river") {
                self.statics.push(StaticItem { kind: StaticKind::Water, origin, bounds: b, mesh: m });
            }
        }
        for zone in scene.zones {
            let Some(b) = zone.polygon.bounding_box() else { continue };
            let origin = b.min;
            let mesh = fill_polygon(origin, &zone.polygon, zone.category.fill_color(), tol);
            if let Some(m) = gpu_mesh(&self.device, &mesh, "zone") {
                self.statics.push(StaticItem { kind: StaticKind::Zone, origin, bounds: b, mesh: m });
            }
        }
        for bld in scene.buildings {
            let Some(b) = bld.footprint.bounding_box() else { continue };
            let origin = b.min;
            let mut mesh = fill_polygon(origin, &bld.footprint, bld.kind.fill_color(), tol);
            mesh.append(&outline_polygon(origin, &bld.footprint, 0.5, bld.kind.outline_color()));
            if let Some(m) = gpu_mesh(&self.device, &mesh, "building") {
                self.statics.push(StaticItem { kind: StaticKind::Building, origin, bounds: b, mesh: m });
            }
        }
        info!("cena estática: {} malhas", self.statics.len());
    }

    pub fn render(&mut self, frame: FrameInput) -> Result<(), wgpu::SurfaceError> {
        if !frame.viewport.is_valid() {
            return Ok(());
        }
        let cam = frame.camera;
        let vp = &frame.viewport;
        let view = cam.visible_world_bounds(vp);
        let tol = cam.adaptive_tessellation_tolerance(vp);
        let lod = lod_for_tolerance(tol);
        let ppm = cam.physical_pixels_per_meter(vp);
        let scale = cam.ndc_scale(vp);

        // 1) Garante as malhas das vias visíveis (constrói só o que ainda não está em cache).
        let mut visible_roads: Vec<RoadId> = Vec::new();
        if frame.layers.roads {
            let device = &self.device;
            for road in frame.network.roads() {
                let Some(bb) = road.bounding_box() else { continue };
                if !bb.intersects(&view) {
                    continue;
                }
                self.road_cache.get_or_build(road, tol, |origin, centerline| {
                    let m = tessellate_road(road, origin, centerline, lod);
                    RoadGpu {
                        casing: gpu_mesh(device, &m.casing, "road-casing"),
                        fill: gpu_mesh(device, &m.fill, "road-fill"),
                        center: gpu_mesh(device, &m.center, "road-center"),
                    }
                });
                visible_roads.push(road.id);
            }
        }

        // 2) Lista de desenhos em ordem de pintura.
        self.draws.clear();
        let mk = |origin: Point2D, tint: [f32; 4]| ItemUniform {
            offset: camera_relative_offset(origin, cam.center),
            scale,
            tint,
        };
        let statics_pass = |this: &mut Self, kind: StaticKind, enabled: bool| {
            if !enabled {
                return;
            }
            let tint = tint_for(frame.mode, kind);
            for (i, s) in this.statics.iter().enumerate() {
                if s.kind == kind && s.bounds.intersects(&view) {
                    this.draws.push((Target::Static(i), mk(s.origin, tint)));
                }
            }
        };
        statics_pass(self, StaticKind::Water, frame.layers.water_and_parks);
        statics_pass(self, StaticKind::Zone, frame.layers.zones);
        if frame.layers.reference_scale_grid && !frame.grid.is_empty() {
            self.draws.push((Target::Grid, mk(cam.center, [1.0; 4])));
        }
        statics_pass(self, StaticKind::Building, frame.layers.buildings && ppm >= BUILDING_MIN_PX_PER_M);

        let rt = road_tint(frame.mode);
        let center_visible = frame.layers.road_centerlines;
        for part in [Part::Casing, Part::Fill, Part::Center] {
            if matches!(part, Part::Center) && !center_visible {
                continue;
            }
            for id in &visible_roads {
                if let Some(c) = self.road_cache.get(*id, lod) {
                    let present = match part {
                        Part::Casing => c.mesh.casing.is_some(),
                        Part::Fill => c.mesh.fill.is_some(),
                        Part::Center => c.mesh.center.is_some(),
                    };
                    if present {
                        self.draws.push((Target::Road(*id, lod, part), mk(c.origin, rt)));
                    }
                }
            }
        }
        if !frame.overlay.is_empty() {
            self.draws.push((Target::Overlay, mk(cam.center, [1.0; 4])));
        }

        // 3) Overlays dinâmicos e uniforms.
        self.grid_dyn.upload(&self.device, &self.queue, &frame.grid.mesh, "grid");
        self.overlay_dyn.upload(&self.device, &self.queue, &frame.overlay.mesh, "overlay");

        if self.draws.len() > self.uniform_capacity {
            self.uniform_capacity = self.draws.len().next_power_of_two();
            let (b, g) = Self::make_uniforms(&self.device, &self.bind_layout, self.uniform_stride, self.uniform_capacity);
            self.uniform_buf = b;
            self.bind_group = g;
        }
        self.staging.clear();
        self.staging.resize(self.draws.len() * self.uniform_stride, 0);
        for (i, (_, u)) in self.draws.iter().enumerate() {
            let o = i * self.uniform_stride;
            self.staging[o..o + std::mem::size_of::<ItemUniform>()].copy_from_slice(bytemuck::bytes_of(u));
        }
        if !self.staging.is_empty() {
            self.queue.write_buffer(&self.uniform_buf, 0, &self.staging);
        }

        // 4) Quadro.
        let output = match self.surface.get_current_texture() {
            Ok(o) => o,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            Err(e) => return Err(e),
        };
        let target_view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });

        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: frame.egui.as_ref().map(|e| e.pixels_per_point).unwrap_or(1.0),
        };
        if let Some(e) = &frame.egui {
            for (id, delta) in &e.textures_delta.set {
                self.egui_renderer.update_texture(&self.device, &self.queue, *id, delta);
            }
            self.egui_renderer.update_buffers(&self.device, &self.queue, &mut encoder, &e.paint_jobs, &screen);
        }

        let mut draw_calls = 0u32;
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("map+ui"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: BACKGROUND_COLOR[0] as f64,
                                g: BACKGROUND_COLOR[1] as f64,
                                b: BACKGROUND_COLOR[2] as f64,
                                a: 1.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                })
                .forget_lifetime();

            pass.set_pipeline(&self.pipeline);
            for (i, (target, _)) in self.draws.iter().enumerate() {
                let mesh: Option<(&wgpu::Buffer, &wgpu::Buffer, u32)> = match *target {
                    Target::Static(idx) => self.statics.get(idx).map(|s| (&s.mesh.vb, &s.mesh.ib, s.mesh.index_count)),
                    Target::Road(id, l, part) => self.road_cache.get(id, l).and_then(|c| {
                        let m = match part {
                            Part::Casing => c.mesh.casing.as_ref(),
                            Part::Fill => c.mesh.fill.as_ref(),
                            Part::Center => c.mesh.center.as_ref(),
                        }?;
                        Some((&m.vb, &m.ib, m.index_count))
                    }),
                    Target::Grid => dyn_ref(&self.grid_dyn),
                    Target::Overlay => dyn_ref(&self.overlay_dyn),
                };
                let Some((vb, ib, count)) = mesh else { continue };
                pass.set_bind_group(0, &self.bind_group, &[(i * self.uniform_stride) as u32]);
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..count, 0, 0..1);
                draw_calls += 1;
            }

            if let Some(e) = &frame.egui {
                self.egui_renderer.render(&mut pass, &e.paint_jobs, &screen);
            }
        }

        self.queue.submit(Some(encoder.finish()));
        output.present();
        if let Some(e) = &frame.egui {
            for id in &e.textures_delta.free {
                self.egui_renderer.free_texture(id);
            }
        }

        self.stats = FrameStats {
            draw_calls,
            visible_roads: visible_roads.len() as u32,
            road_cache: self.road_cache.stats(),
        };
        Ok(())
    }
}

fn dyn_ref(d: &DynMesh) -> Option<(&wgpu::Buffer, &wgpu::Buffer, u32)> {
    match (&d.vb, &d.ib) {
        (Some(vb), Some(ib)) if d.index_count > 0 => Some((vb, ib, d.index_count)),
        _ => None,
    }
}
