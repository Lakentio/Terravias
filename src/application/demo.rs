//! Cena de demonstração do Protótipo 1: lago, rio, zonas, edificações e algumas vias.

use crate::buildings::{BuildingFootprint, BuildingId, BuildingKind, ZoneArea, ZoneCategory, ZoneId};
use crate::geometry::{Point2D, Polygon2D};
use crate::infrastructure::{RoadCategory, RoadNetwork, RoadProperties};
use crate::world::{Lake, River, WorldSeed};

/// Conteúdo estático do mundo (não editável no protótipo 1).
#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub lakes: Vec<Lake>,
    pub rivers: Vec<River>,
    pub zones: Vec<ZoneArea>,
    pub buildings: Vec<BuildingFootprint>,
}

/// Gerador determinístico simples (xorshift64*), independente de plataforma.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
}

fn p(x: f64, y: f64) -> Point2D {
    Point2D::new(x, y)
}

fn blob(center: Point2D, rx: f64, ry: f64, rng: &mut Rng) -> Polygon2D {
    let n = 28;
    let pts = (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            let wobble = 1.0 + 0.18 * (a * 3.0 + 0.7).sin() + rng.range(-0.05, 0.05);
            p(center.x + a.cos() * rx * wobble, center.y + a.sin() * ry * wobble)
        })
        .collect();
    Polygon2D::new(pts)
}

/// Cria as vias de demonstração em `net` e devolve a cena estática correspondente.
pub fn populate_demo(net: &mut RoadNetwork) -> Scene {
    let mut rng = Rng(WorldSeed::from_text("terravias-demo").0 | 1);

    let mut add = |name: &str, cat: RoadCategory, pts: &[Point2D]| {
        net.add_road_from_positions(pts, RoadProperties::from_category(name, cat), true);
    };
    add("Avenida Central", RoadCategory::Avenue, &[p(-650.0, 10.0), p(-250.0, 50.0), p(150.0, -30.0), p(650.0, 20.0)]);
    add("Rodovia Norte-Sul", RoadCategory::Highway, &[p(-520.0, -420.0), p(-120.0, -260.0), p(160.0, -110.0), p(420.0, 110.0), p(660.0, 400.0)]);
    add("Rua das Palmeiras", RoadCategory::Residential, &[p(-20.0, -330.0), p(-5.0, -120.0), p(10.0, 20.0), p(40.0, 320.0)]);
    add("Boulevard do Parque", RoadCategory::Boulevard, &[p(-420.0, 130.0), p(-250.0, 230.0), p(-60.0, 300.0), p(180.0, 340.0)]);
    add("Rua do Comércio", RoadCategory::Collector, &[p(200.0, -240.0), p(240.0, -60.0), p(300.0, 140.0), p(330.0, 330.0)]);
    add("Ciclovia da Margem", RoadCategory::Cycleway, &[p(-420.0, 90.0), p(-330.0, 40.0), p(-200.0, 0.0)]);
    add("Travessa 1", RoadCategory::Local, &[p(-150.0, 45.0), p(-140.0, 150.0), p(-120.0, 240.0)]);
    add("Travessa 2", RoadCategory::Local, &[p(60.0, 5.0), p(110.0, 110.0), p(140.0, 220.0)]);

    let mut scene = Scene::default();

    scene.lakes.push(Lake { id: 1, name: "Lago Azul".into(), polygon: blob(p(-380.0, 270.0), 150.0, 85.0, &mut rng) });
    scene.rivers.push(River {
        id: 1,
        name: "Rio Verde".into(),
        centerline: vec![p(-720.0, 380.0), p(-540.0, 330.0), p(-380.0, 410.0), p(-120.0, 470.0), p(250.0, 420.0), p(520.0, 480.0), p(720.0, 430.0)],
        width_meters: 20.0,
    });

    let zones = [
        (ZoneCategory::Residential, Polygon2D::new(vec![p(-480.0, -330.0), p(-30.0, -330.0), p(-20.0, -40.0), p(-470.0, -20.0)])),
        (ZoneCategory::Commercial, Polygon2D::new(vec![p(190.0, -240.0), p(420.0, -230.0), p(440.0, 20.0), p(210.0, 10.0)])),
        (ZoneCategory::Industrial, Polygon2D::new(vec![p(420.0, -420.0), p(660.0, -410.0), p(660.0, -250.0), p(430.0, -260.0)])),
        (ZoneCategory::Recreational, Polygon2D::new(vec![p(-260.0, 120.0), p(-60.0, 120.0), p(-60.0, 230.0), p(-260.0, 230.0)])),
        (ZoneCategory::Institutional, Polygon2D::new(vec![p(70.0, 60.0), p(180.0, 60.0), p(180.0, 160.0), p(70.0, 160.0)])),
    ];
    for (i, (category, polygon)) in zones.into_iter().enumerate() {
        scene.zones.push(ZoneArea { id: ZoneId(i as u64 + 1), name: format!("Zona {}", i + 1), category, polygon });
    }

    // Edificações ao longo das vias principais, em ambos os lados.
    let kinds = [BuildingKind::Residential, BuildingKind::Residential, BuildingKind::Commercial, BuildingKind::MixedUse, BuildingKind::Institutional];
    let mut next_id = 1u64;
    let roads: Vec<_> = net.roads().to_vec();
    for road in roads.iter().filter(|r| {
        matches!(r.properties.category, RoadCategory::Avenue | RoadCategory::Residential | RoadCategory::Collector | RoadCategory::Local)
    }) {
        let pts = road.sample_centerline(0.5);
        let mut acc = 0.0;
        let mut next_at = 20.0;
        for w in pts.windows(2) {
            acc += w[0].distance_to(w[1]);
            if acc < next_at {
                continue;
            }
            next_at = acc + rng.range(24.0, 38.0);
            let Some(dir) = (w[1] - w[0]).normalized() else { continue };
            let normal = dir.perpendicular();
            let angle = dir.y.atan2(dir.x);
            for side in [-1.0, 1.0] {
                let offset = road.properties.total_width_meters() * 0.5 + rng.range(9.0, 14.0);
                let c = w[0] + normal * (side * offset);
                if scene.lakes.iter().any(|l| l.polygon.contains_point(c)) || c.y > 300.0 && c.x < -230.0 {
                    continue;
                }
                let kind = kinds[(rng.next() % kinds.len() as u64) as usize];
                let (bw, bh) = (rng.range(12.0, 22.0), rng.range(9.0, 15.0));
                let floors = (rng.range(1.0, 6.0)) as u16;
                scene.buildings.push(BuildingFootprint::new(
                    BuildingId(next_id),
                    format!("Edifício {next_id}"),
                    kind,
                    Polygon2D::rectangle(c, bw, bh, angle),
                    floors,
                ));
                next_id += 1;
            }
        }
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_is_deterministic_and_populated() {
        let (mut n1, mut n2) = (RoadNetwork::new(), RoadNetwork::new());
        let (s1, s2) = (populate_demo(&mut n1), populate_demo(&mut n2));
        assert_eq!(n1.roads().len(), 8);
        assert!(s1.buildings.len() > 30);
        assert_eq!(s1.buildings, s2.buildings);
        assert!(s1.buildings.iter().all(|b| b.footprint.is_valid()));
    }

    #[test]
    fn demo_has_junctions() {
        use crate::topology::{detect_junctions, JunctionParams};
        let mut n = RoadNetwork::new();
        populate_demo(&mut n);
        assert!(!detect_junctions(&n, JunctionParams::default()).is_empty());
    }
}
