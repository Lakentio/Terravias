//! Seção transversal de uma via: sequência ordenada de faixas, da esquerda para a direita
//! (em relação ao sentido de desenho da via).
//!
//! Decisão de arquitetura: a seção é **derivada** das `RoadProperties` (`lanes`,
//! `width_meters`, `has_sidewalks`, `has_bike_lanes`, `has_median`, `directionality`),
//! nunca armazenada em paralelo — assim não há como `lanes` e `width_meters` ficarem
//! inconsistentes. A Fase 2 (offsets paralelos) consome `CrossSection::offsets()`.

use serde::{Deserialize, Serialize};

pub const SIDEWALK_WIDTH_M: f64 = 2.0;
pub const BIKE_LANE_WIDTH_M: f64 = 1.5;
pub const MEDIAN_WIDTH_M: f64 = 3.0;
pub const MIN_TRAVEL_LANE_WIDTH_M: f64 = 2.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaneKind {
    Travel,
    Bike,
    Median,
    Sidewalk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaneDirection {
    Forward,
    Backward,
    /// Sem sentido de tráfego veicular (calçada, canteiro).
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Lane {
    pub kind: LaneKind,
    pub direction: LaneDirection,
    pub width_meters: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrossSection {
    /// Faixas da esquerda para a direita.
    pub lanes: Vec<Lane>,
}

impl CrossSection {
    /// Largura total da seção, incluindo calçadas.
    pub fn total_width(&self) -> f64 {
        self.lanes.iter().map(|l| l.width_meters).sum()
    }

    /// Largura apenas da pista (tudo exceto calçadas).
    pub fn carriageway_width(&self) -> f64 {
        self.lanes
            .iter()
            .filter(|l| l.kind != LaneKind::Sidewalk)
            .map(|l| l.width_meters)
            .sum()
    }

    pub fn travel_lane_count(&self) -> usize {
        self.lanes.iter().filter(|l| l.kind == LaneKind::Travel).count()
    }

    /// Offsets laterais `(inicio, fim)` de cada faixa em relação à linha central
    /// (negativo = esquerda). Base para o offset paralelo da Fase 2.
    pub fn offsets(&self) -> Vec<(f64, f64)> {
        let mut cursor = -self.total_width() * 0.5;
        self.lanes
            .iter()
            .map(|l| {
                let start = cursor;
                cursor += l.width_meters;
                (start, cursor)
            })
            .collect()
    }
}

/// Parâmetros de entrada para derivar a seção (evita dependência circular com `roads.rs`).
pub struct CrossSectionParams {
    pub carriageway_width: f64,
    pub travel_lanes: u8,
    pub one_way: Option<LaneDirection>,
    pub sidewalks: bool,
    pub bike_lanes: bool,
    pub median: bool,
}

impl CrossSection {
    pub fn derive(p: &CrossSectionParams) -> Self {
        let travel_lanes = p.travel_lanes.max(1) as usize;
        let bike_total = if p.bike_lanes { 2.0 * BIKE_LANE_WIDTH_M } else { 0.0 };
        // Canteiro só faz sentido em mão dupla.
        let has_median = p.median && p.one_way.is_none();
        let median_w = if has_median { MEDIAN_WIDTH_M } else { 0.0 };
        let travel_total = (p.carriageway_width - bike_total - median_w)
            .max(MIN_TRAVEL_LANE_WIDTH_M * travel_lanes as f64);
        let lane_w = travel_total / travel_lanes as f64;

        let mut lanes = Vec::new();
        let mut push = |kind, direction, width_meters| {
            lanes.push(Lane { kind, direction, width_meters });
        };

        if p.sidewalks {
            push(LaneKind::Sidewalk, LaneDirection::None, SIDEWALK_WIDTH_M);
        }
        if p.bike_lanes {
            push(LaneKind::Bike, p.one_way.unwrap_or(LaneDirection::Backward), BIKE_LANE_WIDTH_M);
        }
        match p.one_way {
            Some(dir) => {
                for _ in 0..travel_lanes {
                    push(LaneKind::Travel, dir, lane_w);
                }
            }
            None => {
                // Mão dupla: metade das faixas em cada sentido (a sobra vai para o sentido Forward).
                let backward = travel_lanes / 2;
                let forward = travel_lanes - backward;
                for _ in 0..backward {
                    push(LaneKind::Travel, LaneDirection::Backward, lane_w);
                }
                if has_median {
                    push(LaneKind::Median, LaneDirection::None, MEDIAN_WIDTH_M);
                }
                for _ in 0..forward {
                    push(LaneKind::Travel, LaneDirection::Forward, lane_w);
                }
            }
        }
        if p.bike_lanes {
            push(LaneKind::Bike, p.one_way.unwrap_or(LaneDirection::Forward), BIKE_LANE_WIDTH_M);
        }
        if p.sidewalks {
            push(LaneKind::Sidewalk, LaneDirection::None, SIDEWALK_WIDTH_M);
        }
        Self { lanes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> CrossSectionParams {
        CrossSectionParams {
            carriageway_width: 16.0,
            travel_lanes: 4,
            one_way: None,
            sidewalks: true,
            bike_lanes: false,
            median: false,
        }
    }

    #[test]
    fn carriageway_matches_width_when_it_fits() {
        let cs = CrossSection::derive(&params());
        assert!((cs.carriageway_width() - 16.0).abs() < 1e-9);
        assert!((cs.total_width() - 20.0).abs() < 1e-9);
        assert_eq!(cs.travel_lane_count(), 4);
    }

    #[test]
    fn two_way_splits_lanes_by_direction() {
        let cs = CrossSection::derive(&params());
        let fwd = cs.lanes.iter().filter(|l| l.direction == LaneDirection::Forward).count();
        let bwd = cs.lanes.iter().filter(|l| l.direction == LaneDirection::Backward).count();
        assert_eq!((fwd, bwd), (2, 2));
    }

    #[test]
    fn median_and_bike_lanes_fit_inside_carriageway() {
        let mut p = params();
        p.carriageway_width = 24.0;
        p.median = true;
        p.bike_lanes = true;
        let cs = CrossSection::derive(&p);
        assert!((cs.carriageway_width() - 24.0).abs() < 1e-9);
        assert!(cs.lanes.iter().any(|l| l.kind == LaneKind::Median));
    }

    #[test]
    fn offsets_are_contiguous_and_centered() {
        let cs = CrossSection::derive(&params());
        let offs = cs.offsets();
        assert!((offs[0].0 + cs.total_width() * 0.5).abs() < 1e-9);
        assert!((offs.last().unwrap().1 - cs.total_width() * 0.5).abs() < 1e-9);
        for w in offs.windows(2) {
            assert!((w[0].1 - w[1].0).abs() < 1e-9);
        }
    }

    #[test]
    fn one_way_has_no_median() {
        let mut p = params();
        p.median = true;
        p.one_way = Some(LaneDirection::Forward);
        let cs = CrossSection::derive(&p);
        assert!(cs.lanes.iter().all(|l| l.kind != LaneKind::Median));
    }
}
