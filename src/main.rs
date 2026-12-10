use terravias::application::App;
use tracing_subscriber::EnvFilter;
use winit::event_loop::{ControlFlow, EventLoop};

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,wgpu_core=warn,wgpu_hal=warn,naga=warn,egui=warn")),
        )
        .init();

    let event_loop = match EventLoop::new() {
        Ok(el) => el,
        Err(e) => {
            eprintln!("não foi possível criar o loop de eventos: {e}");
            std::process::exit(1);
        }
    };
    // Redesenha apenas sob demanda (eventos de entrada / pedidos de repaint do egui).
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App::default();
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("erro no loop de eventos: {e}");
        std::process::exit(1);
    }
}
