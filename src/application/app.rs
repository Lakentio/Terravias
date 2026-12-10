//! Ciclo de vida da aplicação: janela (`winit`), UI (`egui`), renderizador (`wgpu`),
//! entrada e edição.

use super::demo::{populate_demo, Scene};
use super::editor::{Editor, Tool};
use super::input::InputState;
use super::ui::{draw_map_labels, draw_scale_bar, draw_ui, UiInfo};
use crate::geometry::{Aabb2D, Point2D};
use crate::rendering::renderer::{EguiFrame, FrameInput, StaticScene};
use crate::rendering::{Camera2D, LayerVisibility, Overlay, Renderer, Viewport, VisualizationMode};
use crate::topology::{detect_junctions, Junction, JunctionKind, JunctionParams};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::{error, info, warn};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

/// Raio de captura de nós/alças em pixels lógicos.
const PICK_RADIUS_PX: f64 = 9.0;

#[derive(Default)]
pub struct App {
    state: Option<State>,
}

struct State {
    window: Arc<Window>,
    renderer: Renderer,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    editor: Editor,
    #[allow(dead_code)] // mantida para as próximas fases (edição de zonas/edificações)
    scene: Scene,
    camera: Camera2D,
    viewport: Viewport,
    input: InputState,
    layers: LayerVisibility,
    mode: VisualizationMode,
    junctions: Vec<Junction>,
    junction_revision: u64,
    grid: Overlay,
    overlay: Overlay,
    frame_ms: f32,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Terravias — Protótipo 1")
            .with_inner_size(LogicalSize::new(1360.0, 840.0))
            .with_min_inner_size(LogicalSize::new(640.0, 400.0));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                error!("falha ao criar a janela: {e}");
                event_loop.exit();
                return;
            }
        };
        match State::new(window) {
            Ok(state) => {
                state.window.request_redraw();
                self.state = Some(state);
            }
            Err(e) => {
                error!("falha ao inicializar o renderizador: {e}");
                event_loop.exit();
            }
        }
    }

    fn new_events(&mut self, _el: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(s)) = (cause, self.state.as_ref()) {
            s.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let Some(state) = self.state.as_mut() {
            state.handle_event(event_loop, event);
        }
    }
}

impl State {
    fn new(window: Arc<Window>) -> Result<Self, String> {
        let mut renderer = Renderer::new(window.clone())?;

        let mut editor = Editor::new();
        let scene = populate_demo(&mut editor.network);
        renderer.set_static_scene(&StaticScene {
            lakes: &scene.lakes,
            rivers: &scene.rivers,
            zones: &scene.zones,
            buildings: &scene.buildings,
        });

        let egui_ctx = egui::Context::default();
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );

        let size = window.inner_size();
        let viewport = Viewport::new(size.width, size.height, window.scale_factor());
        let junctions = detect_junctions(&editor.network, JunctionParams::default());
        info!("{} vias, {} edificações, {} junções", editor.network.roads().len(), scene.buildings.len(), junctions.len());

