use crate::geometry::Point2D;
use serde::{Deserialize, Serialize};

/// Identificador de trecho ferroviário (reservado para a Fase 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RailwayId(pub u64);

/// Estrutura inicial para futuras linhas ferroviárias e de transporte sobre trilhos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RailwaySegment {
    pub id: RailwayId,
    pub name: String,
    pub centerline: Vec<Point2D>,
    pub gauge_meters: f64,
}
