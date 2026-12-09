use super::roads::{NodeId, RoadId};
use crate::geometry::Point2D;
use serde::{Deserialize, Serialize};

/// Identificador único de uma interseção topológica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IntersectionId(pub u64);

/// Tipo estrutural de interseção previsto na arquitetura viária.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntersectionKind {
    SimpleJunction,
    Roundabout,
    Signalized,
    GradeSeparated,
}

/// Representação inicial de uma interseção topológica entre vias conectadas.
/// A geração automática e regras de conversão serão expandidas na Fase 3.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Intersection {
    pub id: IntersectionId,
    pub position: Point2D,
    pub kind: IntersectionKind,
    pub connected_roads: Vec<(RoadId, NodeId)>,
    pub radius_meters: f64,
}
