use super::cross_section::{CrossSection, CrossSectionParams, LaneDirection};
use crate::geometry::{Aabb2D, CubicBezier2D, Point2D};
use serde::{Deserialize, Serialize};

/// Identificador único de uma via no sistema de infraestrutura.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RoadId(pub u64);

/// Identificador único de um nó pertencente a uma via.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u64);

/// Identifica qual alça de tangente Bézier de um nó está sendo manipulada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleKind {
    In,
    Out,
}

/// Categoria da via, com suporte a categorias padrão e tipos personalizados futuros.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoadCategory {
    Local,
    Residential,
    Collector,
    Avenue,
    Boulevard,
    Arterial,
    Highway,
    Expressway,
    Busway,
    Cycleway,
    SharedWay,
    Custom(String),
}

impl RoadCategory {
    pub const PRESETS: &'static [Self] = &[
        Self::Local,
        Self::Residential,
        Self::Collector,
        Self::Avenue,
        Self::Boulevard,
        Self::Arterial,
        Self::Highway,
        Self::Expressway,
        Self::Busway,
        Self::Cycleway,
        Self::SharedWay,
    ];

    pub fn label(&self) -> &str {
        match self {
            Self::Local => "Rua Local",
            Self::Residential => "Rua Residencial",
            Self::Collector => "Rua Coletora",
            Self::Avenue => "Avenida",
            Self::Boulevard => "Boulevard",
            Self::Arterial => "Via Arterial",
            Self::Highway => "Rodovia",
            Self::Expressway => "Via Expressa",
            Self::Busway => "Corredor de Ônibus",
            Self::Cycleway => "Ciclovia",
            Self::SharedWay => "Via Compartilhada",
            Self::Custom(name) => name.as_str(),
        }
    }

    /// Largura da pista (sem calçadas) em metros.
    /// Ordem coerente com o número de faixas: Highway (4 faixas de rodovia) e Expressway (6)
    /// são mais largas que Avenue/Arterial (4 urbanas).
    pub fn default_width_meters(&self) -> f64 {
        match self {
            Self::Cycleway => 3.0,
            Self::SharedWay => 6.0,
            Self::Local => 7.0,
            Self::Residential => 8.0,
            Self::Busway => 8.5,
            Self::Collector => 10.5,
            Self::Avenue => 16.0,
            Self::Arterial => 18.0,
            Self::Highway => 21.0,
            Self::Boulevard => 24.0,
            Self::Expressway => 26.0,
            Self::Custom(_) => 9.0,
        }
    }

    pub fn default_lanes(&self) -> u8 {
        match self {
            Self::Cycleway | Self::SharedWay => 2,
            Self::Local | Self::Residential | Self::Busway => 2,
            Self::Collector => 2,
            Self::Avenue | Self::Arterial | Self::Highway => 4,
            Self::Boulevard | Self::Expressway => 6,
            Self::Custom(_) => 2,
        }
    }

    pub fn default_speed_kmh(&self) -> u16 {
        match self {
            Self::SharedWay | Self::Cycleway => 20,
            Self::Local => 30,
            Self::Residential => 40,
            Self::Collector | Self::Busway => 50,
            Self::Avenue | Self::Boulevard => 60,
            Self::Arterial => 70,
            Self::Highway => 90,
            Self::Expressway => 110,
            Self::Custom(_) => 50,
        }
    }

    /// Cor principal do leito da via em estilo cartográfico GPS (sRGB normalizado).
    pub fn fill_color(&self) -> [f32; 4] {
        match self {
            Self::Local | Self::Residential => [0.98, 0.98, 0.97, 1.0],
            Self::Collector => [0.99, 0.96, 0.85, 1.0],
            Self::Avenue | Self::Boulevard | Self::Arterial => [0.99, 0.87, 0.56, 1.0],
            Self::Highway | Self::Expressway => [0.96, 0.67, 0.36, 1.0],
            Self::Busway => [0.87, 0.44, 0.42, 1.0],
            Self::Cycleway => [0.36, 0.74, 0.52, 1.0],
            Self::SharedWay => [0.91, 0.88, 0.82, 1.0],
            Self::Custom(_) => [0.93, 0.93, 0.95, 1.0],
        }
    }

    /// Cor da borda (casing) da via para contraste no mapa.
    pub fn casing_color(&self) -> [f32; 4] {
        match self {
            Self::Local | Self::Residential => [0.76, 0.77, 0.79, 1.0],
            Self::Collector => [0.78, 0.72, 0.54, 1.0],
            Self::Avenue | Self::Boulevard | Self::Arterial => [0.78, 0.60, 0.25, 1.0],
            Self::Highway | Self::Expressway => [0.72, 0.40, 0.14, 1.0],
            Self::Busway => [0.58, 0.23, 0.22, 1.0],
            Self::Cycleway => [0.20, 0.48, 0.32, 1.0],
            Self::SharedWay => [0.68, 0.65, 0.60, 1.0],
            Self::Custom(_) => [0.64, 0.66, 0.70, 1.0],
        }
    }

    /// Cor da marcação central da pista.
    pub fn centerline_color(&self) -> [f32; 4] {
        match self {
            Self::Highway | Self::Expressway | Self::Arterial | Self::Boulevard => {
                [1.0, 0.97, 0.86, 0.85]
            }
            Self::Cycleway | Self::Busway => [0.98, 0.98, 0.98, 0.75],
            _ => [0.75, 0.76, 0.78, 0.45],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfaceType {
    Asphalt,
    Concrete,
    Cobblestone,
    Gravel,
    Dirt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Directionality {
    TwoWay,
    OneWayForward,
    OneWayBackward,
}

/// Nó geométrico de uma via, com posição em metros e alças Bézier relativas opcionais.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoadNode {
    pub id: NodeId,
    pub position: Point2D,
    /// Deslocamento relativo a `position` para a tangente de entrada.
    pub handle_in: Option<Point2D>,
    /// Deslocamento relativo a `position` para a tangente de saída.
    pub handle_out: Option<Point2D>,
    /// Quando verdadeiro, manter alças alinhadas (continuidade G1).
    pub smooth: bool,
    /// Nível vertical do nó: 0 = solo, >0 = viaduto/elevado, <0 = túnel/subterrâneo.
    /// Vias só formam interseção no mesmo nível; níveis diferentes = cruzamento em desnível.
    /// `serde(default)` mantém compatibilidade com saves do formato v1 (sem este campo).
    #[serde(default)]
    pub level: i8,
}

impl RoadNode {
    pub fn new(id: NodeId, position: Point2D) -> Self {
        Self {
            id,
            position,
            handle_in: None,
            handle_out: None,
            smooth: true,
            level: 0,
        }
    }

    pub fn world_handle_in(&self) -> Option<Point2D> {
        self.handle_in.map(|offset| self.position + offset)
    }

    pub fn world_handle_out(&self) -> Option<Point2D> {
        self.handle_out.map(|offset| self.position + offset)
    }
}

/// Propriedades lógicas e configuráveis de uma via.
/// `width_meters` é a largura da **pista** (sem calçadas); a seção transversal completa
/// é derivada por [`RoadProperties::cross_section`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoadProperties {
    pub name: String,
    pub category: RoadCategory,
    pub width_meters: f64,
    pub lanes: u8,
    pub directionality: Directionality,
    pub speed_limit_kmh: u16,
    pub surface: SurfaceType,
    pub has_sidewalks: bool,
    pub has_bike_lanes: bool,
    pub has_median: bool,
}

impl RoadProperties {
    pub fn from_category(name: impl Into<String>, category: RoadCategory) -> Self {
        let width_meters = category.default_width_meters();
        let lanes = category.default_lanes();
        let speed_limit_kmh = category.default_speed_kmh();
        let has_median = matches!(
            category,
            RoadCategory::Boulevard | RoadCategory::Expressway
        );
        let has_sidewalks = !matches!(category, RoadCategory::Highway | RoadCategory::Expressway);

        Self {
            name: name.into(),
            category,
            width_meters,
            lanes,
            directionality: Directionality::TwoWay,
            speed_limit_kmh,
            surface: SurfaceType::Asphalt,
            has_sidewalks,
            has_bike_lanes: false,
            has_median,
        }
    }

    /// Seção transversal derivada das propriedades (faixas, ciclofaixas, canteiro, calçadas).
    pub fn cross_section(&self) -> CrossSection {
        CrossSection::derive(&CrossSectionParams {
            carriageway_width: self.width_meters,
            travel_lanes: self.lanes,
            one_way: match self.directionality {
                Directionality::TwoWay => None,
                Directionality::OneWayForward => Some(LaneDirection::Forward),
                Directionality::OneWayBackward => Some(LaneDirection::Backward),
            },
            sidewalks: self.has_sidewalks,
            bike_lanes: self.has_bike_lanes,
            median: self.has_median,
        })
    }

    /// Largura total ocupada pela via, incluindo calçadas (para colisão e bounding box).
    pub fn total_width_meters(&self) -> f64 {
        self.cross_section().total_width().max(self.width_meters)
    }
}

/// Entidade viária composta por nós ordenados e propriedades independentes da renderização.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Road {
    pub id: RoadId,
    pub nodes: Vec<RoadNode>,
    pub properties: RoadProperties,
}

