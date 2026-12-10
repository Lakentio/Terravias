//! Tesselação vetorial (via `lyon`) de vias, polígonos e traços.
//!
//! Tudo é produzido em **espaço local**: pontos `f64` do mundo são subtraídos de uma origem
//! `f64` e só então convertidos para `f32` (ver `tess_cache`).

use super::tess_cache::{to_local_f32, tolerance_for_lod};
use super::vertex::{MeshData, Vertex};
use crate::geometry::{Point2D, Polygon2D};
use crate::infrastructure::Road;
use lyon::math::point;
use lyon::path::Path;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, LineCap, LineJoin, StrokeOptions,
    StrokeTessellator, StrokeVertex, VertexBuffers,
};

/// Espessura mínima desejada na tela (pixels lógicos) para vias muito pequenas.
pub const MIN_ROAD_PX: f64 = 2.2;
/// Borda (casing) de cada lado da via, em metros.
pub const CASING_EXTRA_M: f64 = 0.7;

fn finish(buffers: VertexBuffers<Vertex, u32>) -> MeshData {
    MeshData { vertices: buffers.vertices, indices: buffers.indices }
}

fn polyline_path(points: &[[f32; 2]], closed: bool) -> Path {
    let mut b = Path::builder();
    if let Some(first) = points.first() {
        b.begin(point(first[0], first[1]));
        for p in &points[1..] {
            b.line_to(point(p[0], p[1]));
        }
        b.end(closed);
    }
    b.build()
}

/// Traço de espessura constante ao longo de uma polilinha local.
pub fn stroke_polyline(
    local: &[[f32; 2]],
    width_m: f32,
    color: [f32; 4],
    cap: LineCap,
    closed: bool,
    tolerance_m: f32,
) -> MeshData {
    if local.len() < 2 || width_m <= 0.0 {
        return MeshData::default();
    }
    let path = polyline_path(local, closed);
    let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
    let opts = StrokeOptions::default()
        .with_line_width(width_m)
        .with_line_cap(cap)
        .with_line_join(LineJoin::Round)
        .with_tolerance(tolerance_m.max(0.005));
    let _ = StrokeTessellator::new().tessellate_path(
        &path,
        &opts,
        &mut BuffersBuilder::new(&mut buffers, |v: StrokeVertex| Vertex { pos: v.position().to_array(), color }),
    );
    finish(buffers)
}

/// Preenche um polígono (com furos, regra even-odd) em espaço local de `origin`.
pub fn fill_polygon(origin: Point2D, poly: &Polygon2D, color: [f32; 4], tolerance_m: f32) -> MeshData {
    if !poly.is_valid() {
        return MeshData::default();
    }
    let mut b = Path::builder();
    for ring in std::iter::once(&poly.exterior).chain(poly.holes.iter()) {
        let local = to_local_f32(origin, ring);
        if local.len() < 3 {
            continue;
        }
        b.begin(point(local[0][0], local[0][1]));
        for p in &local[1..] {
            b.line_to(point(p[0], p[1]));
        }
        b.end(true);
    }
    let path = b.build();
    let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
    let opts = FillOptions::default().with_fill_rule(FillRule::EvenOdd).with_tolerance(tolerance_m.max(0.005));
    let _ = FillTessellator::new().tessellate_path(
        &path,
        &opts,
        &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| Vertex { pos: v.position().to_array(), color }),
    );
    finish(buffers)
}

/// Contorno fechado de um polígono (apenas o anel externo).
pub fn outline_polygon(origin: Point2D, poly: &Polygon2D, width_m: f32, color: [f32; 4]) -> MeshData {
    let local = to_local_f32(origin, &poly.exterior);
    stroke_polyline(&local, width_m, color, LineCap::Butt, true, 0.05)
}

/// Malhas de uma via, separadas por camada de desenho (todas as bordas são pintadas antes de
/// todos os leitos, para que cruzamentos se unam sem costuras).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoadMeshes {
    pub casing: MeshData,
    pub fill: MeshData,
    pub center: MeshData,
}

