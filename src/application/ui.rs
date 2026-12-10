//! Interface egui: barra de ferramentas, painel de propriedades, rótulos cartográficos,
//! legenda de escala e barra de status.

use super::editor::{Editor, Tool};
use crate::geometry::Point2D;
use crate::infrastructure::{Directionality, RoadCategory, RoadProperties, SurfaceType};
use crate::rendering::overlay::nice_spacing;
use crate::rendering::{Camera2D, GpuInfo, LayerVisibility, Viewport, VisualizationMode};
use std::time::Instant;

/// Informações somente-leitura exibidas na UI.
pub struct UiInfo<'a> {
    pub gpu: &'a GpuInfo,
    pub cursor: Point2D,
    pub zoom: f64,
    pub frame_ms: f32,
    pub draw_calls: u32,
    pub visible_roads: u32,
    pub cache_hits: u64,
    pub cache_builds: u64,
    pub junctions: usize,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct UiActions {
    pub reset_camera: bool,
    pub focus_selection: bool,
}

pub fn draw_ui(
    ctx: &egui::Context,
    editor: &mut Editor,
    layers: &mut LayerVisibility,
    mode: &mut VisualizationMode,
    info: &UiInfo,
    now: Instant,
) -> UiActions {
    let mut actions = UiActions::default();

    egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(editor.tool == Tool::Select, "🖱 Selecionar (V)").clicked() {
                editor.set_tool(Tool::Select);
            }
            if ui.selectable_label(editor.tool == Tool::DrawRoad, "✏ Desenhar via (R)").clicked() {
                editor.set_tool(Tool::DrawRoad);
            }
            ui.separator();
            if ui.add_enabled(editor.history.can_undo(), egui::Button::new("↶ Desfazer")).clicked() {
                editor.undo();
            }
            if ui.add_enabled(editor.history.can_redo(), egui::Button::new("↷ Refazer")).clicked() {
                editor.redo();
            }
            ui.separator();
            egui::ComboBox::from_id_salt("new_category").selected_text(editor.category.label().to_string()).show_ui(ui, |ui| {
                for c in RoadCategory::PRESETS {
                    ui.selectable_value(&mut editor.category, c.clone(), c.label());
                }
            });
            ui.checkbox(&mut editor.smooth_new_roads, "Curvas suaves");
            ui.separator();
            egui::ComboBox::from_id_salt("viz_mode").selected_text(format!("Modo: {}", mode.label())).show_ui(ui, |ui| {
                for m in VisualizationMode::ALL {
                    ui.selectable_value(mode, *m, m.label());
                }
            });
            if ui.button("⌂ Início").clicked() {
                actions.reset_camera = true;
            }
        });
    });

    egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.monospace(format!("X {:>10.2} m   Y {:>10.2} m", info.cursor.x, info.cursor.y));
            ui.separator();
            ui.monospace(format!("zoom {:.3} px/m", info.zoom));
            ui.separator();
            ui.monospace(format!("{:.1} ms | {} draws | {} vias visíveis | cache {}/{}", info.frame_ms, info.draw_calls, info.visible_roads, info.cache_hits, info.cache_builds));
            ui.separator();
            ui.monospace(format!("{} junções", info.junctions));
            ui.separator();
            ui.monospace(format!("{} · {} · {}", info.gpu.adapter_name, info.gpu.backend, info.gpu.device_type));
        });
    });

    egui::SidePanel::left("properties").default_width(260.0).show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Propriedades");
            road_properties(ui, editor, now, &mut actions);
            ui.add_space(8.0);
            egui::CollapsingHeader::new("Camadas").default_open(true).show(ui, |ui| {
                ui.checkbox(&mut layers.reference_scale_grid, "Grade de referência (G)");
                ui.checkbox(&mut layers.water_and_parks, "Água e parques");
                ui.checkbox(&mut layers.zones, "Zoneamento");
                ui.checkbox(&mut layers.buildings, "Edificações");
                ui.checkbox(&mut layers.roads, "Vias");
                ui.checkbox(&mut layers.road_centerlines, "Eixo das vias");
                ui.checkbox(&mut layers.editing_handles, "Nós, alças e junções");
            });
            ui.add_space(8.0);
            egui::CollapsingHeader::new("Atalhos").show(ui, |ui| {
                ui.label("V selecionar · R desenhar\nClique: ponto · Enter/botão direito: concluir\nEsc: cancelar · Del: remover nó · Shift+Del: remover via\nDuplo clique na via: inserir nó\nBotão do meio / Espaço+arrastar: mover mapa\nRoda: zoom no cursor · +/- ou PgUp/PgDn: zoom\nCtrl+Z / Ctrl+Y: desfazer / refazer\nAlt: desativa o snap · G: grade · Home: início");
            });
            egui::CollapsingHeader::new("Gráficos").show(ui, |ui| {
                ui.label(format!("Adaptador: {}", info.gpu.adapter_name));
                ui.label(format!("Backend: {} ({})", info.gpu.backend, info.gpu.device_type));
                ui.label(format!("Driver: {}", info.gpu.driver));
                ui.label(format!("Formato: {} · {}", info.gpu.surface_format, info.gpu.present_mode));
                ui.label("Forçar backend: TERRAVIAS_BACKEND=gl|vulkan|dx12");
            });
        });
    });
    actions
}