impl Road {
    pub fn new(id: RoadId, nodes: Vec<RoadNode>, properties: RoadProperties) -> Self {
        Self { id, nodes, properties }
    }

    pub fn segment_count(&self) -> usize {
        self.nodes.len().saturating_sub(1)
    }

    /// Retorna a curva cúbica de Bézier do segmento `index` (`nodes[index] -> nodes[index + 1]`).
    pub fn segment_curve(&self, index: usize) -> Option<CubicBezier2D> {
        let a = self.nodes.get(index)?;
        let b = self.nodes.get(index + 1)?;
        let p0 = a.position;
        let p3 = b.position;
        let chord = p3 - p0;

        let p1 = a.world_handle_out().unwrap_or_else(|| p0 + chord * (1.0 / 3.0));
        let p2 = b.world_handle_in().unwrap_or_else(|| p0 + chord * (2.0 / 3.0));

        Some(CubicBezier2D::new(p0, p1, p2, p3))
    }

    /// Nível vertical em um ponto do segmento `seg_idx` no parâmetro `t`
    /// (nível do nó mais próximo; a transição de rampa fica para a Fase 6).
    pub fn level_at(&self, seg_idx: usize, t: f64) -> i8 {
        let idx = if t < 0.5 { seg_idx } else { seg_idx + 1 };
        self.nodes.get(idx).map(|n| n.level).unwrap_or(0)
    }

