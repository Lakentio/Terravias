use crate::geometry::Polygon2D;
use serde::{Deserialize, Serialize};

/// Corpo d'água poligonal (lago, represa ou baía).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lake {
    pub id: u64,
    pub name: String,
    pub polygon: Polygon2D,
}
