use super::point::{Aabb2D, Point2D};
use serde::{Deserialize, Serialize};

/// Segmento de reta entre dois pontos em coordenadas do mundo (`f64`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Segment2D {
    pub start: Point2D,
    pub end: Point2D,
}

impl Segment2D {
    #[inline]
    pub const fn new(start: Point2D, end: Point2D) -> Self {
        Self { start, end }
    }

    #[inline]
    pub fn length(&self) -> f64 {
        self.start.distance_to(self.end)
    }

    #[inline]
    pub fn evaluate(&self, t: f64) -> Point2D {
        self.start.lerp(self.end, t)
    }

    #[inline]
    pub fn bounding_box(&self) -> Aabb2D {
        Aabb2D::new(self.start, self.end)
    }
}

/// Curva cúbica de Bézier definida por quatro pontos de controle em metros (`f64`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CubicBezier2D {
    pub p0: Point2D,
    pub p1: Point2D,
    pub p2: Point2D,
    pub p3: Point2D,
}

impl CubicBezier2D {
    #[inline]
    pub const fn new(p0: Point2D, p1: Point2D, p2: Point2D, p3: Point2D) -> Self {
        Self { p0, p1, p2, p3 }
    }

    /// Constrói uma curva linearmente equivalente ao segmento `start -> end`.
    #[inline]
    pub fn from_segment(start: Point2D, end: Point2D) -> Self {
        Self {
            p0: start,
            p1: start.lerp(end, 1.0 / 3.0),
            p2: start.lerp(end, 2.0 / 3.0),
            p3: end,
        }
    }

    /// Avalia a curva no parâmetro `t` em `[0.0, 1.0]`.
    #[inline]
    pub fn evaluate(&self, t: f64) -> Point2D {
        let u = 1.0 - t;
        let uu = u * u;
        let tt = t * t;
        let uuu = uu * u;
        let ttt = tt * t;

        self.p0 * uuu
            + self.p1 * (3.0 * uu * t)
            + self.p2 * (3.0 * u * tt)
            + self.p3 * ttt
    }

    /// Primeira derivada da curva em `t`.
    #[inline]
    pub fn derivative(&self, t: f64) -> Point2D {
        let u = 1.0 - t;
        (self.p1 - self.p0) * (3.0 * u * u)
            + (self.p2 - self.p1) * (6.0 * u * t)
            + (self.p3 - self.p2) * (3.0 * t * t)
    }

    /// Vetor tangente unitário em `t` (com fallback para a corda caso a derivada seja nula).
    pub fn tangent(&self, t: f64) -> Option<Point2D> {
        self.derivative(t)
            .normalized()
            .or_else(|| (self.p3 - self.p0).normalized())
    }

    /// Vetor normal unitário à esquerda da curva em `t`.
    pub fn normal(&self, t: f64) -> Option<Point2D> {
        self.tangent(t).map(|tan| tan.perpendicular())
    }

    /// Divide a curva em duas subcurvas cúbicas no parâmetro `t` via algoritmo de De Casteljau.
    pub fn split(&self, t: f64) -> (Self, Self) {
        let q0 = self.p0.lerp(self.p1, t);
        let q1 = self.p1.lerp(self.p2, t);
        let q2 = self.p2.lerp(self.p3, t);

        let r0 = q0.lerp(q1, t);
        let r1 = q1.lerp(q2, t);
        let mid = r0.lerp(r1, t);

        (
            Self::new(self.p0, q0, r0, mid),
            Self::new(mid, r1, q2, self.p3),
        )
    }

    /// Amostragem uniforme em `steps` segmentos (`steps + 1` pontos).
    pub fn sample_uniform(&self, steps: usize) -> Vec<Point2D> {
        let count = steps.max(1);
        (0..=count)
            .map(|i| self.evaluate(i as f64 / count as f64))
            .collect()
    }

    /// Amostragem adaptativa guiada por tolerância geométrica máxima em metros.
    pub fn sample_adaptive(&self, tolerance_meters: f64) -> Vec<Point2D> {
        let tol = tolerance_meters.max(1e-4);
        let mut points = vec![self.p0];
        self.flatten_recursive(tol, 0, &mut points);
        points
    }

    fn flatten_recursive(&self, tolerance: f64, depth: u8, out: &mut Vec<Point2D>) {
        const MAX_DEPTH: u8 = 10;
        let chord = self.p3 - self.p0;
        let chord_len_sq = chord.length_squared();

        let flatness = if chord_len_sq <= 1e-12 {
            self.p1
                .distance_to(self.p0)
                .max(self.p2.distance_to(self.p0))
        } else {
            let chord_len = chord_len_sq.sqrt();
            let d1 = (self.p1 - self.p0).perp_dot(chord).abs() / chord_len;
            let d2 = (self.p2 - self.p0).perp_dot(chord).abs() / chord_len;
            d1.max(d2)
        };

        if flatness <= tolerance || depth >= MAX_DEPTH {
            out.push(self.p3);
        } else {
            let (left, right) = self.split(0.5);
            left.flatten_recursive(tolerance, depth + 1, out);
            right.flatten_recursive(tolerance, depth + 1, out);
        }
    }

    pub fn approximate_length(&self, steps: usize) -> f64 {
        let pts = self.sample_uniform(steps);
        pts.windows(2).map(|w| w[0].distance_to(w[1])).sum()
    }

    pub fn bounding_box(&self) -> Aabb2D {
        Aabb2D::from_points([self.p0, self.p1, self.p2, self.p3])
            .expect("4 pontos sempre produzem AABB válida")
    }

    /// Retorna `(t, ponto_na_curva, distancia)` aproximado para o ponto mais próximo.
    pub fn closest_point(&self, target: Point2D, steps: usize) -> (f64, Point2D, f64) {
        let count = steps.max(4);
        let mut best_t = 0.0;
        let mut best_pt = self.p0;
        let mut best_dist_sq = target.distance_squared_to(self.p0);

        for i in 1..=count {
            let t = i as f64 / count as f64;
            let pt = self.evaluate(t);
            let d_sq = target.distance_squared_to(pt);
            if d_sq < best_dist_sq {
                best_dist_sq = d_sq;
                best_t = t;
                best_pt = pt;
            }
        }

        // Refinamento local por busca ternária ao redor do melhor t discreto
        let step = 1.0 / count as f64;
        let mut lo = (best_t - step).max(0.0);
        let mut hi = (best_t + step).min(1.0);
        for _ in 0..12 {
            let m1 = lo + (hi - lo) / 3.0;
            let m2 = hi - (hi - lo) / 3.0;
            let d1 = target.distance_squared_to(self.evaluate(m1));
            let d2 = target.distance_squared_to(self.evaluate(m2));
            if d1 < d2 {
                hi = m2;
            } else {
                lo = m1;
            }
        }

        let refined_t = (lo + hi) * 0.5;
        let refined_pt = self.evaluate(refined_t);
        let refined_dist_sq = target.distance_squared_to(refined_pt);
        if refined_dist_sq < best_dist_sq {
            (refined_t, refined_pt, refined_dist_sq.sqrt())
        } else {
            (best_t, best_pt, best_dist_sq.sqrt())
        }
    }
}