    /// Amostra a linha central contínua de toda a via respeitando a tolerância em metros.
    pub fn sample_centerline(&self, tolerance_meters: f64) -> Vec<Point2D> {
        if self.nodes.is_empty() {
            return Vec::new();
        }
        if self.nodes.len() == 1 {
            return vec![self.nodes[0].position];
        }

        let mut points = Vec::new();
        for seg_idx in 0..self.segment_count() {
            if let Some(curve) = self.segment_curve(seg_idx) {
                let sampled = curve.sample_adaptive(tolerance_meters);
                if seg_idx == 0 {
                    points.extend(sampled);
                } else {
                    points.extend(sampled.into_iter().skip(1));
                }
            }
        }
        points
    }

    /// Calcula o comprimento total aproximado da via em metros.
    pub fn total_length(&self) -> f64 {
        (0..self.segment_count())
            .filter_map(|i| self.segment_curve(i))
            .map(|c| c.approximate_length(24))
            .sum()
    }

    pub fn bounding_box(&self) -> Option<Aabb2D> {
        let mut pts = Vec::with_capacity(self.nodes.len() * 3);
        for node in &self.nodes {
            pts.push(node.position);
            if let Some(h_in) = node.world_handle_in() {
                pts.push(h_in);
            }
            if let Some(h_out) = node.world_handle_out() {
                pts.push(h_out);
            }
        }
        Aabb2D::from_points(pts).map(|b| b.expand(self.properties.total_width_meters() * 0.5))
    }