/// Tesselação de uma via para um degrau de LOD.
/// A largura mínima em pixels é derivada do próprio LOD (`tol ≈ 0.35 / px_por_metro`),
/// então o resultado é função só de `(via, lod)` e pode ser cacheado.
pub fn tessellate_road(road: &Road, origin: Point2D, centerline: &[Point2D], lod: u8) -> RoadMeshes {
    let tol = tolerance_for_lod(lod);
    let px_per_m = 0.35 / tol.max(1e-6);
    let min_width_m = MIN_ROAD_PX / px_per_m;
    let width = road.properties.width_meters.max(min_width_m);
    let casing_width = width + 2.0 * CASING_EXTRA_M.max(0.8 / px_per_m);

    let local = to_local_f32(origin, centerline);
    let tess_tol = (tol * 0.5) as f32;
    let cat = &road.properties.category;

    let casing = stroke_polyline(&local, casing_width as f32, cat.casing_color(), LineCap::Round, false, tess_tol);
    let fill = stroke_polyline(&local, width as f32, cat.fill_color(), LineCap::Round, false, tess_tol);
    // Marcação central só quando a via tem largura suficiente na tela.
    let center = if width * px_per_m >= 7.0 {
        let w = (1.0 / px_per_m).max(0.15);
        stroke_polyline(&local, w as f32, cat.centerline_color(), LineCap::Butt, false, tess_tol)
    } else {
        MeshData::default()
    };
    RoadMeshes { casing, fill, center }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::{RoadCategory, RoadNetwork, RoadProperties};

    fn road(cat: RoadCategory) -> Road {
        let mut net = RoadNetwork::new();
        let id = net
            .add_road_from_positions(
                &[Point2D::new(80_000.0, 90_000.0), Point2D::new(80_100.0, 90_050.0), Point2D::new(80_200.0, 90_000.0)],
                RoadProperties::from_category("T", cat),
                true,
            )
            .unwrap();
        net.find_road(id).unwrap().clone()
    }

    fn bounds(m: &MeshData) -> ([f32; 2], [f32; 2]) {
        let mut lo = [f32::MAX; 2];
        let mut hi = [f32::MIN; 2];
        for v in &m.vertices {
            for k in 0..2 {
                lo[k] = lo[k].min(v.pos[k]);
                hi[k] = hi[k].max(v.pos[k]);
            }
        }
        (lo, hi)
    }

    #[test]
    fn road_mesh_is_local_and_valid() {
        let r = road(RoadCategory::Avenue);
        let cl = r.sample_centerline(0.05);
        let m = tessellate_road(&r, cl[0], &cl, 2);
        assert!(!m.casing.is_empty() && !m.fill.is_empty());
        assert!(m.fill.indices.iter().all(|&i| (i as usize) < m.fill.vertices.len()));
        assert_eq!(m.fill.indices.len() % 3, 0);
        // Coordenadas locais pequenas (<= extensão da via), apesar do mundo estar a ~100 km.
        let (lo, hi) = bounds(&m.fill);
        assert!(lo[0] > -20.0 && hi[0] < 230.0, "{lo:?} {hi:?}");
    }

    #[test]
    fn casing_is_wider_than_fill() {
        let r = road(RoadCategory::Avenue);
        let cl = r.sample_centerline(0.05);
        let m = tessellate_road(&r, cl[0], &cl, 0);
        let (cl_lo, cl_hi) = bounds(&m.casing);
        let (fl_lo, fl_hi) = bounds(&m.fill);
        assert!(cl_hi[1] - cl_lo[1] > fl_hi[1] - fl_lo[1]);
    }

    #[test]
    fn thin_roads_get_minimum_pixel_width_at_far_lod() {
        let r = road(RoadCategory::Cycleway); // 3 m
        let cl = r.sample_centerline(8.0);
        let far = tessellate_road(&r, cl[0], &cl, 9); // tol ~10 m → ~0.034 px/m
        let near = tessellate_road(&r, cl[0], &cl, 0);
        let (flo, fhi) = bounds(&far.fill);
        let (nlo, nhi) = bounds(&near.fill);
        // A largura efetiva (em metros) no LOD distante é bem maior que a real.
        assert!((fhi[1] - flo[1]) > (nhi[1] - nlo[1]));
    }

    #[test]
    fn centerline_only_on_wide_roads() {
        let wide = road(RoadCategory::Boulevard);
        let thin = road(RoadCategory::Cycleway);
        let cw = wide.sample_centerline(0.05);
        let ct = thin.sample_centerline(1.3);
        // Perto (LOD 0) a via larga mostra o eixo; longe (LOD 6, ~0.27 px/m) a via fina não.
        assert!(!tessellate_road(&wide, cw[0], &cw, 0).center.is_empty());
        assert!(tessellate_road(&thin, ct[0], &ct, 6).center.is_empty());
    }

    #[test]
    fn polygon_with_hole_fills_less_than_without() {
        let o = Point2D::new(100.0, 100.0);
        let outer = Polygon2D::rectangle(o, 100.0, 100.0, 0.0);
        let hole = Polygon2D::rectangle(o, 40.0, 40.0, 0.0).exterior;
        let with = Polygon2D::with_holes(outer.exterior.clone(), vec![hole]);
        let area = |m: &MeshData| -> f32 {
            m.indices
                .chunks(3)
                .map(|t| {
                    let (a, b, c) = (m.vertices[t[0] as usize].pos, m.vertices[t[1] as usize].pos, m.vertices[t[2] as usize].pos);
                    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() * 0.5
                })
                .sum()
        };
        let a_full = area(&fill_polygon(o, &outer, [1.0; 4], 0.05));
        let a_hole = area(&fill_polygon(o, &with, [1.0; 4], 0.05));
        assert!((a_full - 10_000.0).abs() < 1.0, "{a_full}");
        assert!((a_hole - 8_400.0).abs() < 1.0, "{a_hole}");
    }

    #[test]
    fn degenerate_inputs_yield_empty_meshes() {
        assert!(stroke_polyline(&[[0.0, 0.0]], 1.0, [1.0; 4], LineCap::Butt, false, 0.1).is_empty());
        let bad = Polygon2D::new(vec![Point2D::ZERO, Point2D::new(1.0, 0.0)]);
        assert!(fill_polygon(Point2D::ZERO, &bad, [1.0; 4], 0.1).is_empty());
    }
}
