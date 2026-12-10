//! Cache de geometria por via em **espaço local** (relativo a uma origem `f64` própria da via).
//!
//! Problema: converter todos os vértices para relativos à câmera a cada quadro obriga a
//! retesselar e realocar buffers em todo pan — caro num i3-3220 com HD 2500.
//!
//! Solução: cada via é tesselada **uma vez** com vértices `f32` relativos à sua origem
//! (`f64`). A cada quadro a GPU recebe apenas um uniform com
//! `origem_da_via - centro_da_câmera`, subtraído em `f64` e só então convertido para `f32`.
//! Resultado: pan não retessela nada; zoom só retessela ao cruzar um degrau discreto de
//! LOD (tolerância dobra a cada degrau). Edições invalidam apenas a via tocada.
//!
//! O cache é genérico no tipo de malha `M` (vértices/índices `lyon`, handles de buffer GPU…),
//! então este módulo não depende de `wgpu` nem de `lyon`.

use crate::geometry::Point2D;
use crate::infrastructure::{Road, RoadId};
use std::collections::HashMap;

pub const BASE_TOLERANCE_M: f64 = 0.02;
pub const MAX_LOD: u8 = 9;

/// Degrau discreto de LOD para uma tolerância em metros: `tol ≈ 0.02 · 2^lod`.
pub fn lod_for_tolerance(tolerance_m: f64) -> u8 {
    let ratio = (tolerance_m / BASE_TOLERANCE_M).max(1.0);
    (ratio.log2().floor() as i64).clamp(0, MAX_LOD as i64) as u8
}

/// Tolerância (m) usada para tesselar um degrau de LOD.
pub fn tolerance_for_lod(lod: u8) -> f64 {
    BASE_TOLERANCE_M * f64::from(1u32 << lod.min(MAX_LOD))
}

/// Offset enviado como uniform: calculado em `f64`, convertido para `f32` só no final.
#[inline]
pub fn camera_relative_offset(origin: Point2D, camera_center: Point2D) -> [f32; 2] {
    [(origin.x - camera_center.x) as f32, (origin.y - camera_center.y) as f32]
}

/// Converte pontos do mundo para o espaço local da origem (para tesselar uma única vez).
pub fn to_local_f32(origin: Point2D, points: &[Point2D]) -> Vec<[f32; 2]> {
    points.iter().map(|p| [(p.x - origin.x) as f32, (p.y - origin.y) as f32]).collect()
}

#[derive(Debug, Clone)]
pub struct CachedRoad<M> {
    pub origin: Point2D,
    pub lod: u8,
    pub mesh: M,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    pub hits: u64,
    pub builds: u64,
}

#[derive(Debug)]
pub struct RoadMeshCache<M> {
    entries: HashMap<(RoadId, u8), CachedRoad<M>>,
    stats: CacheStats,
}

impl<M> Default for RoadMeshCache<M> {
    fn default() -> Self {
        Self { entries: HashMap::new(), stats: CacheStats::default() }
    }
}

impl<M> RoadMeshCache<M> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn stats(&self) -> CacheStats {
        self.stats
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Obtém a malha da via para a tolerância pedida, construindo-a se necessário.
    /// `build(origin, centerline_world)` recebe a linha central já achatada na tolerância do
    /// degrau de LOD; deve produzir vértices **relativos a `origin`** (ver [`to_local_f32`]).
    pub fn get_or_build<F>(&mut self, road: &Road, tolerance_m: f64, build: F) -> Option<&CachedRoad<M>>
    where
        F: FnOnce(Point2D, &[Point2D]) -> M,
    {
        let lod = lod_for_tolerance(tolerance_m);
        let key = (road.id, lod);
        if self.entries.contains_key(&key) {
            self.stats.hits += 1;
        } else {
            let centerline = road.sample_centerline(tolerance_for_lod(lod));
            let origin = *centerline.first()?;
            let mesh = build(origin, &centerline);
            self.entries.insert(key, CachedRoad { origin, lod, mesh });
            self.stats.builds += 1;
        }
        self.entries.get(&key)
    }

    /// Consulta sem construir (usada depois de garantir as entradas visíveis do quadro).
    pub fn get(&self, id: RoadId, lod: u8) -> Option<&CachedRoad<M>> {
        self.entries.get(&(id, lod))
    }

