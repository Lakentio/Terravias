/// Modos de visualização cartográfica previstos no projeto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VisualizationMode {
    #[default]
    Standard,
    Traffic,
    Zoning,
    Density,
    PublicTransit,
    Infrastructure,
    Geography,
    Cadastral,
}

impl VisualizationMode {
    pub const ALL: &'static [Self] = &[
        Self::Standard,
        Self::Traffic,
        Self::Zoning,
        Self::Density,
        Self::PublicTransit,
        Self::Infrastructure,
        Self::Geography,
        Self::Cadastral,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Standard => "Padrão",
            Self::Traffic => "Tráfego",
            Self::Zoning => "Zoneamento",
            Self::Density => "Densidade",
            Self::PublicTransit => "Transporte Público",
            Self::Infrastructure => "Infraestrutura",
            Self::Geography => "Geografia",
            Self::Cadastral => "Cadastral",
        }
    }
}

/// Controle independente de visibilidade das camadas do mapa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerVisibility {
    pub reference_scale_grid: bool,
    pub water_and_parks: bool,
    pub zones: bool,
    pub buildings: bool,
    pub roads: bool,
    pub road_centerlines: bool,
    pub editing_handles: bool,
}

impl Default for LayerVisibility {
    fn default() -> Self {
        Self {
            reference_scale_grid: true,
            water_and_parks: true,
            zones: true,
            buildings: true,
            roads: true,
            road_centerlines: true,
            editing_handles: true,
        }
    }
}
