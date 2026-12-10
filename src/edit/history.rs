//! Undo/redo por comandos reversíveis sobre a `RoadNetwork`.
//!
//! Decisão de arquitetura: cada comando guarda o estado completo (antes/depois) das
//! **vias afetadas**, não deltas finos. Vias têm poucos nós, então é barato, trivialmente
//! correto (sem inverter operações geométricas com ponto flutuante) e funciona para
//! qualquer edição futura (inserir nó, mover alça, mudar propriedades, mudar nível).
//!
//! Arrastes contínuos (mover nó/alça) mutam a rede diretamente durante o gesto; ao soltar
//! o mouse a aplicação chama [`History::commit_replace`] com o snapshot de antes e o estado
//! atual — um único passo de undo por gesto.

use crate::infrastructure::{Road, RoadId, RoadNetwork};

#[derive(Debug, Clone, PartialEq)]
pub enum EditCommand {
    /// Via adicionada na posição `index` da lista.
    AddRoad { road: Road, index: usize },
    /// Via removida da posição `index` da lista.
    RemoveRoad { road: Road, index: usize },
    /// Via editada: estados antes e depois (mesmo `RoadId`).
    ReplaceRoad { before: Road, after: Road },
}

impl EditCommand {
    pub fn affected_road(&self) -> RoadId {
        match self {
            Self::AddRoad { road, .. } | Self::RemoveRoad { road, .. } => road.id,
            Self::ReplaceRoad { after, .. } => after.id,
        }
    }

    /// Comando inverso (desfaz este).
    fn inverse(&self) -> Self {
        match self {
            Self::AddRoad { road, index } => Self::RemoveRoad { road: road.clone(), index: *index },
            Self::RemoveRoad { road, index } => Self::AddRoad { road: road.clone(), index: *index },
            Self::ReplaceRoad { before, after } => {
                Self::ReplaceRoad { before: after.clone(), after: before.clone() }
            }
        }
    }