fn road_properties(ui: &mut egui::Ui, editor: &mut Editor, now: Instant, actions: &mut UiActions) {
    let Some(road) = editor.selected() else {
        ui.weak("Nenhuma via selecionada.");
        return;
    };
    ui.label(format!(
        "{} nós · {:.0} m · largura total {:.1} m",
        road.nodes.len(),
        road.total_length(),
        road.properties.total_width_meters()
    ));
    if ui.button("Enquadrar via").clicked() {
        actions.focus_selection = true;
    }

    editor.edit_selected(now, |road, node| {
        let props = &mut road.properties;
        ui.horizontal(|ui| {
            ui.label("Nome");
            ui.text_edit_singleline(&mut props.name);
        });
        let before_cat = props.category.clone();
        egui::ComboBox::from_label("Categoria").selected_text(props.category.label().to_string()).show_ui(ui, |ui| {
            for c in RoadCategory::PRESETS {
                ui.selectable_value(&mut props.category, c.clone(), c.label());
            }
        });
        if props.category != before_cat {
            // Nova categoria redefine os padrões (largura, faixas, velocidade, calçadas).
            let name = std::mem::take(&mut props.name);
            let (surface, dir) = (props.surface, props.directionality);
            *props = RoadProperties::from_category(name, props.category.clone());
            props.surface = surface;
            props.directionality = dir;
        }
        ui.add(egui::Slider::new(&mut props.width_meters, 2.0..=40.0).text("Pista (m)"));
        ui.add(egui::Slider::new(&mut props.lanes, 1..=8).text("Faixas"));
        ui.add(egui::Slider::new(&mut props.speed_limit_kmh, 10..=130).text("km/h"));
        egui::ComboBox::from_label("Sentido")
            .selected_text(match props.directionality {
                Directionality::TwoWay => "Mão dupla",
                Directionality::OneWayForward => "Mão única →",
                Directionality::OneWayBackward => "Mão única ←",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut props.directionality, Directionality::TwoWay, "Mão dupla");
                ui.selectable_value(&mut props.directionality, Directionality::OneWayForward, "Mão única →");
                ui.selectable_value(&mut props.directionality, Directionality::OneWayBackward, "Mão única ←");
            });
        egui::ComboBox::from_label("Superfície")
            .selected_text(format!("{:?}", props.surface))
            .show_ui(ui, |ui| {
                for s in [SurfaceType::Asphalt, SurfaceType::Concrete, SurfaceType::Cobblestone, SurfaceType::Gravel, SurfaceType::Dirt] {
                    ui.selectable_value(&mut props.surface, s, format!("{s:?}"));
                }
            });
        ui.checkbox(&mut props.has_sidewalks, "Calçadas");
        ui.checkbox(&mut props.has_bike_lanes, "Ciclofaixas");
        ui.checkbox(&mut props.has_median, "Canteiro central");

        if let Some(idx) = node {
            ui.separator();
            ui.label(format!("Nó {}", idx + 1));
            if let Some(n) = road.nodes.get_mut(idx) {
                let mut level = i32::from(n.level);
                if ui.add(egui::Slider::new(&mut level, -3..=3).text("Nível")).changed() {
                    n.level = level as i8;
                }
                ui.checkbox(&mut n.smooth, "Alças alinhadas (G1)");
                if ui.button("Remover alças deste nó").clicked() {
                    n.handle_in = None;
                    n.handle_out = None;
                }
            }
        }
    });
}