    /// Calcula tangentes Catmull-Rom suaves para todos os nós da via.
    pub fn apply_smooth_tangents(&mut self, tension: f64) {
        let count = self.nodes.len();
        if count < 2 {
            return;
        }
        let factor = tension.clamp(0.05, 0.5);

        for i in 0..count {
            let p_prev = self.nodes[i.saturating_sub(1)].position;
            let p_curr = self.nodes[i].position;
            let p_next = self.nodes[(i + 1).min(count - 1)].position;

            if i == 0 {
                self.nodes[i].handle_in = None;
                self.nodes[i].handle_out = Some((p_next - p_curr) * factor);
            } else if i + 1 == count {
                self.nodes[i].handle_in = Some((p_prev - p_curr) * factor);
                self.nodes[i].handle_out = None;
            } else {
                let dist_prev = p_curr.distance_to(p_prev);
                let dist_next = p_curr.distance_to(p_next);
                if let Some(unit) = (p_next - p_prev).normalized() {
                    self.nodes[i].handle_in = Some(unit * (-dist_prev * factor));
                    self.nodes[i].handle_out = Some(unit * (dist_next * factor));
                } else {
                    // Retorno ao mesmo ponto (p_prev == p_next): sem direção definida,
                    // remove alças antigas em vez de deixá-las obsoletas.
                    self.nodes[i].handle_in = None;
                    self.nodes[i].handle_out = None;
                }
                self.nodes[i].smooth = true;
            }
        }
    }

    /// Encontra o ponto mais próximo ao longo dos segmentos da via: `(seg_idx, t, ponto, distancia)`.
    pub fn closest_point(&self, target: Point2D) -> Option<(usize, f64, Point2D, f64)> {
        let mut best: Option<(usize, f64, Point2D, f64)> = None;
        for seg_idx in 0..self.segment_count() {
            if let Some(curve) = self.segment_curve(seg_idx) {
                let (t, pt, dist) = curve.closest_point(target, 32);
                if best.is_none_or(|(_, _, _, best_d)| dist < best_d) {
                    best = Some((seg_idx, t, pt, dist));
                }
            }
        }
        best
    }
}

/// Gerencia o conjunto de vias e operações de criação e edição geométrica.
///
/// Os contadores de ID são monotônicos: IDs nunca são reutilizados, nem após undo
/// (desfazer uma criação remove a via, mas o próximo ID continua à frente).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoadNetwork {
    roads: Vec<Road>,
    next_road_id: u64,
    next_node_id: u64,
}

impl Default for RoadNetwork {
    fn default() -> Self {
        Self::new()
    }
}

impl RoadNetwork {
    pub fn new() -> Self {
        Self { roads: Vec::new(), next_road_id: 1, next_node_id: 1 }
    }

    pub fn roads(&self) -> &[Road] {
        &self.roads
    }

    pub fn roads_mut(&mut self) -> &mut [Road] {
        &mut self.roads
    }

    pub fn alloc_node_id(&mut self) -> NodeId {
        let id = NodeId(self.next_node_id);
        self.next_node_id += 1;
        id
    }

    pub fn add_road_from_positions(
        &mut self,
        positions: &[Point2D],
        properties: RoadProperties,
        smooth: bool,
    ) -> Option<RoadId> {
        if positions.len() < 2 {
            return None;
        }
        let nodes = positions
            .iter()
            .map(|&pos| RoadNode::new(self.alloc_node_id(), pos))
            .collect();
        self.add_road_with_nodes(nodes, properties, smooth)
    }

    pub fn add_road_with_nodes(
        &mut self,
        nodes: Vec<RoadNode>,
        properties: RoadProperties,
        smooth: bool,
    ) -> Option<RoadId> {
        if nodes.len() < 2 {
            return None;
        }
        let id = RoadId(self.next_road_id);
        self.next_road_id += 1;

        let mut road = Road::new(id, nodes, properties);
        if smooth {
            road.apply_smooth_tangents(0.32);
        }
        self.roads.push(road);
        Some(id)
    }

    /// Reinsere uma via completa (usado por undo/redo). Garante que os contadores de ID
    /// continuem à frente dos IDs presentes na via.
    pub fn insert_road_at(&mut self, index: usize, road: Road) {
        self.next_road_id = self.next_road_id.max(road.id.0 + 1);
        for n in &road.nodes {
            self.next_node_id = self.next_node_id.max(n.id.0 + 1);
        }
        let index = index.min(self.roads.len());
        self.roads.insert(index, road);
    }

    /// Remove e devolve a via junto com sua posição original (para desfazer a remoção).
    pub fn take_road(&mut self, id: RoadId) -> Option<(usize, Road)> {
        let pos = self.roads.iter().position(|r| r.id == id)?;
        Some((pos, self.roads.remove(pos)))
    }

