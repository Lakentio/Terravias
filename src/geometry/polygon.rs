use super::point::{Aabb2D, Point2D};
use serde::{Deserialize, Serialize};

/// Polígono vetorial 2D com contorno exterior e furos opcionais em coordenadas do mundo (`f64`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Polygon2D {
    pub exterior: Vec<Point2D>,
    pub holes: Vec<Vec<Point2D>>,
}

impl Polygon2D {
    pub fn new(exterior: Vec<Point2D>) -> Self {
        Self {
            exterior,
            holes: Vec::new(),
        }
    }

    pub fn with_holes(exterior: Vec<Point2D>, holes: Vec<Vec<Point2D>>) -> Self {
        Self { exterior, holes }
    }

    /// Cria um retângulo orientado pelo ângulo `rotation_rad` em torno do centro.
    pub fn rectangle(center: Point2D, width: f64, height: f64, rotation_rad: f64) -> Self {
        let hw = width * 0.5;
        let hh = height * 0.5;
        let (sin, cos) = rotation_rad.sin_cos();

        let corners = [
            Point2D::new(-hw, -hh),
            Point2D::new(hw, -hh),
            Point2D::new(hw, hh),
            Point2D::new(-hw, hh),
        ];

        let exterior = corners
            .into_iter()
            .map(|c| {
                Point2D::new(
                    center.x + c.x * cos - c.y * sin,
                    center.y + c.x * sin + c.y * cos,
                )
            })
            .collect();

        Self::new(exterior)
    }

    pub fn is_valid(&self) -> bool {
        self.exterior.len() >= 3
    }

    /// Calcula a área total em m², subtraindo eventuais furos.
    pub fn area(&self) -> f64 {
        let outer = ring_signed_area(&self.exterior).abs();
        let holes_area: f64 = self
            .holes
            .iter()
            .map(|ring| ring_signed_area(ring).abs())
            .sum();
        (outer - holes_area).max(0.0)
    }

    pub fn bounding_box(&self) -> Option<Aabb2D> {
        Aabb2D::from_points(self.exterior.iter().copied())
    }

    /// Verifica se o ponto está contido no polígono (considerando furos).
    pub fn contains_point(&self, p: Point2D) -> bool {
        if !point_in_ring(p, &self.exterior) {
            return false;
        }
        !self.holes.iter().any(|hole| point_in_ring(p, hole))
    }
}

fn ring_signed_area(ring: &[Point2D]) -> f64 {
    if ring.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        sum += a.perp_dot(b);
    }
    sum * 0.5
}

fn point_in_ring(p: Point2D, ring: &[Point2D]) -> bool {
    if ring.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let pi = ring[i];
        let pj = ring[j];
        let intersects = (pi.y > p.y) != (pj.y > p.y)
            && p.x < (pj.x - pi.x) * (p.y - pi.y) / (pj.y - pi.y) + pi.x;
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}
