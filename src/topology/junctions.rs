//! Detecção de interseções topológicas a partir da geometria das vias.
//!
//! Decisão de arquitetura: os nós de via continuam sendo **geometria** pertencente à via
//! (edição simples, undo por via). A topologia é um **grafo derivado e explícito**: a
//! função [`detect_junctions`] lê a `RoadNetwork` e produz `Junction`s — pontos onde 2+
//! vias se encontram no mesmo nível, com a posição (via, segmento, t) de cada uma.
//! Nada é dividido nem duplicado na rede; o resultado pode ser recalculado de forma
//! incremental (só para vias tocadas) e alimenta `Intersection` na Fase 3.
//!
//! Vias em níveis verticais diferentes (`RoadNode::level`) **não** formam junção.

use crate::geometry::{segment_intersection, Aabb2D, Point2D, Segment2D, SegmentIntersection};
use crate::infrastructure::{Road, RoadId, RoadNetwork};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JunctionLink {
    pub road: RoadId,
    pub segment: usize,
    pub t: f64,
    /// Índice do nó da via quando a junção cai sobre (ou a menos de `snap` de) um nó.
    pub node_index: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JunctionKind {
    /// Duas vias unidas ponta com ponta (continuação).
    Connection,
    /// Três ou mais ramos, T, ou cruzamento no meio das vias.
    Junction,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Junction {
    pub position: Point2D,
    pub links: Vec<JunctionLink>,
    pub kind: JunctionKind,
}

#[derive(Debug, Clone, Copy)]
pub struct JunctionParams {
    /// Distância máxima (m) para considerar pontas/cruzamentos como o mesmo ponto.
    pub snap_meters: f64,
    /// Espaçamento alvo (m) da polilinha usada para testar cruzamentos entre curvas.
    pub flatten_step_meters: f64,
}

impl Default for JunctionParams {
    fn default() -> Self {
        Self { snap_meters: 1.0, flatten_step_meters: 4.0 }
    }
}

/// Sub-segmento reto de uma via com o mapeamento de volta ao parâmetro Bézier.
struct Piece {
    seg: Segment2D,
    segment: usize,
    t0: f64,
    t1: f64,
}

fn flatten(road: &Road, step: f64) -> Vec<Piece> {
    let mut out = Vec::new();
    for s in 0..road.segment_count() {
        let Some(curve) = road.segment_curve(s) else { continue };
        let len = curve.approximate_length(16);
        let n = ((len / step).ceil() as usize).clamp(4, 512);
        let mut prev = curve.evaluate(0.0);
        for i in 1..=n {
            let t1 = i as f64 / n as f64;
            let cur = curve.evaluate(t1);
            out.push(Piece {
                seg: Segment2D::new(prev, cur),
                segment: s,
                t0: (i - 1) as f64 / n as f64,
                t1,
            });
            prev = cur;
        }
    }
    out
}

fn node_near(road: &Road, pos: Point2D, snap: f64) -> Option<usize> {
    road.nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.position.distance_to(pos) <= snap)
        .min_by(|a, b| {
            a.1.position
                .distance_to(pos)
                .partial_cmp(&b.1.position.distance_to(pos))
                .unwrap()
        })
        .map(|(i, _)| i)
}

struct Candidate {
    pos: Point2D,
    links: [JunctionLink; 2],
}

fn same_level(a: &Road, la: &JunctionLink, b: &Road, lb: &JunctionLink) -> bool {
    a.level_at(la.segment, la.t) == b.level_at(lb.segment, lb.t)
}

pub fn detect_junctions(net: &RoadNetwork, params: JunctionParams) -> Vec<Junction> {
    let snap = params.snap_meters.max(1e-6);
    let roads = net.roads();
    let boxes: Vec<Option<Aabb2D>> = roads.iter().map(|r| r.bounding_box()).collect();
    let pieces: Vec<Vec<Piece>> = roads.iter().map(|r| flatten(r, params.flatten_step_meters)).collect();

    let mut candidates: Vec<Candidate> = Vec::new();

    for i in 0..roads.len() {
        for j in (i + 1)..roads.len() {
            let (Some(bi), Some(bj)) = (boxes[i], boxes[j]) else { continue };
            if !bi.expand(snap).intersects(&bj) {
                continue;
            }
            let (ra, rb) = (&roads[i], &roads[j]);

            // 1) Cruzamentos entre as polilinhas achatadas.
            for pa in &pieces[i] {
                let ba = pa.seg.bounding_box().expand(snap);
                for pb in &pieces[j] {
                    if !ba.intersects(&pb.seg.bounding_box()) {
                        continue;
                    }
                    let hit = match segment_intersection(pa.seg, pb.seg) {
                        SegmentIntersection::Point(p) => Some(p),
                        _ => None,
                    };
                    if let Some(p) = hit {
                        let ta = pa.t0 + (pa.t1 - pa.t0) * pa.seg.start.distance_to(p) / pa.seg.length().max(1e-12);
                        let tb = pb.t0 + (pb.t1 - pb.t0) * pb.seg.start.distance_to(p) / pb.seg.length().max(1e-12);
                        let la = JunctionLink { road: ra.id, segment: pa.segment, t: ta, node_index: node_near(ra, p, snap) };
                        let lb = JunctionLink { road: rb.id, segment: pb.segment, t: tb, node_index: node_near(rb, p, snap) };
                        if same_level(ra, &la, rb, &lb) {
                            candidates.push(Candidate { pos: p, links: [la, lb] });
                        }
                    }
                }
            }

            // 2) Pontas que encostam (a menos de `snap`) na outra via: conexões e T.
            for (from, to) in [(ra, rb), (rb, ra)] {
                for end_idx in [0, from.nodes.len().saturating_sub(1)] {
                    let end = from.nodes[end_idx].position;
                    let Some((seg, t, pt, d)) = to.closest_point(end) else { continue };
                    if d > snap {
                        continue;
                    }
                    let seg_from = if end_idx == 0 { 0 } else { from.segment_count() - 1 };
                    let t_from = if end_idx == 0 { 0.0 } else { 1.0 };
                    let lf = JunctionLink { road: from.id, segment: seg_from, t: t_from, node_index: Some(end_idx) };
                    let lt = JunctionLink { road: to.id, segment: seg, t, node_index: node_near(to, pt, snap) };
                    if same_level(from, &lf, to, &lt) {
                        candidates.push(Candidate { pos: end, links: [lf, lt] });
                    }
                }
            }
        }
    }

    // Agrupa candidatos próximos em uma única junção (um link por via).
    let mut junctions: Vec<Junction> = Vec::new();
    for c in candidates {
        let slot = junctions.iter_mut().find(|j| j.position.distance_to(c.pos) <= snap);
        let target = match slot {
            Some(j) => j,
            None => {
                junctions.push(Junction { position: c.pos, links: Vec::new(), kind: JunctionKind::Junction });
                junctions.last_mut().unwrap()
            }
        };
        for l in c.links {
            if !target.links.iter().any(|e| e.road == l.road) {
                target.links.push(l);
            }
        }
    }

    for j in &mut junctions {
        let all_ends = j.links.iter().all(|l| {
            roads
                .iter()
                .find(|r| r.id == l.road)
                .map(|r| l.node_index.is_some_and(|k| k == 0 || k + 1 == r.nodes.len()))
                .unwrap_or(false)
        });
        j.kind = if j.links.len() == 2 && all_ends { JunctionKind::Connection } else { JunctionKind::Junction };
    }
    junctions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::{RoadCategory, RoadProperties};

    fn p(x: f64, y: f64) -> Point2D {
        Point2D::new(x, y)
    }
    fn props() -> RoadProperties {
        RoadProperties::from_category("T", RoadCategory::Local)
    }
    fn add(net: &mut RoadNetwork, pts: &[Point2D]) -> RoadId {
        net.add_road_from_positions(pts, props(), false).unwrap()
    }

    #[test]
    fn x_crossing_is_one_junction_with_two_links() {
        let mut net = RoadNetwork::new();
        add(&mut net, &[p(-50.0, 0.0), p(50.0, 0.0)]);
        add(&mut net, &[p(0.0, -50.0), p(0.0, 50.0)]);
        let js = detect_junctions(&net, JunctionParams::default());
        assert_eq!(js.len(), 1);
        assert_eq!(js[0].links.len(), 2);
        assert_eq!(js[0].kind, JunctionKind::Junction);
        assert!(js[0].position.distance_to(p(0.0, 0.0)) < 0.5);
        assert!(js[0].links.iter().all(|l| (l.t - 0.5).abs() < 0.05));
    }

    #[test]
    fn t_junction_from_endpoint_touching_mid_road() {
        let mut net = RoadNetwork::new();
        add(&mut net, &[p(-50.0, 0.0), p(50.0, 0.0)]);
        add(&mut net, &[p(0.0, 0.3), p(0.0, 60.0)]); // ponta a 0,3 m da outra via
        let js = detect_junctions(&net, JunctionParams::default());
        assert_eq!(js.len(), 1);
        assert_eq!(js[0].kind, JunctionKind::Junction);
    }

    #[test]
    fn end_to_end_is_a_connection() {
        let mut net = RoadNetwork::new();
        add(&mut net, &[p(0.0, 0.0), p(100.0, 0.0)]);
        add(&mut net, &[p(100.0, 0.0), p(200.0, 50.0)]);
        let js = detect_junctions(&net, JunctionParams::default());
        assert_eq!(js.len(), 1);
        assert_eq!(js[0].kind, JunctionKind::Connection);
        assert!(js[0].links.iter().all(|l| l.node_index.is_some()));
    }

    #[test]
    fn four_way_cluster_merges_into_one_junction() {
        let mut net = RoadNetwork::new();
        add(&mut net, &[p(-50.0, 0.0), p(0.0, 0.0)]);
        add(&mut net, &[p(0.0, 0.0), p(50.0, 0.0)]);
        add(&mut net, &[p(0.0, 0.0), p(0.0, 50.0)]);
        add(&mut net, &[p(0.0, -50.0), p(0.0, 0.0)]);
        let js = detect_junctions(&net, JunctionParams::default());
        assert_eq!(js.len(), 1);
        assert_eq!(js[0].links.len(), 4);
    }

    #[test]
    fn grade_separated_roads_do_not_form_a_junction() {
        let mut net = RoadNetwork::new();
        add(&mut net, &[p(-50.0, 0.0), p(50.0, 0.0)]);
        let over = add(&mut net, &[p(0.0, -50.0), p(0.0, 50.0)]);
        for n in &mut net.find_road_mut(over).unwrap().nodes {
            n.level = 1;
        }
        assert!(detect_junctions(&net, JunctionParams::default()).is_empty());
    }

    #[test]
    fn disjoint_and_parallel_roads_have_no_junction() {
        let mut net = RoadNetwork::new();
        add(&mut net, &[p(0.0, 0.0), p(100.0, 0.0)]);
        add(&mut net, &[p(0.0, 10.0), p(100.0, 10.0)]);
        add(&mut net, &[p(500.0, 500.0), p(600.0, 500.0)]);
        assert!(detect_junctions(&net, JunctionParams::default()).is_empty());
    }

    #[test]
    fn curved_roads_cross_correctly() {
        let mut net = RoadNetwork::new();
        net.add_road_from_positions(&[p(0.0, 0.0), p(100.0, 80.0), p(200.0, 0.0)], props(), true).unwrap();
        net.add_road_from_positions(&[p(100.0, -50.0), p(100.0, 150.0)], props(), false).unwrap();
        let js = detect_junctions(&net, JunctionParams::default());
        assert_eq!(js.len(), 1);
        assert!(js[0].position.x > 95.0 && js[0].position.x < 105.0);
    }
}