    /// Substitui a via de mesmo ID, devolvendo a versão anterior.
    pub fn replace_road(&mut self, road: Road) -> Option<Road> {
        let slot = self.roads.iter_mut().find(|r| r.id == road.id)?;
        Some(std::mem::replace(slot, road))
    }

    pub fn find_road(&self, id: RoadId) -> Option<&Road> {
        self.roads.iter().find(|r| r.id == id)
    }

    pub fn find_road_mut(&mut self, id: RoadId) -> Option<&mut Road> {
        self.roads.iter_mut().find(|r| r.id == id)
    }

    pub fn remove_road(&mut self, id: RoadId) -> bool {
        self.take_road(id).is_some()
    }

    /// Testa colisão com qualquer nó de controle existente dentro do raio `max_dist_meters`.
    pub fn hit_test_node(&self, world_pos: Point2D, max_dist_meters: f64) -> Option<(RoadId, usize)> {
        let mut best: Option<(RoadId, usize, f64)> = None;
        for road in &self.roads {
            for (idx, node) in road.nodes.iter().enumerate() {
                let d = node.position.distance_to(world_pos);
                if d <= max_dist_meters && best.is_none_or(|(_, _, bd)| d < bd) {
                    best = Some((road.id, idx, d));
                }
            }
        }
        best.map(|(id, idx, _)| (id, idx))
    }

    /// Testa colisão com as alças Bézier da via selecionada.
    pub fn hit_test_handle(
        &self,
        road_id: RoadId,
        world_pos: Point2D,
        max_dist_meters: f64,
    ) -> Option<(usize, HandleKind)> {
        let road = self.find_road(road_id)?;
        let mut best: Option<(usize, HandleKind, f64)> = None;

        for (idx, node) in road.nodes.iter().enumerate() {
            if let Some(h_in) = node.world_handle_in() {
                let d = h_in.distance_to(world_pos);
                if d <= max_dist_meters && best.is_none_or(|(_, _, bd)| d < bd) {
                    best = Some((idx, HandleKind::In, d));
                }
            }
            if let Some(h_out) = node.world_handle_out() {
                let d = h_out.distance_to(world_pos);
                if d <= max_dist_meters && best.is_none_or(|(_, _, bd)| d < bd) {
                    best = Some((idx, HandleKind::Out, d));
                }
            }
        }
        best.map(|(idx, kind, _)| (idx, kind))
    }

    /// Testa colisão com o corpo de uma via, considerando sua largura real.
    pub fn hit_test_road(
        &self,
        world_pos: Point2D,
        extra_tolerance_meters: f64,
    ) -> Option<(RoadId, usize, f64, Point2D)> {
        let mut best: Option<(RoadId, usize, f64, Point2D, f64)> = None;
        for road in &self.roads {
            let max_dist = road.properties.width_meters * 0.5 + extra_tolerance_meters;
            if let Some(aabb) = road.bounding_box() {
                if !aabb.expand(extra_tolerance_meters).contains(world_pos) {
                    continue;
                }
            }
            if let Some((seg_idx, t, pt, dist)) = road.closest_point(world_pos) {
                if dist <= max_dist && best.is_none_or(|(_, _, _, _, bd)| dist < bd) {
                    best = Some((road.id, seg_idx, t, pt, dist));
                }
            }
        }
        best.map(|(id, seg, t, pt, _)| (id, seg, t, pt))
    }

    pub fn move_node(&mut self, road_id: RoadId, node_idx: usize, new_pos: Point2D) -> bool {
        let Some(road) = self.find_road_mut(road_id) else {
            return false;
        };
        let Some(node) = road.nodes.get_mut(node_idx) else {
            return false;
        };
        node.position = new_pos;
        true
    }

