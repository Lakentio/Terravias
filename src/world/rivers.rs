use crate::geometry::Point2D;
use serde::{Deserialize, Serialize};

/// Curso d'água representado por linha central e largura em metros.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct River {
    pub id: u64,
    pub name: String,
    pub centerline: Vec<Point2D>,
    pub width_meters: f64,
}
