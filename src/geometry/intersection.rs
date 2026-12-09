use super::curve::Segment2D;
use super::point::Point2D;

/// Resultado da interseção geométrica entre dois segmentos 2D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SegmentIntersection {
    None,
    Point(Point2D),
    CollinearOverlap,
}

/// Calcula a interseção entre dois segmentos `a` e `b`.
pub fn segment_intersection(a: Segment2D, b: Segment2D) -> SegmentIntersection {
    const EPS: f64 = 1e-9;

    let r = a.end - a.start;
    let s = b.end - b.start;
    let rxs = r.perp_dot(s);
    let q_minus_p = b.start - a.start;
    let qpxr = q_minus_p.perp_dot(r);

    if rxs.abs() < EPS {
        if qpxr.abs() < EPS {
            // Segmentos colineares: checa sobreposição de intervalos
            let r_len_sq = r.length_squared();
            if r_len_sq < EPS {
                return if a.start.distance_squared_to(b.start) < EPS {
                    SegmentIntersection::Point(a.start)
                } else {
                    SegmentIntersection::None
                };
            }
            let t0 = q_minus_p.dot(r) / r_len_sq;
            let t1 = (b.end - a.start).dot(r) / r_len_sq;
            let (tmin, tmax) = if t0 <= t1 { (t0, t1) } else { (t1, t0) };
            if tmax >= -EPS && tmin <= 1.0 + EPS {
                return SegmentIntersection::CollinearOverlap;
            }
        }
        return SegmentIntersection::None;
    }

    let t = q_minus_p.perp_dot(s) / rxs;
    let u = qpxr / rxs;

    if (-EPS..=1.0 + EPS).contains(&t) && (-EPS..=1.0 + EPS).contains(&u) {
        SegmentIntersection::Point(a.evaluate(t.clamp(0.0, 1.0)))
    } else {
        SegmentIntersection::None
    }
}

/// Calcula a menor distância de um ponto `p` a um segmento `seg`, retornando
/// `(distancia, ponto_projetado, parametro_t)`.
pub fn point_to_segment_distance(p: Point2D, seg: Segment2D) -> (f64, Point2D, f64) {
    let ab = seg.end - seg.start;
    let len_sq = ab.length_squared();
    if len_sq <= 1e-12 {
        return (p.distance_to(seg.start), seg.start, 0.0);
    }

    let t = ((p - seg.start).dot(ab) / len_sq).clamp(0.0, 1.0);
    let projected = seg.evaluate(t);
    (p.distance_to(projected), projected, t)
}
