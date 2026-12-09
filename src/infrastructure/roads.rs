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
            Self::Boulevard => 24.0,
            Self::Highway => 15.0,
            Self::Expressway => 22.0,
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
}

impl RoadNode {
    pub fn new(id: NodeId, position: Point2D) -> Self {
        Self {
            id,
            position,
            handle_in: None,
            handle_out: None,
            smooth: true,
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
        Self {
            id,
            nodes,
            properties,
        }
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

        let p1 = a
            .world_handle_out()
            .unwrap_or_else(|| p0 + chord * (1.0 / 3.0));
        let p2 = b
            .world_handle_in()
            .unwrap_or_else(|| p0 + chord * (2.0 / 3.0));

        Some(CubicBezier2D::new(p0, p1, p2, p3))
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
        Aabb2D::from_points(pts).map(|b| b.expand(self.properties.width_meters * 0.5))
    }

    /// Calcula tangentes Catmull-Rom suaves para todos os nós internos da via.
    pub fn apply_smooth_tangents(&mut self, tension: f64) {
        let count = self.nodes.len();
        if count < 2 {
            return;
        }
        let factor = tension.clamp(0.05, 0.5);

        for i in 0..count {
            let p_prev = if i == 0 {
                self.nodes[0].position
            } else {
                self.nodes[i - 1].position
            };
            let p_curr = self.nodes[i].position;
            let p_next = if i + 1 >= count {
                self.nodes[count - 1].position
            } else {
                self.nodes[i + 1].position
            };

            let dir = p_next - p_prev;
            if i == 0 {
                let d_next = (p_next - p_curr) * factor;
                self.nodes[i].handle_in = None;
                self.nodes[i].handle_out = Some(d_next);
            } else if i + 1 == count {
                let d_prev = (p_prev - p_curr) * factor;
                self.nodes[i].handle_in = Some(d_prev);
                self.nodes[i].handle_out = None;
            } else {
                let dist_prev = p_curr.distance_to(p_prev);
                let dist_next = p_curr.distance_to(p_next);
                if let Some(unit) = dir.normalized() {
                    self.nodes[i].handle_in = Some(unit * (-dist_prev * factor));
                    self.nodes[i].handle_out = Some(unit * (dist_next * factor));
                    self.nodes[i].smooth = true;
                }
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
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoadNetwork {
    roads: Vec<Road>,
    next_road_id: u64,
    next_node_id: u64,
}

impl RoadNetwork {
    pub fn new() -> Self {
        Self {
            roads: Vec::new(),
            next_road_id: 1,
            next_node_id: 1,
        }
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

    pub fn find_road(&self, id: RoadId) -> Option<&Road> {
        self.roads.iter().find(|r| r.id == id)
    }

    pub fn find_road_mut(&mut self, id: RoadId) -> Option<&mut Road> {
        self.roads.iter_mut().find(|r| r.id == id)
    }

    pub fn remove_road(&mut self, id: RoadId) -> bool {
        let before = self.roads.len();
        self.roads.retain(|r| r.id != id);
        self.roads.len() != before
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

    /// Move uma alça Bézier em coordenadas do mundo; se o nó estiver em modo `smooth`,
    /// alinha automaticamente a alça oposta mantendo sua magnitude.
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
        match kind {
            HandleKind::In => {
                node.handle_in = Some(offset);
                if node.smooth {
                    if let Some(unit) = offset.normalized() {
                        let opposite_len = node
                            .handle_out
                            .map(|h| h.length())
                            .filter(|&len| len > 1e-6)
                            .unwrap_or_else(|| offset.length());
                        if node.handle_out.is_some() {
                            node.handle_out = Some(unit * (-opposite_len));
                        }
                    }
                }
            }
            HandleKind::Out => {
                node.handle_out = Some(offset);
                if node.smooth {
                    if let Some(unit) = offset.normalized() {
                        let opposite_len = node
                            .handle_in
                            .map(|h| h.length())
                            .filter(|&len| len > 1e-6)
                            .unwrap_or_else(|| offset.length());
                        if node.handle_in.is_some() {
                            node.handle_in = Some(unit * (-opposite_len));
                        }
                    }
                }
            }
        }
        true
    }

    /// Insere um novo nó no segmento `seg_idx` no parâmetro `t`, preservando exatamente
    /// a geometria da curva Bézier por subdivisão de De Casteljau.
    pub fn insert_node_on_road(&mut self, road_id: RoadId, seg_idx: usize, t: f64) -> Option<usize> {
        let t_clamped = t.clamp(0.05, 0.95);
        let new_id = self.alloc_node_id();
        let road = self.find_road_mut(road_id)?;
        let curve = road.segment_curve(seg_idx)?;
        let (left, right) = curve.split(t_clamped);

        let insert_pos = left.p3;
        road.nodes[seg_idx].handle_out = Some(left.p1 - left.p0);
        road.nodes[seg_idx + 1].handle_in = Some(right.p2 - right.p3);

        let new_node = RoadNode {
            id: new_id,
            position: insert_pos,
            handle_in: Some(left.p2 - insert_pos),
            handle_out: Some(right.p1 - insert_pos),
            smooth: true,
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
