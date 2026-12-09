use crate::geometry::{Aabb2D, Point2D};

/// Entrada indexada espacialmente para consultas rápidas por região.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialEntry<T> {
    pub item: T,
    pub bounds: Aabb2D,
}

/// Índice espacial simples por AABB (será evoluído para R-tree / blocos regionais na Fase 7).
#[derive(Debug, Clone, Default)]
pub struct SpatialIndex<T> {
    entries: Vec<SpatialEntry<T>>,
}

impl<T: Copy> SpatialIndex<T> {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn insert(&mut self, item: T, bounds: Aabb2D) {
        self.entries.push(SpatialEntry { item, bounds });
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn query_aabb(&self, region: &Aabb2D) -> Vec<T> {
        self.entries
            .iter()
            .filter(|e| e.bounds.intersects(region))
            .map(|e| e.item)
            .collect()
    }

    pub fn query_point(&self, point: Point2D) -> Vec<T> {
        self.entries
            .iter()
            .filter(|e| e.bounds.contains(point))
            .map(|e| e.item)
            .collect()
    }
}