/// Nomes das vias sobre o mapa, rotacionados ao longo do traçado.
pub fn draw_map_labels(ctx: &egui::Context, camera: &Camera2D, viewport: &Viewport, editor: &Editor, layers: &LayerVisibility) {
    if !layers.roads {
        return;
    }
    let ppp = ctx.pixels_per_point();
    let ppm = camera.physical_pixels_per_meter(viewport);
    if ppm < 0.25 {
        return;
    }
    let view = camera.visible_world_bounds(viewport);
    let painter = ctx.layer_painter(egui::LayerId::background());
    let font = egui::FontId::proportional(12.0);
    for road in editor.network.roads() {
        let Some(bb) = road.bounding_box() else { continue };
        if !bb.intersects(&view) || road.properties.name.is_empty() {
            continue;
        }
        let pts = road.sample_centerline(camera.adaptive_tessellation_tolerance(viewport).max(0.5));
        let total: f64 = pts.windows(2).map(|w| w[0].distance_to(w[1])).sum();
        let galley = ctx.fonts(|f| f.layout_no_wrap(road.properties.name.clone(), font.clone(), egui::Color32::from_rgb(70, 62, 50)));
        // Só rotula se o texto couber confortavelmente no comprimento da via.
        if total * ppm / (ppp as f64) < galley.size().x as f64 * 1.6 {
            continue;
        }
        let mut acc = 0.0;
        let half = total * 0.5;
        for w in pts.windows(2) {
            let seg = w[0].distance_to(w[1]);
            if acc + seg >= half && seg > 1e-9 {
                let t = (half - acc) / seg;
                let mid = w[0].lerp(w[1], t);
                let mut dir = w[1] - w[0];
                if dir.x < 0.0 {
                    dir = -dir; // mantém o texto legível (nunca de cabeça para baixo)
                }
                let (sx, sy) = camera.world_to_screen(mid, viewport);
                let center = egui::pos2(sx as f32 / ppp, sy as f32 / ppp);
                let angle = (-dir.y).atan2(dir.x) as f32; // eixo Y da tela aponta para baixo
                let (s, c) = angle.sin_cos();
                let half_size = galley.size() * 0.5;
                let rot = egui::vec2(c * half_size.x - s * half_size.y, s * half_size.x + c * half_size.y);
                let shape = egui::epaint::TextShape::new(center - rot, galley.clone(), egui::Color32::from_rgb(70, 62, 50)).with_angle(angle);
                painter.add(shape);
                break;
            }
            acc += seg;
        }
    }
}

/// Barra de escala cartográfica no canto inferior esquerdo do mapa.
pub fn draw_scale_bar(ctx: &egui::Context, camera: &Camera2D, viewport: &Viewport) {
    let ppp = ctx.pixels_per_point() as f64;
    let ppm = camera.physical_pixels_per_meter(viewport);
    let len_m = nice_spacing(110.0 / ppm);
    let len_pt = (len_m * ppm / ppp) as f32;
    let screen = ctx.screen_rect();
    let origin = egui::pos2(screen.left() + 280.0, screen.bottom() - 54.0);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("scale")));
    let stroke = egui::Stroke::new(2.0, egui::Color32::from_rgb(60, 60, 60));
    painter.line_segment([origin, origin + egui::vec2(len_pt, 0.0)], stroke);
    painter.line_segment([origin - egui::vec2(0.0, 5.0), origin + egui::vec2(0.0, 5.0)], stroke);
    painter.line_segment([origin + egui::vec2(len_pt, -5.0), origin + egui::vec2(len_pt, 5.0)], stroke);
    let label = if len_m >= 1000.0 { format!("{} km", len_m / 1000.0) } else { format!("{len_m} m") };
    painter.text(origin + egui::vec2(len_pt * 0.5, -8.0), egui::Align2::CENTER_BOTTOM, label, egui::FontId::proportional(12.0), egui::Color32::from_rgb(40, 40, 40));
}
