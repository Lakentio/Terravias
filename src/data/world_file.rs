use crate::buildings::{BuildingFootprint, ZoneArea};
use crate::infrastructure::RoadNetwork;
use crate::world::{Lake, River, WorldSeed};
use serde::{Deserialize, Serialize};

/// Estrutura raiz serializável do estado do mapa/mundo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldSnapshot {
    pub format_version: u32,
    pub name: String,
    pub seed: WorldSeed,
    pub roads: RoadNetwork,
    pub buildings: Vec<BuildingFootprint>,
    pub zones: Vec<ZoneArea>,
    pub lakes: Vec<Lake>,
    pub rivers: Vec<River>,
}

impl WorldSnapshot {
    pub const CURRENT_FORMAT_VERSION: u32 = 1;
}
