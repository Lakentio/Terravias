//! Lógica de edição (ferramentas, seleção, arraste) independente de janela e GPU.
//! Toda mutação passa pelo `History`, então undo/redo cobre desenho, remoção, inserção de
//! nós, arraste de nós/alças e edição de propriedades.

use crate::edit::{EditCommand, History};
use crate::geometry::Point2D;
use crate::infrastructure::{
    HandleKind, Road, RoadCategory, RoadId, RoadNetwork, RoadNode, RoadProperties,
};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    DrawRoad,
}

#[derive(Debug, Clone)]
enum Drag {
    Node { road: RoadId, idx: usize, before: Road },
    Handle { road: RoadId, idx: usize, kind: HandleKind, before: Road },
}

/// Edição de propriedades via UI: vários ajustes seguidos viram um único passo de undo.
#[derive(Debug, Clone)]
struct PendingEdit {
    before: Road,
    last_change: Instant,
}

const PENDING_IDLE: Duration = Duration::from_millis(600);

pub struct Editor {
    pub network: RoadNetwork,
    pub history: History,
    pub tool: Tool,
    pub category: RoadCategory,
    pub smooth_new_roads: bool,
    pub draw_points: Vec<Point2D>,
    pub cursor: Point2D,
    pub selected_road: Option<RoadId>,
    pub selected_node: Option<usize>,
    drag: Option<Drag>,
    pending: Option<PendingEdit>,
    dirty: Vec<RoadId>,
    /// Incrementa a cada mudança concluída na geometria (para recalcular topologia).
    pub revision: u64,
    road_counter: u32,
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

impl Editor {
    pub fn new() -> Self {
        Self {
            network: RoadNetwork::new(),
            history: History::default(),
            tool: Tool::Select,
            category: RoadCategory::Residential,
            smooth_new_roads: true,
            draw_points: Vec::new(),
            cursor: Point2D::ZERO,
            selected_road: None,
            selected_node: None,
            drag: None,
            pending: None,
            dirty: Vec::new(),
            revision: 0,
            road_counter: 0,
        }
    }

