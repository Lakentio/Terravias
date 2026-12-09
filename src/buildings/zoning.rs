use crate::geometry::Polygon2D;
use serde::{Deserialize, Serialize};

/// Identificador de uma área de zoneamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ZoneId(pub u64);

/// Categorias de uso do solo baseadas em polígonos livres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ZoneCategory {
    Residential,
    Commercial,
    Industrial,
    Mixed,
    Institutional,
    Recreational,
    Special,
}

impl ZoneCategory {
    pub fn fill_color(&self) -> [f32; 4] {
        match self {
            Self::Residential => [0.95, 0.90, 0.72, 0.35],
            Self::Commercial => [0.72, 0.82, 0.96, 0.35],
            Self::Industrial => [0.85, 0.75, 0.90, 0.35],
            Self::Mixed => [0.93, 0.80, 0.76, 0.35],
            Self::Institutional => [0.76, 0.88, 0.92, 0.35],
            Self::Recreational => [0.76, 0.89, 0.72, 0.55],
            Self::Special => [0.88, 0.86, 0.82, 0.35],
        }
    }
}

/// Área poligonal de zoneamento urbano ou parque.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneArea {
    pub id: ZoneId,
    pub name: String,
    pub category: ZoneCategory,
    pub polygon: Polygon2D,
}
