use super::viewport::Viewport;
use crate::geometry::{Aabb2D, Point2D};

/// Câmera cartográfica 2D ortográfica em coordenadas reais do mundo (`f64`, em metros).
///
/// Convenção de eixos:
/// - `+X`: Leste (direita)
/// - `+Y`: Norte (cima)
/// - `zoom`: pixels lógicos por metro (independente de resolução e DPI)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera2D {
    pub center: Point2D,
    pub zoom: f64,
}

impl Camera2D {
    pub const MIN_ZOOM: f64 = 0.02; // 50 m por pixel lógico (escala regional)
    pub const MAX_ZOOM: f64 = 64.0; // ~1.5 cm por pixel lógico (detalhe construtivo)

    pub fn new(center: Point2D, zoom_logical_px_per_meter: f64) -> Self {
        Self {
            center,
            zoom: zoom_logical_px_per_meter.clamp(Self::MIN_ZOOM, Self::MAX_ZOOM),
        }
    }

    /// Pixels físicos na tela por metro no mundo.
    #[inline]
    pub fn physical_pixels_per_meter(&self, viewport: &Viewport) -> f64 {
        self.zoom * viewport.scale_factor
    }

    /// Converte coordenadas físicas da tela (origem no canto superior esquerdo, +Y para baixo)
    /// para coordenadas absolutas do mundo em metros (`f64`).
    pub fn screen_to_world(&self, screen_px: (f64, f64), viewport: &Viewport) -> Point2D {
        let scale = self.physical_pixels_per_meter(viewport);
        let half_w = viewport.width_px as f64 * 0.5;
        let half_h = viewport.height_px as f64 * 0.5;

        Point2D::new(
            self.center.x + (screen_px.0 - half_w) / scale,
            self.center.y - (screen_px.1 - half_h) / scale,
        )
    }

    /// Converte coordenadas absolutas do mundo (`f64`) para pixels físicos da tela.
    pub fn world_to_screen(&self, world: Point2D, viewport: &Viewport) -> (f64, f64) {
        let scale = self.physical_pixels_per_meter(viewport);
        let half_w = viewport.width_px as f64 * 0.5;
        let half_h = viewport.height_px as f64 * 0.5;

        (
            half_w + (world.x - self.center.x) * scale,
            half_h - (world.y - self.center.y) * scale,
        )
    }

    /// Converte um ponto do mundo para coordenadas relativas à câmera em `f32`,
    /// evitando perda de precisão em mapas regionais extensos antes do envio à GPU.
    #[inline]
    pub fn world_to_camera_relative_f32(&self, world: Point2D) -> [f32; 2] {
        [
            (world.x - self.center.x) as f32,
            (world.y - self.center.y) as f32,
        ]
    }

    /// Fatores `[1 / meia_largura_m, 1 / meia_altura_m]` para transformar posições
    /// relativas à câmera diretamente em NDC `[-1, 1]`.
    pub fn ndc_scale(&self, viewport: &Viewport) -> [f32; 2] {
        let scale = self.physical_pixels_per_meter(viewport);
        let half_w_m = (viewport.width_px as f64 * 0.5 / scale).max(1e-6);
        let half_h_m = (viewport.height_px as f64 * 0.5 / scale).max(1e-6);
        [(1.0 / half_w_m) as f32, (1.0 / half_h_m) as f32]
    }

    /// AABB visível no mundo para culling e desenho de escala cartográfica.
    pub fn visible_world_bounds(&self, viewport: &Viewport) -> Aabb2D {
        let scale = self.physical_pixels_per_meter(viewport);
        let half_w_m = viewport.width_px as f64 * 0.5 / scale;
        let half_h_m = viewport.height_px as f64 * 0.5 / scale;

        Aabb2D::new(
            Point2D::new(self.center.x - half_w_m, self.center.y - half_h_m),
            Point2D::new(self.center.x + half_w_m, self.center.y + half_h_m),
        )
    }

    /// Desloca a câmera com base em um delta em pixels físicos (arraste do mapa).
    pub fn pan_by_screen_delta(&mut self, dx_px: f64, dy_px: f64, viewport: &Viewport) {
        let scale = self.physical_pixels_per_meter(viewport);
        self.center.x -= dx_px / scale;
        self.center.y += dy_px / scale;
    }

    /// Aplica zoom contínuo multiplicativo mantendo o ponto do mundo sob `screen_px` fixo.
    pub fn zoom_at_screen_point(
        &mut self,
        zoom_factor: f64,
        screen_px: (f64, f64),
        viewport: &Viewport,
    ) {
        let anchor_before = self.screen_to_world(screen_px, viewport);
        self.zoom = (self.zoom * zoom_factor).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        let anchor_after = self.screen_to_world(screen_px, viewport);
        self.center = self.center + (anchor_before - anchor_after);
    }

    /// Tolerância adaptativa recomendada (em metros) para tesselação de curvas Bézier no zoom atual.
    pub fn adaptive_tessellation_tolerance(&self, viewport: &Viewport) -> f64 {
        let px_per_m = self.physical_pixels_per_meter(viewport);
        // Alvo: erro geométrico menor que ~0.35 px na tela, limitado entre 0.02 m e 8.0 m
        (0.35 / px_per_m).clamp(0.02, 8.0)
    }
}

impl Default for Camera2D {
    fn default() -> Self {
        Self::new(Point2D::ZERO, 2.5)
    }
}
