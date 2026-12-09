use crate::geometry::Polygon2D;
use serde::{Deserialize, Serialize};

/// Identificador único de uma edificação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BuildingId(pub u64);

/// Categoria funcional de uso da edificação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildingKind {
    Residential,
    Commercial,
    Industrial,
    Institutional,
    MixedUse,
    ParkPavilion,
}

impl BuildingKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Residential => "Residencial",
            Self::Commercial => "Comercial",
            Self::Industrial => "Industrial",
            Self::Institutional => "Institucional",
            Self::MixedUse => "Uso Misto",
            Self::ParkPavilion => "Equipamento de Parque",
        }
    }

    pub fn fill_color(&self) -> [f32; 4] {
        match self {
            Self::Residential => [0.85, 0.82, 0.77, 1.0],
            Self::Commercial => [0.76, 0.80, 0.88, 1.0],
            Self::Industrial => [0.78, 0.76, 0.80, 1.0],
            Self::Institutional => [0.83, 0.78, 0.70, 1.0],
            Self::MixedUse => [0.82, 0.79, 0.84, 1.0],
            Self::ParkPavilion => [0.74, 0.82, 0.72, 1.0],
        }
    }

    pub fn outline_color(&self) -> [f32; 4] {
        [0.64, 0.61, 0.56, 1.0]
    }
}

/// Edificação representada por sua pegada geométrica poligonal independente de grade.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildingFootprint {
    pub id: BuildingId,
    pub name: String,
    pub kind: BuildingKind,
    pub footprint: Polygon2D,
    pub floors: u16,
}

impl BuildingFootprint {
    pub fn new(
        id: BuildingId,
        name: impl Into<String>,
        kind: BuildingKind,
        footprint: Polygon2D,
        floors: u16,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            footprint,
            floors: floors.max(1),
        }
    }

    pub fn area_m2(&self) -> f64 {
        self.footprint.area()
    }
}