    /// Descarta todos os degraus de LOD de uma via (chamar após qualquer edição dela).
    pub fn invalidate(&mut self, id: RoadId) {
        self.entries.retain(|(rid, _), _| *rid != id);
    }

    /// Descarta entradas de vias que já não existem na rede.
    pub fn retain_roads(&mut self, alive: impl Fn(RoadId) -> bool) {
        self.entries.retain(|(rid, _), _| alive(*rid));
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::{RoadCategory, RoadNetwork, RoadProperties};

    fn setup() -> (RoadNetwork, RoadId) {
        let mut net = RoadNetwork::new();
        let id = net
            .add_road_from_positions(
                &[Point2D::new(80_000.0, 90_000.0), Point2D::new(80_200.0, 90_100.0), Point2D::new(80_400.0, 90_000.0)],
                RoadProperties::from_category("T", RoadCategory::Avenue),
                true,
            )
            .unwrap();
        (net, id)
    }

    #[test]
    fn lod_steps_are_monotonic_and_clamped() {
        assert_eq!(lod_for_tolerance(0.001), 0);
        assert_eq!(lod_for_tolerance(0.02), 0);
        assert_eq!(lod_for_tolerance(0.04), 1);
        assert_eq!(lod_for_tolerance(1e9), MAX_LOD);
        let mut prev = 0;
        for i in 0..200 {
            let l = lod_for_tolerance(0.01 * 1.1f64.powi(i));
            assert!(l >= prev);
            prev = l;
        }
        assert!((tolerance_for_lod(3) - 0.16).abs() < 1e-12);
    }

    #[test]
    fn pan_does_not_rebuild_but_lod_change_does() {
        let (net, id) = setup();
        let road = net.find_road(id).unwrap();
        let mut cache: RoadMeshCache<Vec<[f32; 2]>> = RoadMeshCache::new();
        let build = |o: Point2D, pts: &[Point2D]| to_local_f32(o, pts);

        cache.get_or_build(road, 0.05, build).unwrap();
        for _ in 0..100 {
            // "pan": a tolerância (zoom) não muda → só hits.
            cache.get_or_build(road, 0.05, build).unwrap();
        }
        assert_eq!(cache.stats(), CacheStats { hits: 100, builds: 1 });

        cache.get_or_build(road, 0.5, build).unwrap(); // outro degrau de LOD
        assert_eq!(cache.stats().builds, 2);
        // zoom dentro do mesmo degrau reaproveita.
        cache.get_or_build(road, 0.55, build).unwrap();
        assert_eq!(cache.stats().builds, 2);
    }

    #[test]
    fn invalidate_only_touches_one_road() {
        let (mut net, a) = setup();
        let b = net
            .add_road_from_positions(
                &[Point2D::new(0.0, 0.0), Point2D::new(100.0, 0.0)],
                RoadProperties::from_category("U", RoadCategory::Local),
                false,
            )
            .unwrap();
        let mut cache: RoadMeshCache<usize> = RoadMeshCache::new();
        for id in [a, b] {
            cache.get_or_build(net.find_road(id).unwrap(), 0.1, |_, p| p.len()).unwrap();
        }
        assert_eq!(cache.len(), 2);
        cache.invalidate(a);
        assert_eq!(cache.len(), 1);
        cache.get_or_build(net.find_road(b).unwrap(), 0.1, |_, p| p.len()).unwrap();
        assert_eq!(cache.stats().builds, 2); // b continuou em cache
    }

    #[test]
    fn local_f32_plus_f64_offset_keeps_submillimeter_precision() {
        // Ponto a ~100 km da origem do mundo: f32 direto perderia ~8 mm.
        let (net, id) = setup();
        let road = net.find_road(id).unwrap();
        let pts = road.sample_centerline(0.05);
        let origin = pts[0];
        let local = to_local_f32(origin, &pts);
        let cam = Point2D::new(80_123.456_789, 90_050.987_654);
        let off = camera_relative_offset(origin, cam);
        for (p, l) in pts.iter().zip(&local) {
            let recon_x = f64::from(l[0]) + f64::from(off[0]);
            let recon_y = f64::from(l[1]) + f64::from(off[1]);
            assert!((recon_x - (p.x - cam.x)).abs() < 1e-3);
            assert!((recon_y - (p.y - cam.y)).abs() < 1e-3);
        }
    }
}