    /// Aplica o comando. Retorna `false` se a rede não está no estado esperado.
    fn apply(&self, net: &mut RoadNetwork) -> bool {
        match self {
            Self::AddRoad { road, index } => {
                if net.find_road(road.id).is_some() {
                    return false;
                }
                net.insert_road_at(*index, road.clone());
                true
            }
            Self::RemoveRoad { road, .. } => net.take_road(road.id).is_some(),
            Self::ReplaceRoad { after, .. } => net.replace_road(after.clone()).is_some(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct History {
    undo: Vec<EditCommand>,
    redo: Vec<EditCommand>,
    limit: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::new(200)
    }
}

impl History {
    pub fn new(limit: usize) -> Self {
        Self { undo: Vec::new(), redo: Vec::new(), limit: limit.max(1) }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    fn push_undo(&mut self, cmd: EditCommand) {
        self.undo.push(cmd);
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Registra um comando **já aplicado** à rede (p. ex. fim de um arraste).
    pub fn record(&mut self, cmd: EditCommand) {
        self.push_undo(cmd);
    }

    /// Registra o fim de uma edição contínua. Não registra nada se a via não mudou.
    pub fn commit_replace(&mut self, before: Road, after: Road) -> bool {
        if before == after {
            return false;
        }
        self.push_undo(EditCommand::ReplaceRoad { before, after });
        true
    }

    /// Aplica e registra um comando. Retorna a via afetada (para invalidar caches).
    pub fn execute(&mut self, net: &mut RoadNetwork, cmd: EditCommand) -> Option<RoadId> {
        if !cmd.apply(net) {
            return None;
        }
        let id = cmd.affected_road();
        self.push_undo(cmd);
        Some(id)
    }

    /// Cria uma via e registra o passo de undo.
    pub fn add_road(
        &mut self,
        net: &mut RoadNetwork,
        positions: &[crate::geometry::Point2D],
        properties: crate::infrastructure::RoadProperties,
        smooth: bool,
    ) -> Option<RoadId> {
        let id = net.add_road_from_positions(positions, properties, smooth)?;
        let index = net.roads().len() - 1;
        let road = net.find_road(id)?.clone();
        self.push_undo(EditCommand::AddRoad { road, index });
        Some(id)
    }

    /// Remove uma via e registra o passo de undo.
    pub fn remove_road(&mut self, net: &mut RoadNetwork, id: RoadId) -> bool {
        let Some((index, road)) = net.take_road(id) else {
            return false;
        };
        self.push_undo(EditCommand::RemoveRoad { road, index });
        true
    }

    /// Desfaz o último comando. Retorna a via afetada.
    pub fn undo(&mut self, net: &mut RoadNetwork) -> Option<RoadId> {
        let cmd = self.undo.pop()?;
        let inv = cmd.inverse();
        if !inv.apply(net) {
            // Estado divergiu (edição fora do histórico): descarta o passo.
            return None;
        }
        let id = cmd.affected_road();
        self.redo.push(cmd);
        Some(id)
    }

    /// Refaz o último comando desfeito. Retorna a via afetada.
    pub fn redo(&mut self, net: &mut RoadNetwork) -> Option<RoadId> {
        let cmd = self.redo.pop()?;
        if !cmd.apply(net) {
            return None;
        }
        let id = cmd.affected_road();
        self.undo.push(cmd);
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point2D;
    use crate::infrastructure::{RoadCategory, RoadProperties};

    fn p(x: f64, y: f64) -> Point2D {
        Point2D::new(x, y)
    }
    fn props() -> RoadProperties {
        RoadProperties::from_category("T", RoadCategory::Local)
    }

    #[test]
    fn add_undo_redo() {
        let mut net = RoadNetwork::new();
        let mut h = History::default();
        let id = h.add_road(&mut net, &[p(0.0, 0.0), p(10.0, 0.0)], props(), true).unwrap();
        let snapshot = net.find_road(id).unwrap().clone();

        assert_eq!(h.undo(&mut net), Some(id));
        assert!(net.roads().is_empty());
        assert_eq!(h.redo(&mut net), Some(id));
        assert_eq!(net.find_road(id).unwrap(), &snapshot);
        // IDs não são reaproveitados depois de undo/redo.
        let id2 = h.add_road(&mut net, &[p(0.0, 5.0), p(10.0, 5.0)], props(), false).unwrap();
        assert_ne!(id, id2);
    }

    #[test]
    fn remove_restores_original_position() {
        let mut net = RoadNetwork::new();
        let mut h = History::default();
        let a = net.add_road_from_positions(&[p(0.0, 0.0), p(1.0, 0.0)], props(), false).unwrap();
        let b = net.add_road_from_positions(&[p(0.0, 1.0), p(1.0, 1.0)], props(), false).unwrap();
        assert!(h.remove_road(&mut net, a));
        h.undo(&mut net);
        assert_eq!(net.roads()[0].id, a);
        assert_eq!(net.roads()[1].id, b);
    }

    #[test]
    fn drag_gesture_is_single_undo_step() {
        let mut net = RoadNetwork::new();
        let mut h = History::default();
        let id = net.add_road_from_positions(&[p(0.0, 0.0), p(100.0, 0.0)], props(), true).unwrap();
        let before = net.find_road(id).unwrap().clone();
        for i in 1..=20 {
            net.move_node(id, 1, p(100.0, i as f64));
        }
        assert!(h.commit_replace(before.clone(), net.find_road(id).unwrap().clone()));
        h.undo(&mut net);
        assert_eq!(net.find_road(id).unwrap(), &before);
        assert!(!h.can_undo());
    }

    #[test]
    fn noop_edit_is_not_recorded() {
        let mut net = RoadNetwork::new();
        let mut h = History::default();
        let id = net.add_road_from_positions(&[p(0.0, 0.0), p(1.0, 0.0)], props(), false).unwrap();
        let r = net.find_road(id).unwrap().clone();
        assert!(!h.commit_replace(r.clone(), r));
        assert!(!h.can_undo());
    }

    #[test]
    fn new_edit_clears_redo_branch() {
        let mut net = RoadNetwork::new();
        let mut h = History::default();
        h.add_road(&mut net, &[p(0.0, 0.0), p(1.0, 0.0)], props(), false);
        h.undo(&mut net);
        assert!(h.can_redo());
        h.add_road(&mut net, &[p(0.0, 3.0), p(1.0, 3.0)], props(), false);
        assert!(!h.can_redo());
    }

    #[test]
    fn history_limit_is_enforced() {
        let mut net = RoadNetwork::new();
        let mut h = History::new(3);
        for i in 0..10 {
            h.add_road(&mut net, &[p(0.0, i as f64), p(1.0, i as f64)], props(), false);
        }
        let mut n = 0;
        while h.undo(&mut net).is_some() {
            n += 1;
        }
        assert_eq!(n, 3);
        assert_eq!(net.roads().len(), 7);
    }
}