    /// Move uma alça Bézier em coordenadas do mundo; se o nó estiver em modo `smooth`
    /// e existir a alça oposta, alinha-a (G1) mantendo sua magnitude.
    pub fn move_handle(
        &mut self,
        road_id: RoadId,
        node_idx: usize,
        kind: HandleKind,
        world_handle_pos: Point2D,
    ) -> bool {
        let Some(road) = self.find_road_mut(road_id) else {
            return false;
        };
        let Some(node) = road.nodes.get_mut(node_idx) else {
            return false;
        };

        let offset = world_handle_pos - node.position;
        let smooth = node.smooth;
        let (own, opposite) = match kind {
            HandleKind::In => (&mut node.handle_in, &mut node.handle_out),
            HandleKind::Out => (&mut node.handle_out, &mut node.handle_in),
        };
        *own = Some(offset);
        if smooth {
            if let (Some(unit), Some(opp)) = (offset.normalized(), *opposite) {
                let len = opp.length();
                let len = if len > 1e-6 { len } else { offset.length() };
                *opposite = Some(unit * -len);
            }
        }
        true
    }

    /// Insere um novo nó no segmento `seg_idx` no parâmetro `t`, preservando exatamente
    /// a geometria da curva Bézier por subdivisão de De Casteljau.
    /// Valida antes de alocar o ID, para não queimar IDs em caso de falha.
    pub fn insert_node_on_road(&mut self, road_id: RoadId, seg_idx: usize, t: f64) -> Option<usize> {
        let t_clamped = t.clamp(0.05, 0.95);
        let curve = self.find_road(road_id)?.segment_curve(seg_idx)?;
        let new_id = self.alloc_node_id();
        let road = self.find_road_mut(road_id)?;
        let (left, right) = curve.split(t_clamped);

        let insert_pos = left.p3;
        // O novo nó herda o nível do nó mais próximo do ponto de inserção.
        let level = road.level_at(seg_idx, t_clamped);
        road.nodes[seg_idx].handle_out = Some(left.p1 - left.p0);
        road.nodes[seg_idx + 1].handle_in = Some(right.p2 - right.p3);

        let new_node = RoadNode {
            id: new_id,
            position: insert_pos,
            handle_in: Some(left.p2 - insert_pos),
            handle_out: Some(right.p1 - insert_pos),
            smooth: true,
            level,
        };

        let new_index = seg_idx + 1;
        road.nodes.insert(new_index, new_node);
        Some(new_index)
    }

