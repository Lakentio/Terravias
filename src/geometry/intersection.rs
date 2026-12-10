use super::curve::Segment2D;
use super::point::Point2D;

/// Resultado da interseção geométrica entre dois segmentos 2D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SegmentIntersection {
    None,
    Point(Point2D),
    CollinearOverlap,
}

/// Tolerância relativa (adimensional) usada nos testes de paralelismo/colinearidade.
/// Produtos vetoriais crescem com o quadrado do comprimento, então a comparação é
/// normalizada pelos comprimentos dos segmentos (seno do ângulo / distância em metros).
const REL_EPS: f64 = 1e-9;
/// Tolerância absoluta em metros para considerar dois pontos coincidentes.
const POINT_EPS_M: f64 = 1e-6;

/// Calcula a interseção entre dois segmentos `a` e `b`.
///
/// Robusta a coordenadas regionais (10^4–10^5 m): os testes usam tolerâncias
/// relativas aos comprimentos dos segmentos, e segmentos degenerados (pontos)
/// são tratados explicitamente.
pub fn segment_intersection(a: Segment2D, b: Segment2D) -> SegmentIntersection {
    let r = a.end - a.start;
    let s = b.end - b.start;
    let r_len = r.length();
    let s_len = s.length();

    // Casos degenerados: um ou ambos os segmentos são pontos.
    if r_len <= POINT_EPS_M && s_len <= POINT_EPS_M {
        return if a.start.distance_to(b.start) <= POINT_EPS_M {
            SegmentIntersection::Point(a.start)
        } else {
            SegmentIntersection::None
        };
    }
    if r_len <= POINT_EPS_M {
        let (d, _, _) = super::intersection::point_to_segment_distance(a.start, b);
        return if d <= POINT_EPS_M { SegmentIntersection::Point(a.start) } else { SegmentIntersection::None };
    }
    if s_len <= POINT_EPS_M {
        let (d, _, _) = super::intersection::point_to_segment_distance(b.start, a);
        return if d <= POINT_EPS_M { SegmentIntersection::Point(b.start) } else { SegmentIntersection::None };
    }

    let rxs = r.perp_dot(s);
    let q_minus_p = b.start - a.start;
    let qpxr = q_minus_p.perp_dot(r);

    // sin(ângulo) entre os segmentos e distância perpendicular de b.start à reta de a (m).
    let sin_angle = rxs.abs() / (r_len * s_len);
    let perp_dist = qpxr.abs() / r_len;

    if sin_angle < REL_EPS {
        if perp_dist <= POINT_EPS_M {
            // Colineares: sobreposição de intervalos em t (parâmetro de `a`).
            let r_len_sq = r.length_squared();
            let t0 = q_minus_p.dot(r) / r_len_sq;
            let t1 = (b.end - a.start).dot(r) / r_len_sq;
            let (tmin, tmax) = if t0 <= t1 { (t0, t1) } else { (t1, t0) };
            let eps_t = POINT_EPS_M / r_len;
            if tmax >= -eps_t && tmin <= 1.0 + eps_t {
                // Tocar apenas em uma extremidade é um ponto, não uma sobreposição.
                if (tmax - 0.0).abs() <= eps_t {
                    return SegmentIntersection::Point(a.start);
                }
                if (tmin - 1.0).abs() <= eps_t {
                    return SegmentIntersection::Point(a.end);
                }
                return SegmentIntersection::CollinearOverlap;
            }
        }
        return SegmentIntersection::None;
    }

    let t = q_minus_p.perp_dot(s) / rxs;
    let u = qpxr / rxs;
    let eps_t = POINT_EPS_M / r_len;
    let eps_u = POINT_EPS_M / s_len;

    if (-eps_t..=1.0 + eps_t).contains(&t) && (-eps_u..=1.0 + eps_u).contains(&u) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(ax: f64, ay: f64, bx: f64, by: f64) -> Segment2D {
        Segment2D::new(Point2D::new(ax, ay), Point2D::new(bx, by))
    }

    #[test]
    fn crossing_segments_give_point() {
        let r = segment_intersection(seg(0.0, 0.0, 10.0, 10.0), seg(0.0, 10.0, 10.0, 0.0));
        match r {
            SegmentIntersection::Point(p) => assert!(p.distance_to(Point2D::new(5.0, 5.0)) < 1e-9),
            other => panic!("esperado Point, obtido {other:?}"),
        }
    }

    #[test]
    fn parallel_disjoint_is_none() {
        assert_eq!(segment_intersection(seg(0.0, 0.0, 10.0, 0.0), seg(0.0, 1.0, 10.0, 1.0)), SegmentIntersection::None);
    }

    #[test]
    fn collinear_overlap_detected() {
        assert_eq!(
            segment_intersection(seg(0.0, 0.0, 10.0, 0.0), seg(5.0, 0.0, 15.0, 0.0)),
            SegmentIntersection::CollinearOverlap
        );
    }

    #[test]
    fn collinear_touching_end_is_point() {
        match segment_intersection(seg(0.0, 0.0, 10.0, 0.0), seg(10.0, 0.0, 20.0, 0.0)) {
            SegmentIntersection::Point(p) => assert!(p.distance_to(Point2D::new(10.0, 0.0)) < 1e-9),
            other => panic!("esperado Point, obtido {other:?}"),
        }
    }

    #[test]
    fn collinear_detected_at_regional_coordinates() {
        // Offset de 80 km: com EPS absoluto 1e-9 sobre produto vetorial isso falhava.
        let o = 80_000.0;
        let a = seg(o, o, o + 1000.0, o + 500.0);
        let b = seg(o + 400.0, o + 200.0, o + 1400.0, o + 700.0);
        assert_eq!(segment_intersection(a, b), SegmentIntersection::CollinearOverlap);
    }

    #[test]
    fn crossing_at_regional_coordinates() {
        let o = 95_000.0;
        match segment_intersection(seg(o, o, o + 100.0, o + 100.0), seg(o, o + 100.0, o + 100.0, o)) {
            SegmentIntersection::Point(p) => assert!(p.distance_to(Point2D::new(o + 50.0, o + 50.0)) < 1e-6),
            other => panic!("esperado Point, obtido {other:?}"),
        }
    }

    #[test]
    fn degenerate_point_on_segment() {
        match segment_intersection(seg(5.0, 0.0, 5.0, 0.0), seg(0.0, 0.0, 10.0, 0.0)) {
            SegmentIntersection::Point(p) => assert!(p.distance_to(Point2D::new(5.0, 0.0)) < 1e-9),
            other => panic!("esperado Point, obtido {other:?}"),
        }
        assert_eq!(segment_intersection(seg(5.0, 1.0, 5.0, 1.0), seg(0.0, 0.0, 10.0, 0.0)), SegmentIntersection::None);
    }
}
