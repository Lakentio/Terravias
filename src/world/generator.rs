use serde::{Deserialize, Serialize};

/// Semente determinística para geração procedural de regiões (Fase 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WorldSeed(pub u64);

impl WorldSeed {
    pub fn from_text(text: &str) -> Self {
        // FNV-1a 64-bit determinístico entre plataformas
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in text.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        Self(hash)
    }
}

/// Parâmetros de configuração do gerador regional (reservado para a Fase 4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldGeneratorConfig {
    pub seed: WorldSeed,
    pub region_size_meters: f64,
}

impl Default for WorldGeneratorConfig {
    fn default() -> Self {
        Self {
            seed: WorldSeed(2026_01),
            region_size_meters: 16_000.0,
        }
    }
}