    /// Remove um nó de uma via. Se restar menos de 2 nós, remove a via inteira.
    pub fn remove_node_from_road(&mut self, road_id: RoadId, node_idx: usize) -> bool {
        let Some(pos) = self.roads.iter().position(|r| r.id == road_id) else {
            return false;
        };
        if node_idx >= self.roads[pos].nodes.len() {
            return false;
        }
        self.roads[pos].nodes.remove(node_idx);
        if self.roads[pos].nodes.len() < 2 {
            self.roads.remove(pos);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point2D {
        Point2D::new(x, y)
    }

    fn props() -> RoadProperties {
        RoadProperties::from_category("Teste", RoadCategory::Avenue)
    }

    #[test]
    fn default_network_starts_ids_at_one() {
        let mut net = RoadNetwork::default();
        let id = net.add_road_from_positions(&[p(0.0, 0.0), p(10.0, 0.0)], props(), false).unwrap();
        assert_eq!(id, RoadId(1));
        assert_eq!(net.roads()[0].nodes[0].id, NodeId(1));
    }

    #[test]
    fn highway_is_wider_than_arterial() {
        assert!(RoadCategory::Highway.default_width_meters() > RoadCategory::Arterial.default_width_meters());
        assert!(RoadCategory::Expressway.default_width_meters() > RoadCategory::Highway.default_width_meters());
    }

    #[test]
    fn insert_node_preserves_curve_shape() {
        let mut net = RoadNetwork::new();
        let id = net
            .add_road_from_positions(&[p(0.0, 0.0), p(100.0, 50.0), p(200.0, 0.0)], props(), true)
            .unwrap();
        let before = net.find_road(id).unwrap().sample_centerline(0.01);
        net.insert_node_on_road(id, 0, 0.4).unwrap();
        let road = net.find_road(id).unwrap();
        assert_eq!(road.nodes.len(), 4);
        // Todo ponto da curva original deve estar sobre a nova curva (distância ~0).
        for pt in before.iter().step_by(5) {
            let (_, _, d) = road.closest_point(*pt).map(|(a, b, c, d)| (a, (b, c), d)).unwrap();
            assert!(d < 0.05, "desvio {d} m após inserir nó");
        }
    }

    #[test]
    fn failed_insert_does_not_burn_node_ids() {
        let mut net = RoadNetwork::new();
        let id = net.add_road_from_positions(&[p(0.0, 0.0), p(10.0, 0.0)], props(), false).unwrap();
        assert!(net.insert_node_on_road(id, 5, 0.5).is_none());
        assert!(net.insert_node_on_road(RoadId(99), 0, 0.5).is_none());
        assert_eq!(net.alloc_node_id(), NodeId(3)); // só os 2 nós iniciais foram usados
    }

    #[test]
    fn inserted_node_inherits_level() {
        let mut net = RoadNetwork::new();
        let id = net.add_road_from_positions(&[p(0.0, 0.0), p(100.0, 0.0)], props(), false).unwrap();
        for n in &mut net.find_road_mut(id).unwrap().nodes {
            n.level = 1;
        }
        let idx = net.insert_node_on_road(id, 0, 0.5).unwrap();
        assert_eq!(net.find_road(id).unwrap().nodes[idx].level, 1);
    }

    #[test]
    fn move_handle_aligns_opposite_when_smooth() {
        let mut net = RoadNetwork::new();
        let id = net
            .add_road_from_positions(&[p(0.0, 0.0), p(100.0, 0.0), p(200.0, 0.0)], props(), true)
            .unwrap();
        let opp_len = net.find_road(id).unwrap().nodes[1].handle_out.unwrap().length();
        assert!(net.move_handle(id, 1, HandleKind::In, p(100.0, 30.0) + p(0.0, 0.0)));
        let node = &net.find_road(id).unwrap().nodes[1];
        let hin = node.handle_in.unwrap();
        let hout = node.handle_out.unwrap();
        // alças opostas (anti-paralelas) e magnitude da oposta preservada
        assert!(hin.perp_dot(hout).abs() < 1e-9);
        assert!(hin.dot(hout) < 0.0);
        assert!((hout.length() - opp_len).abs() < 1e-9);
    }

    #[test]
    fn move_handle_without_opposite_does_not_invent_one() {
        let mut net = RoadNetwork::new();
        let id = net.add_road_from_positions(&[p(0.0, 0.0), p(100.0, 0.0)], props(), false).unwrap();
        assert!(net.move_handle(id, 0, HandleKind::Out, p(10.0, 10.0)));
        assert!(net.find_road(id).unwrap().nodes[0].handle_in.is_none());
    }

    #[test]
    fn smooth_tangents_clear_stale_handles_on_u_turn() {
        let mut net = RoadNetwork::new();
        let id = net
            .add_road_from_positions(&[p(0.0, 0.0), p(50.0, 0.0), p(0.0, 0.0)], props(), false)
            .unwrap();
        let road = net.find_road_mut(id).unwrap();
        road.nodes[1].handle_in = Some(p(-5.0, 0.0));
        road.nodes[1].handle_out = Some(p(5.0, 0.0));
        road.apply_smooth_tangents(0.3);
        assert!(road.nodes[1].handle_in.is_none() && road.nodes[1].handle_out.is_none());
    }

    #[test]
    fn take_and_insert_road_roundtrip() {
        let mut net = RoadNetwork::new();
        let a = net.add_road_from_positions(&[p(0.0, 0.0), p(10.0, 0.0)], props(), false).unwrap();
        let b = net.add_road_from_positions(&[p(0.0, 5.0), p(10.0, 5.0)], props(), false).unwrap();
        let (idx, road) = net.take_road(a).unwrap();
        assert_eq!(idx, 0);
        net.insert_road_at(idx, road);
        assert_eq!(net.roads()[0].id, a);
        assert_eq!(net.roads()[1].id, b);
    }

    #[test]
    fn v1_save_without_level_still_deserializes() {
        let ron_src = "(id:(1),position:(x:1.0,y:2.0),handle_in:None,handle_out:None,smooth:true)";
        let node: RoadNode = ron::from_str(ron_src).unwrap();
        assert_eq!(node.level, 0);
    }

    #[test]
    fn cross_section_consistent_with_properties() {
        let pr = props();
        let cs = pr.cross_section();
        assert_eq!(cs.travel_lane_count(), pr.lanes as usize);
        assert!((cs.carriageway_width() - pr.width_meters).abs() < 1e-9);
    }
}
