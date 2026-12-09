/// Dimensões e fator de escala DPI da superfície de renderização.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub width_px: u32,
    pub height_px: u32,
    pub scale_factor: f64,
}

impl Viewport {
    pub fn new(width_px: u32, height_px: u32, scale_factor: f64) -> Self {
        Self {
            width_px,
            height_px,
            scale_factor: scale_factor.max(0.1),
        }
    }

    #[inline]
    pub fn is_valid(&self) -> bool {
        self.width_px > 0 && self.height_px > 0
    }

    #[inline]
    pub fn logical_width(&self) -> f64 {
        self.width_px as f64 / self.scale_factor
    }

    #[inline]
    pub fn logical_height(&self) -> f64 {
        self.height_px as f64 / self.scale_factor
    }

    #[inline]
    pub fn aspect_ratio(&self) -> f64 {
        if self.height_px == 0 {
            1.0
        } else {
            self.width_px as f64 / self.height_px as f64
        }
    }
}

impl Default for Viewport {
    fn default() -> Self {
        Self::new(1280, 720, 1.0)
    }
}