        Ok(Self {
            window,
            renderer,
            egui_ctx,
            egui_state,
            junction_revision: editor.revision,
            editor,
            scene,
            camera: Camera2D::new(Point2D::ZERO, 0.8),
            viewport,
            input: InputState::default(),
            layers: LayerVisibility::default(),
            mode: VisualizationMode::Standard,
            junctions,
            grid: Overlay::new(),
            overlay: Overlay::new(),
            frame_ms: 0.0,
        })
    }

    /// Tolerância de captura em metros para o zoom atual.
    fn pick_tolerance(&self) -> f64 {
        PICK_RADIUS_PX / self.camera.zoom
    }

    fn cursor_world(&self) -> Point2D {
        self.camera.screen_to_world(self.input.cursor_px, &self.viewport)
    }

    fn handle_event(&mut self, event_loop: &ActiveEventLoop, event: WindowEvent) {
        // O cursor é sempre rastreado, mesmo quando o egui consome o evento.
        if let WindowEvent::CursorMoved { position, .. } = &event {
            let prev = self.input.cursor_px;
            self.input.cursor_px = (position.x, position.y);
            if self.input.panning {
                self.camera.pan_by_screen_delta(position.x - prev.0, position.y - prev.1, &self.viewport);
            }
        }
        if let WindowEvent::ModifiersChanged(m) = &event {
            self.input.modifiers = m.state();
        }

        let response = self.egui_state.on_window_event(&self.window, &event);
        if response.repaint {
            self.window.request_redraw();
        }
        let pointer_over_ui = self.egui_ctx.wants_pointer_input();
        let keyboard_in_ui = self.egui_ctx.wants_keyboard_input();

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                self.viewport = Viewport::new(size.width, size.height, self.window.scale_factor());
                self.renderer.resize(size.width, size.height);
                self.window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.viewport.scale_factor = scale_factor.max(0.1);
                self.window.request_redraw();
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            WindowEvent::CursorMoved { .. } => {
                let tol = self.pick_tolerance();
                let world = self.cursor_world();
                self.editor.pointer_moved(world, tol, !self.input.alt());
                self.window.request_redraw();
            }
            WindowEvent::MouseWheel { delta, .. } if !pointer_over_ui => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                    MouseScrollDelta::PixelDelta(p) => p.y / 40.0,
                };
                self.camera.zoom_at_screen_point(1.18f64.powf(steps), self.input.cursor_px, &self.viewport);
                self.window.request_redraw();
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                match button {
                    MouseButton::Left => self.input.left = pressed,
                    MouseButton::Middle => self.input.middle = pressed,
                    MouseButton::Right => self.input.right = pressed,
                    _ => {}
                }
                if pressed {
                    if !pointer_over_ui && !response.consumed {
                        self.on_press(button);
                    }
                } else {
                    if button == MouseButton::Left {
                        self.editor.pointer_released();
                    }
                    if !self.input.middle && !self.input.right && !(self.input.space && self.input.left) {
                        self.input.panning = false;
                    }
                }
                self.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event: key_event, .. } => {
                if let Key::Named(NamedKey::Space) = key_event.logical_key {
                    self.input.space = key_event.state == ElementState::Pressed;
                    if !self.input.space && !self.input.middle && !self.input.right {
                        self.input.panning = false;
                    }
                }
                if key_event.state == ElementState::Pressed && !key_event.repeat && !keyboard_in_ui {
                    self.on_key(&key_event.logical_key);
                }
                self.window.request_redraw();
            }
            _ => {}
        }
    }

    fn on_press(&mut self, button: MouseButton) {
        let tol = self.pick_tolerance();
        let world = self.cursor_world();
        let snap = !self.input.alt();
        match button {
            MouseButton::Middle => self.input.panning = true,
            MouseButton::Left if self.input.space => self.input.panning = true,
            MouseButton::Right => match self.editor.tool {
                Tool::DrawRoad => {
                    self.editor.finish_draw();
                }
                Tool::Select => self.input.panning = true,
            },
            MouseButton::Left => {
                let double = self.input.register_click(Instant::now(), self.input.cursor_px);
                self.editor.pointer_pressed(world, tol, double, snap);
            }
            _ => {}
        }
    }

    fn zoom_step(&mut self, direction: i32) {
        let factor = 1.18f64.powi(direction);
        self.camera
            .zoom_at_screen_point(factor, self.input.cursor_px, &self.viewport);
    }

    fn on_key(&mut self, key: &Key) {
        let ctrl = self.input.ctrl();
        match key {
            Key::Named(NamedKey::Enter) => {
                self.editor.finish_draw();
            }
            Key::Named(NamedKey::Escape) => self.editor.cancel(),
            Key::Named(NamedKey::Delete) | Key::Named(NamedKey::Backspace) => {
                self.editor.delete_selection(self.input.shift())
            }
            Key::Named(NamedKey::Home) => self.camera = Camera2D::new(Point2D::ZERO, 0.8),
            Key::Named(NamedKey::PageUp) => self.zoom_step(1),
            Key::Named(NamedKey::PageDown) => self.zoom_step(-1),
            Key::Character(c) => match c.to_lowercase().as_str() {
                "z" if ctrl && self.input.shift() => self.editor.redo(),
                "z" if ctrl => self.editor.undo(),
                "y" if ctrl => self.editor.redo(),
                "v" if !ctrl => self.editor.set_tool(Tool::Select),
                "r" if !ctrl => self.editor.set_tool(Tool::DrawRoad),
                "g" if !ctrl => self.layers.reference_scale_grid = !self.layers.reference_scale_grid,
                "+" | "=" => self.zoom_step(1),
                "-" | "_" => self.zoom_step(-1),
                _ => {}
            },
            _ => {}
        }
    }

    fn focus_on_selection(&mut self) {
        if let Some(bb) = self.editor.selected().and_then(|r| r.bounding_box()) {
            let (w, h) = (bb.width().max(20.0), bb.height().max(20.0));
            let zoom = (self.viewport.logical_width() * 0.6 / w).min(self.viewport.logical_height() * 0.6 / h);
            self.camera = Camera2D::new(bb.center(), zoom);
        }
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let started = Instant::now();
        self.editor.tick(started);

        // Topologia: recalculada só quando a geometria muda (e nunca durante um arraste).
        if self.editor.revision != self.junction_revision && !self.editor.is_dragging() {
            self.junctions = detect_junctions(&self.editor.network, JunctionParams::default());
            self.junction_revision = self.editor.revision;
        }
        for id in self.editor.take_dirty() {
            self.renderer.invalidate_road(id);
        }
        {
            let net = &self.editor.network;
            self.renderer.retain_roads(|id| net.find_road(id).is_some());
        }

        // --- UI ---
        let raw_input = self.egui_state.take_egui_input(&self.window);
        let stats = self.renderer.stats();
        let mut actions = Default::default();
        let full_output = {
            let Self { egui_ctx, editor, layers, mode, renderer, camera, viewport, input, junctions, frame_ms, .. } = self;
            let cursor = camera.screen_to_world(input.cursor_px, viewport);
            let info = UiInfo {
                gpu: renderer.gpu_info(),
                cursor,
                zoom: camera.zoom,
                frame_ms: *frame_ms,
                draw_calls: stats.draw_calls,
                visible_roads: stats.visible_roads,
                cache_hits: stats.road_cache.hits,
                cache_builds: stats.road_cache.builds,
                junctions: junctions.len(),
            };
            egui_ctx.run(raw_input, |ctx| {
                actions = draw_ui(ctx, editor, layers, mode, &info, started);
                draw_map_labels(ctx, camera, viewport, editor, layers);
                draw_scale_bar(ctx, camera, viewport);
            })
        };
        if actions.reset_camera {
            self.camera = Camera2D::new(Point2D::ZERO, 0.8);
        }
        if actions.focus_selection {
            self.focus_on_selection();
        }
        // Edições feitas pela UI neste quadro invalidam o cache imediatamente.
        for id in self.editor.take_dirty() {
            self.renderer.invalidate_road(id);
        }

        self.egui_state.handle_platform_output(&self.window, full_output.platform_output);
        let ppp = full_output.pixels_per_point;
        let paint_jobs = self.egui_ctx.tessellate(full_output.shapes, ppp);
        let repaint_delay = full_output.viewport_output.get(&egui::ViewportId::ROOT).map(|v| v.repaint_delay);

        // --- overlays ---
        self.build_overlays();

        let result = self.renderer.render(FrameInput {
            camera: &self.camera,
            viewport: self.viewport,
            network: &self.editor.network,
            layers: self.layers,
            mode: self.mode,
            grid: &self.grid,
            overlay: &self.overlay,
            egui: Some(EguiFrame { paint_jobs, textures_delta: full_output.textures_delta, pixels_per_point: ppp }),
        });
        match result {
            Ok(()) => {}
            Err(wgpu::SurfaceError::OutOfMemory) => {
                error!("sem memória de vídeo");
                event_loop.exit();
            }
            Err(e) => warn!("erro de superfície: {e}"),
        }

        let dt = started.elapsed().as_secs_f32() * 1000.0;
        self.frame_ms = self.frame_ms * 0.9 + dt * 0.1;

        // --- agendamento do próximo quadro ---
        let mut wake: Option<Instant> = None;
        match repaint_delay {
            Some(d) if d.is_zero() => self.window.request_redraw(),
            Some(d) if d < Duration::from_secs(3600) => wake = Some(started + d),
            _ => {}
        }
        if self.editor.has_pending_edit() {
            let t = started + Duration::from_millis(650);
            wake = Some(wake.map_or(t, |w| w.min(t)));
        }
        event_loop.set_control_flow(match wake {
            Some(t) => ControlFlow::WaitUntil(t),
            None => ControlFlow::Wait,
        });
    }

    fn build_overlays(&mut self) {
        let ppm = self.camera.physical_pixels_per_meter(&self.viewport);
        let mpp = 1.0 / ppm;
        let view: Aabb2D = self.camera.visible_world_bounds(&self.viewport);
        let tol = self.camera.adaptive_tessellation_tolerance(&self.viewport);

        self.grid.begin(self.camera.center, mpp);
        if self.layers.reference_scale_grid {
            self.grid.reference_grid(&view, ppm);
        }

        let scale = self.viewport.scale_factor;
        self.overlay.begin(self.camera.center, mpp);
        let accent = [0.10, 0.45, 0.95, 1.0];
        let accent_soft = [0.10, 0.45, 0.95, 0.28];

        // Seleção: halo sobre a via e seus controles.
        if let Some(road) = self.editor.selected() {
            let line = road.sample_centerline(tol);
            let width_px = (road.properties.width_meters * ppm).max(6.0) + 6.0 * scale;
            self.overlay.polyline(&line, width_px, accent_soft);
            if self.layers.editing_handles {
                for (i, n) in road.nodes.iter().enumerate() {
                    for (h, _) in [(n.world_handle_in(), 0), (n.world_handle_out(), 1)] {
                        if let Some(hp) = h {
                            self.overlay.line(n.position, hp, 1.2 * scale, [0.2, 0.2, 0.25, 0.7]);
                            self.overlay.square(hp, 7.0 * scale, [1.0, 1.0, 1.0, 1.0]);
                            self.overlay.square(hp, 4.5 * scale, [0.9, 0.35, 0.2, 1.0]);
                        }
                    }
                    let selected = self.editor.selected_node == Some(i);
                    let fill = if selected { [1.0, 0.65, 0.1, 1.0] } else { [1.0, 1.0, 1.0, 1.0] };
                    self.overlay.disc_with_ring(n.position, if selected { 6.5 } else { 5.0 } * scale, fill, accent);
                }
            }
        }

        // Junções detectadas (topologia derivada).
        if self.layers.editing_handles || self.mode == VisualizationMode::Infrastructure {
            for j in &self.junctions {
                let (r, color) = match j.kind {
                    JunctionKind::Connection => (3.5, [0.45, 0.45, 0.5, 0.9]),
                    JunctionKind::Junction => (5.0 + j.links.len() as f64, [0.95, 0.45, 0.1, 0.85]),
                };
                self.overlay.disc_with_ring(j.position, r * scale, color, [1.0, 1.0, 1.0, 0.9]);
            }
        }

        // Pré-visualização da via em desenho.
        if self.editor.tool == Tool::DrawRoad && !self.editor.draw_points.is_empty() {
            let preview = self.editor.preview_centerline(tol);
            let w = (self.editor.category.default_width_meters() * ppm).max(4.0 * scale);
            self.overlay.polyline(&preview, w, [0.10, 0.45, 0.95, 0.35]);
            self.overlay.polyline(&preview, 1.5 * scale, accent);
            for p in &self.editor.draw_points {
                self.overlay.disc_with_ring(*p, 5.0 * scale, [1.0; 4], accent);
            }
        }
        if self.editor.tool == Tool::DrawRoad {
            self.overlay.disc_with_ring(self.editor.cursor, 4.0 * scale, accent, [1.0; 4]);
        }
    }
}
