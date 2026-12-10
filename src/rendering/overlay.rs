//! Geometria dinâmica de overlay (grade de referência, alças de edição, pré-visualização).
//!
//! Construída a cada quadro **já em espaço relativo à câmera** (`f64` -> `f32` após subtrair o
//! centro), em um único `Vec` reutilizado — sem alocações por quadro depois do aquecimento.
//! Espessuras são dadas em pixels físicos e convertidas para metros pelo zoom atual.

use super::vertex::{MeshData, Vertex};
use crate::geometry::{Aabb2D, Point2D};

#[derive(Debug, Default)]
pub struct Overlay {
    pub mesh: MeshData,
    center: Point2D,
    meters_per_px: f64,
}

impl Overlay {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reinicia o overlay para um novo quadro (mantém a capacidade dos vetores).
    pub fn begin(&mut self, camera_center: Point2D, meters_per_physical_px: f64) {
        self.mesh.vertices.clear();
        self.mesh.indices.clear();
        self.center = camera_center;
        self.meters_per_px = meters_per_physical_px;
    }

    pub fn is_empty(&self) -> bool {
        self.mesh.indices.is_empty()
    }

    #[inline]
    fn rel(&self, p: Point2D) -> [f32; 2] {
        [(p.x - self.center.x) as f32, (p.y - self.center.y) as f32]
    }