    /// Vias alteradas desde a última chamada (para invalidar caches de tesselação).
    pub fn take_dirty(&mut self) -> Vec<RoadId> {
        std::mem::take(&mut self.dirty)
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    fn mark(&mut self, id: RoadId) {
        if !self.dirty.contains(&id) {
            self.dirty.push(id);
        }
    }

    fn changed(&mut self, id: RoadId) {
        self.mark(id);
        self.revision += 1;
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.flush_pending();
        if tool != Tool::DrawRoad {
            self.draw_points.clear();
        }
        self.tool = tool;
    }

    pub fn selected(&self) -> Option<&Road> {
        self.network.find_road(self.selected_road?)
    }

    fn select(&mut self, road: Option<RoadId>, node: Option<usize>) {
        if self.selected_road != road {
            self.flush_pending();
        }
        self.selected_road = road;
        self.selected_node = node;
    }

    /// Ponto de snap: nó de qualquer via a menos de `tol_m` (exceto o nó em arraste).
    pub fn snap(&self, p: Point2D, tol_m: f64, exclude: Option<(RoadId, usize)>) -> Point2D {
        let mut best: Option<(f64, Point2D)> = None;
        for road in self.network.roads() {
            for (i, n) in road.nodes.iter().enumerate() {
                if exclude == Some((road.id, i)) {
                    continue;
                }
                let d = n.position.distance_to(p);
                if d <= tol_m && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, n.position));
                }
            }
        }
        best.map(|(_, pos)| pos).unwrap_or(p)
    }

    // ---------------------------------------------------------------- ponteiro

    pub fn pointer_moved(&mut self, world: Point2D, tol_m: f64, snap_enabled: bool) {
        self.cursor = if self.tool == Tool::DrawRoad && snap_enabled { self.snap(world, tol_m, None) } else { world };
        match self.drag.clone() {
            Some(Drag::Node { road, idx, .. }) => {
                let pos = if snap_enabled { self.snap(world, tol_m, Some((road, idx))) } else { world };
                self.network.move_node(road, idx, pos);
                self.mark(road);
            }
            Some(Drag::Handle { road, idx, kind, .. }) => {
                self.network.move_handle(road, idx, kind, world);
                self.mark(road);
            }
            None => {}
        }
    }

    pub fn pointer_pressed(&mut self, world: Point2D, tol_m: f64, double_click: bool, snap_enabled: bool) {
        self.flush_pending();
        match self.tool {
            Tool::DrawRoad => {
                let p = if snap_enabled { self.snap(world, tol_m, None) } else { world };
                if self.draw_points.last().is_none_or(|l| l.distance_to(p) > 1e-3) {
                    self.draw_points.push(p);
                }
            }
            Tool::Select => self.press_select(world, tol_m, double_click),
        }
    }

    fn press_select(&mut self, world: Point2D, tol_m: f64, double_click: bool) {
        // 1) alças da via selecionada
        if let Some(rid) = self.selected_road {
            if let Some((idx, kind)) = self.network.hit_test_handle(rid, world, tol_m) {
                let before = self.network.find_road(rid).cloned().unwrap();
                self.drag = Some(Drag::Handle { road: rid, idx, kind, before });
                self.selected_node = Some(idx);
                return;
            }
        }
        // 2) nós
        if let Some((rid, idx)) = self.network.hit_test_node(world, tol_m) {
            self.select(Some(rid), Some(idx));
            let before = self.network.find_road(rid).cloned().unwrap();
            self.drag = Some(Drag::Node { road: rid, idx, before });
            return;
        }
        // 3) corpo da via
        if let Some((rid, seg, t, _)) = self.network.hit_test_road(world, tol_m) {
            if double_click && self.selected_road == Some(rid) {
                let before = self.network.find_road(rid).cloned().unwrap();
                if let Some(new_idx) = self.network.insert_node_on_road(rid, seg, t) {
                    let after = self.network.find_road(rid).cloned().unwrap();
                    self.history.commit_replace(before, after);
                    self.selected_node = Some(new_idx);
                    self.changed(rid);
                }
            } else {
                self.select(Some(rid), None);
            }
            return;
        }
        self.select(None, None);
    }

    pub fn pointer_released(&mut self) {
        let Some(drag) = self.drag.take() else { return };
        let (road, before) = match drag {
            Drag::Node { road, before, .. } | Drag::Handle { road, before, .. } => (road, before),
        };
        if let Some(after) = self.network.find_road(road).cloned() {
            if self.history.commit_replace(before, after) {
                self.changed(road);
            }
        }
    }

    // ---------------------------------------------------------------- desenho

    /// Pré-visualização da via em desenho (inclui o ponto sob o cursor), já suavizada.
    pub fn preview_centerline(&self, tolerance_m: f64) -> Vec<Point2D> {
        let mut pts = self.draw_points.clone();
        if self.tool != Tool::DrawRoad || pts.is_empty() {
            return Vec::new();
        }
        if pts.last().is_none_or(|l| l.distance_to(self.cursor) > 1e-3) {
            pts.push(self.cursor);
        }
        if pts.len() < 2 {
            return pts;
        }
        let nodes: Vec<RoadNode> =
            pts.iter().enumerate().map(|(i, &p)| RoadNode::new(crate::infrastructure::NodeId(i as u64), p)).collect();
        let mut road = Road::new(RoadId(0), nodes, RoadProperties::from_category("", self.category.clone()));
        if self.smooth_new_roads {
            road.apply_smooth_tangents(0.32);
        }
        road.sample_centerline(tolerance_m)
    }

    /// Conclui a via em desenho (Enter / botão direito). Retorna o ID criado.
    pub fn finish_draw(&mut self) -> Option<RoadId> {
        let pts = std::mem::take(&mut self.draw_points);
        if pts.len() < 2 {
            return None;
        }
        self.road_counter += 1;
        let name = format!("{} {}", self.category.label(), self.road_counter);
        let props = RoadProperties::from_category(name, self.category.clone());
        let id = self.history.add_road(&mut self.network, &pts, props, self.smooth_new_roads)?;
        self.select(Some(id), None);
        self.changed(id);
        Some(id)
    }

    pub fn cancel(&mut self) {
        if self.drag.is_some() {
            // Cancela arraste restaurando o estado anterior.
            if let Some(Drag::Node { before, road, .. } | Drag::Handle { before, road, .. }) = self.drag.take() {
                self.network.replace_road(before);
                self.mark(road);
            }
        } else if !self.draw_points.is_empty() {
            self.draw_points.clear();
        } else {
            self.select(None, None);
        }
    }

    // ---------------------------------------------------------------- comandos

    /// Remove o nó selecionado (ou a via inteira com `whole_road`).
    pub fn delete_selection(&mut self, whole_road: bool) {
        self.flush_pending();
        let Some(rid) = self.selected_road else { return };
        let Some(before) = self.network.find_road(rid).cloned() else { return };
        match (self.selected_node, whole_road) {
            (Some(idx), false) if before.nodes.len() > 2 => {
                self.network.remove_node_from_road(rid, idx);
                if let Some(after) = self.network.find_road(rid).cloned() {
                    self.history.commit_replace(before, after);
                }
                self.selected_node = None;
            }
            _ => {
                self.history.remove_road(&mut self.network, rid);
                self.selected_road = None;
                self.selected_node = None;
            }
        }
        self.changed(rid);
    }

    pub fn undo(&mut self) {
        self.flush_pending();
        if let Some(id) = self.history.undo(&mut self.network) {
            self.after_history(id);
        }
    }

    pub fn redo(&mut self) {
        self.flush_pending();
        if let Some(id) = self.history.redo(&mut self.network) {
            self.after_history(id);
        }
    }

    fn after_history(&mut self, id: RoadId) {
        self.changed(id);
        if self.network.find_road(id).is_none() && self.selected_road == Some(id) {
            self.selected_road = None;
            self.selected_node = None;
        }
        if let Some(r) = self.selected() {
            if self.selected_node.is_some_and(|n| n >= r.nodes.len()) {
                self.selected_node = None;
            }
        }
    }

    // ---------------------------------------------------- edição de propriedades

    /// Aplica uma edição às propriedades/nós da via selecionada. Edições seguidas são
    /// agrupadas em um único passo de undo (fecha após 600 ms de inatividade).
    pub fn edit_selected(&mut self, now: Instant, f: impl FnOnce(&mut Road, Option<usize>)) -> bool {
        let Some(rid) = self.selected_road else { return false };
        let node = self.selected_node;
        let Some(road) = self.network.find_road_mut(rid) else { return false };
        let snapshot = road.clone();
        f(road, node);
        if *road == snapshot {
            return false;
        }
        match &mut self.pending {
            Some(p) if p.before.id == rid => p.last_change = now,
            _ => {
                self.flush_pending();
                self.pending = Some(PendingEdit { before: snapshot, last_change: now });
            }
        }
        self.mark(rid);
        true
    }

    /// Fecha a edição pendente se estiver inativa (chamar a cada quadro).
    pub fn tick(&mut self, now: Instant) {
        if self.pending.as_ref().is_some_and(|p| now.duration_since(p.last_change) >= PENDING_IDLE) {
            self.flush_pending();
        }
    }

    pub fn flush_pending(&mut self) {
        if let Some(p) = self.pending.take() {
            if let Some(after) = self.network.find_road(p.before.id).cloned() {
                let id = after.id;
                if self.history.commit_replace(p.before, after) {
                    self.changed(id);
                }
            }
        }
    }

    pub fn has_pending_edit(&self) -> bool {
        self.pending.is_some()
    }
}

