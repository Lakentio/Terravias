use crate::geometry::Polygon2D;
use serde::{Deserialize, Serialize};

/// Identificador de um lote/terreno cadastral.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ParcelId(pub u64);

/// Terreno representado por seu polígono de divisa em metros (`f64`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Parcel {
    pub id: ParcelId,
    pub code: String,
    pub boundary: Polygon2D,
}