    fn push_quad(&mut self, a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2], color: [f32; 4]) {
        let base = self.mesh.vertices.len() as u32;
        for pos in [a, b, c, d] {
            self.mesh.vertices.push(Vertex { pos, color });
        }
        self.mesh.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Segmento com espessura em pixels físicos.
    pub fn line(&mut self, a: Point2D, b: Point2D, width_px: f64, color: [f32; 4]) {
        let (ra, rb) = (self.rel(a), self.rel(b));
        let (dx, dy) = (rb[0] - ra[0], rb[1] - ra[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-9 {
            return;
        }
        let half = (width_px * self.meters_per_px * 0.5) as f32;
        let (nx, ny) = (-dy / len * half, dx / len * half);
        self.push_quad(
            [ra[0] + nx, ra[1] + ny],
            [rb[0] + nx, rb[1] + ny],
            [rb[0] - nx, rb[1] - ny],
            [ra[0] - nx, ra[1] - ny],
            color,
        );
    }

    pub fn polyline(&mut self, points: &[Point2D], width_px: f64, color: [f32; 4]) {
        for w in points.windows(2) {
            self.line(w[0], w[1], width_px, color);
        }
    }

    /// Quadrado preenchido centrado em `c` (lado em pixels físicos).
    pub fn square(&mut self, c: Point2D, side_px: f64, color: [f32; 4]) {
        let h = (side_px * self.meters_per_px * 0.5) as f32;
        let r = self.rel(c);
        self.push_quad([r[0] - h, r[1] - h], [r[0] + h, r[1] - h], [r[0] + h, r[1] + h], [r[0] - h, r[1] + h], color);
    }

    /// Círculo preenchido (raio em pixels físicos).
    pub fn disc(&mut self, c: Point2D, radius_px: f64, color: [f32; 4]) {
        const SEG: u32 = 20;
        let r = (radius_px * self.meters_per_px) as f32;
        let center = self.rel(c);
        let base = self.mesh.vertices.len() as u32;
        self.mesh.vertices.push(Vertex { pos: center, color });
        for i in 0..SEG {
            let a = i as f32 / SEG as f32 * std::f32::consts::TAU;
            self.mesh.vertices.push(Vertex { pos: [center[0] + a.cos() * r, center[1] + a.sin() * r], color });
        }
        for i in 0..SEG {
            self.mesh.indices.extend_from_slice(&[base, base + 1 + i, base + 1 + (i + 1) % SEG]);
        }
    }

    /// Disco com anel de contorno (usado em nós e alças).
    pub fn disc_with_ring(&mut self, c: Point2D, radius_px: f64, fill: [f32; 4], ring: [f32; 4]) {
        self.disc(c, radius_px + 1.5, ring);
        self.disc(c, radius_px, fill);
    }

    /// Grade de referência em escala cartográfica: espaçamento "agradável" (1-2-5 × 10^n)
    /// escolhido para manter ≥ 64 px físicos entre linhas, com linhas principais a cada 5ª.
    /// Retorna o espaçamento menor usado (m), para a legenda de escala.
    pub fn reference_grid(&mut self, view: &Aabb2D, physical_px_per_meter: f64) -> f64 {
        let spacing = nice_spacing(64.0 / physical_px_per_meter.max(1e-9));
        let minor = [0.45, 0.47, 0.52, 0.16];
        let major = [0.35, 0.38, 0.45, 0.30];
        let mut emitted = 0;

        let i0 = (view.min.x / spacing).floor() as i64;
        let i1 = (view.max.x / spacing).ceil() as i64;
        for i in i0..=i1 {
            if emitted > 400 {
                break;
            }
            let x = i as f64 * spacing;
            let is_major = i.rem_euclid(5) == 0;
            self.line(Point2D::new(x, view.min.y), Point2D::new(x, view.max.y), if is_major { 1.3 } else { 1.0 }, if is_major { major } else { minor });
            emitted += 1;
        }
        let j0 = (view.min.y / spacing).floor() as i64;
        let j1 = (view.max.y / spacing).ceil() as i64;
        for j in j0..=j1 {
            if emitted > 800 {
                break;
            }
            let y = j as f64 * spacing;
            let is_major = j.rem_euclid(5) == 0;
            self.line(Point2D::new(view.min.x, y), Point2D::new(view.max.x, y), if is_major { 1.3 } else { 1.0 }, if is_major { major } else { minor });
            emitted += 1;
        }
        spacing
    }
}

/// Menor valor da sequência 1-2-5 × 10^n que é ≥ `min_meters`.
pub fn nice_spacing(min_meters: f64) -> f64 {
    let min = min_meters.max(1e-6);
    let exp = min.log10().floor();
    let base = 10f64.powf(exp);
    for m in [1.0, 2.0, 5.0, 10.0] {
        if base * m >= min {
            return base * m;
        }
    }
    base * 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nice_spacing_follows_1_2_5() {
        assert_eq!(nice_spacing(0.9), 1.0);
        assert_eq!(nice_spacing(1.1), 2.0);
        assert_eq!(nice_spacing(3.0), 5.0);
        assert_eq!(nice_spacing(7.0), 10.0);
        assert_eq!(nice_spacing(130.0), 200.0);
    }

    #[test]
    fn line_width_is_in_pixels() {
        let mut o = Overlay::new();
        o.begin(Point2D::new(1000.0, 1000.0), 0.5); // 0.5 m por pixel
        o.line(Point2D::new(1000.0, 1000.0), Point2D::new(1010.0, 1000.0), 4.0, [1.0; 4]);
        let ys: Vec<f32> = o.mesh.vertices.iter().map(|v| v.pos[1]).collect();
        let span = ys.iter().cloned().fold(f32::MIN, f32::max) - ys.iter().cloned().fold(f32::MAX, f32::min);
        assert!((span - 2.0).abs() < 1e-5); // 4 px * 0.5 m/px
    }

    #[test]
    fn begin_reuses_capacity() {
        let mut o = Overlay::new();
        o.begin(Point2D::ZERO, 1.0);
        for i in 0..100 {
            o.disc(Point2D::new(i as f64, 0.0), 5.0, [1.0; 4]);
        }
        let cap = o.mesh.vertices.capacity();
        o.begin(Point2D::ZERO, 1.0);
        assert!(o.is_empty());
        assert_eq!(o.mesh.vertices.capacity(), cap);
    }

    #[test]
    fn grid_is_bounded() {
        let mut o = Overlay::new();
        let view = Aabb2D::new(Point2D::new(-5000.0, -5000.0), Point2D::new(5000.0, 5000.0));
        o.begin(Point2D::ZERO, 10.0);
        let s = o.reference_grid(&view, 0.1);
        assert!(s >= 640.0);
        assert!(o.mesh.vertices.len() / 4 <= 802);
    }
}