#[allow(dead_code)]
fn _assert_command_is_used(_: EditCommand) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point2D {
        Point2D::new(x, y)
    }

    fn draw(ed: &mut Editor, pts: &[Point2D]) -> RoadId {
        ed.set_tool(Tool::DrawRoad);
        for &q in pts {
            ed.pointer_moved(q, 3.0, true);
            ed.pointer_pressed(q, 3.0, false, true);
        }
        let id = ed.finish_draw().unwrap();
        ed.set_tool(Tool::Select);
        id
    }

    #[test]
    fn draw_road_select_and_undo_redo() {
        let mut ed = Editor::new();
        let id = draw(&mut ed, &[p(0.0, 0.0), p(50.0, 20.0), p(100.0, 0.0)]);
        assert_eq!(ed.network.roads().len(), 1);
        assert_eq!(ed.selected_road, Some(id));
        ed.undo();
        assert!(ed.network.roads().is_empty() && ed.selected_road.is_none());
        ed.redo();
        assert_eq!(ed.network.roads().len(), 1);
    }

    #[test]
    fn finishing_with_one_point_creates_nothing() {
        let mut ed = Editor::new();
        ed.set_tool(Tool::DrawRoad);
        ed.pointer_pressed(p(0.0, 0.0), 3.0, false, true);
        assert!(ed.finish_draw().is_none());
        assert!(ed.network.roads().is_empty());
    }

    #[test]
    fn drawing_snaps_to_existing_node() {
        let mut ed = Editor::new();
        draw(&mut ed, &[p(0.0, 0.0), p(100.0, 0.0)]);
        let b = draw(&mut ed, &[p(101.5, 1.0), p(150.0, 50.0)]);
        let first = ed.network.find_road(b).unwrap().nodes[0].position;
        assert_eq!(first, p(100.0, 0.0));
    }

    #[test]
    fn dragging_a_node_is_one_undo_step() {
        let mut ed = Editor::new();
        let id = draw(&mut ed, &[p(0.0, 0.0), p(100.0, 0.0)]);
        ed.pointer_pressed(p(100.5, 0.0), 3.0, false, true);
        assert!(ed.is_dragging());
        for i in 1..=10 {
            ed.pointer_moved(p(100.0, i as f64 * 2.0), 3.0, false);
        }
        ed.pointer_released();
        assert_eq!(ed.network.find_road(id).unwrap().nodes[1].position, p(100.0, 20.0));
        ed.undo(); // desfaz o arraste inteiro
        assert_eq!(ed.network.find_road(id).unwrap().nodes[1].position, p(100.0, 0.0));
        ed.undo(); // desfaz a criação
        assert!(ed.network.roads().is_empty());
    }

    #[test]
    fn escape_cancels_drag_without_history() {
        let mut ed = Editor::new();
        let id = draw(&mut ed, &[p(0.0, 0.0), p(100.0, 0.0)]);
        ed.pointer_pressed(p(100.0, 0.0), 3.0, false, true);
        ed.pointer_moved(p(100.0, 50.0), 3.0, false);
        ed.cancel();
        assert_eq!(ed.network.find_road(id).unwrap().nodes[1].position, p(100.0, 0.0));
        ed.pointer_released();
        ed.undo();
        assert!(ed.network.roads().is_empty()); // o único passo no histórico é a criação
    }

    #[test]
    fn double_click_inserts_node_on_selected_road() {
        let mut ed = Editor::new();
        let id = draw(&mut ed, &[p(0.0, 0.0), p(200.0, 0.0)]);
        ed.pointer_pressed(p(100.0, 1.0), 3.0, true, true);
        let r = ed.network.find_road(id).unwrap();
        assert_eq!(r.nodes.len(), 3);
        ed.undo();
        assert_eq!(ed.network.find_road(id).unwrap().nodes.len(), 2);
    }

    #[test]
    fn delete_node_then_whole_road() {
        let mut ed = Editor::new();
        let id = draw(&mut ed, &[p(0.0, 0.0), p(50.0, 0.0), p(100.0, 0.0)]);
        ed.pointer_pressed(p(50.0, 0.0), 3.0, false, true);
        ed.pointer_released();
        ed.delete_selection(false);
        assert_eq!(ed.network.find_road(id).unwrap().nodes.len(), 2);
        ed.delete_selection(false); // só 2 nós: remove a via
        assert!(ed.network.roads().is_empty());
        ed.undo();
        assert_eq!(ed.network.find_road(id).unwrap().nodes.len(), 2);
        ed.undo();
        assert_eq!(ed.network.find_road(id).unwrap().nodes.len(), 3);
    }

    #[test]
    fn handle_drag_is_recorded() {
        let mut ed = Editor::new();
        let id = draw(&mut ed, &[p(0.0, 0.0), p(100.0, 0.0), p(200.0, 0.0)]);
        let hout = ed.network.find_road(id).unwrap().nodes[1].world_handle_out().unwrap();
        ed.pointer_pressed(hout, 3.0, false, true);
        assert!(ed.is_dragging());
        ed.pointer_moved(p(130.0, 40.0), 3.0, false);
        ed.pointer_released();
        assert_eq!(ed.network.find_road(id).unwrap().nodes[1].world_handle_out().unwrap(), p(130.0, 40.0));
        ed.undo();
        assert_eq!(ed.network.find_road(id).unwrap().nodes[1].world_handle_out().unwrap(), hout);
    }

    #[test]
    fn property_edits_coalesce_into_one_undo_step() {
        let mut ed = Editor::new();
        let id = draw(&mut ed, &[p(0.0, 0.0), p(100.0, 0.0)]);
        let t0 = Instant::now();
        for i in 0..10 {
            ed.edit_selected(t0 + Duration::from_millis(i * 20), |r, _| r.properties.width_meters = 8.0 + i as f64);
        }
        assert!(ed.has_pending_edit());
        ed.tick(t0 + Duration::from_secs(2));
        assert!(!ed.has_pending_edit());
        assert_eq!(ed.network.find_road(id).unwrap().properties.width_meters, 17.0);
        ed.undo();
        assert_eq!(ed.network.find_road(id).unwrap().properties.width_meters, 8.0);
    }

    #[test]
    fn dirty_and_revision_track_changes() {
        let mut ed = Editor::new();
        let rev = ed.revision;
        let id = draw(&mut ed, &[p(0.0, 0.0), p(100.0, 0.0)]);
        assert!(ed.revision > rev);
        assert_eq!(ed.take_dirty(), vec![id]);
        assert!(ed.take_dirty().is_empty());
    }

    #[test]
    fn preview_includes_cursor() {
        let mut ed = Editor::new();
        ed.set_tool(Tool::DrawRoad);
        ed.pointer_pressed(p(0.0, 0.0), 3.0, false, true);
        ed.pointer_moved(p(100.0, 0.0), 3.0, true);
        let pv = ed.preview_centerline(0.1);
        assert!(pv.len() >= 2);
        assert_eq!(*pv.last().unwrap(), p(100.0, 0.0));
    }
}
