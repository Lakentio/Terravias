use std::time::{Duration, Instant};
use winit::keyboard::ModifiersState;

/// Estado bruto de entrada (mouse/teclado) usado pelo loop de eventos.
#[derive(Debug, Default)]
pub struct InputState {
    /// Posição do cursor em pixels físicos (origem no canto superior esquerdo).
    pub cursor_px: (f64, f64),
    pub left: bool,
    pub middle: bool,
    pub right: bool,
    pub modifiers: ModifiersState,
    pub space: bool,
    /// Há um arraste de pan em andamento.
    pub panning: bool,
    last_click: Option<(Instant, (f64, f64))>,
}

const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(350);
const DOUBLE_CLICK_SLOP_PX: f64 = 6.0;

impl InputState {
    pub fn ctrl(&self) -> bool {
        self.modifiers.control_key() || self.modifiers.super_key()
    }

    pub fn shift(&self) -> bool {
        self.modifiers.shift_key()
    }

    pub fn alt(&self) -> bool {
        self.modifiers.alt_key()
    }

    /// Registra um clique esquerdo e informa se forma um duplo clique com o anterior.
    pub fn register_click(&mut self, now: Instant, pos: (f64, f64)) -> bool {
        let double = self.last_click.is_some_and(|(t, p)| {
            now.duration_since(t) <= DOUBLE_CLICK_TIME
                && ((p.0 - pos.0).powi(2) + (p.1 - pos.1).powi(2)).sqrt() <= DOUBLE_CLICK_SLOP_PX
        });
        self.last_click = if double { None } else { Some((now, pos)) };
        double
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn double_click_detection() {
        let mut i = InputState::default();
        let t = Instant::now();
        assert!(!i.register_click(t, (100.0, 100.0)));
        assert!(i.register_click(t + Duration::from_millis(200), (102.0, 101.0)));
        // o terceiro clique começa uma nova sequência
        assert!(!i.register_click(t + Duration::from_millis(300), (102.0, 101.0)));
    }

    #[test]
    fn slow_or_distant_clicks_are_single() {
        let mut i = InputState::default();
        let t = Instant::now();
        i.register_click(t, (0.0, 0.0));
        assert!(!i.register_click(t + Duration::from_millis(600), (0.0, 0.0)));
        i.register_click(t + Duration::from_secs(2), (0.0, 0.0));
        assert!(!i.register_click(t + Duration::from_millis(2100), (50.0, 50.0)));
    }
}
