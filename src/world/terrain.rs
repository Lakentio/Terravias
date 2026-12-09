use crate::geometry::Point2D;
use serde::{Deserialize, Serialize};

/// Amostra pontual de elevação do terreno (base para a Fase 4).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TerrainSample {
    pub position: Point2D,
    pub elevation_meters: f64,
}
