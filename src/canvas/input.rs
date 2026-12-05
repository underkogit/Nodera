use egui::{CursorIcon, Key, Popup, PopupCloseBehavior, Response};

use super::state::{CanvasState, DragMode};
use super::transform::CanvasTransform;
use crate::graph::{Graph, PortKind};
use crate::nodes::NodeRegistry;

pub fn handle_interaction(
    state: &mut CanvasState,
    graph: &mut Graph,
    registry: &NodeRegistry,
    ui: &mut egui::Ui,
    response: &Response,
    transform: &CanvasTransform,
    overlays: &[egui::Rect],
) {
    let port_tolerance = state.world_tolerance(10.0);
    let link_tolerance = state.world_tolerance(6.0);
    let hovered = response.hover_pos().map(|pos| (pos, transform.to_world(pos)));

    match hovered {
        Some((pos, world)) => {
            state.mouse_world = world;

            if response.double_clicked() {
                open_source(graph, registry, world);
            }

            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                state.zoom_on_position(1.0 + scroll * 0.001, pos - transform.rect.center());
            }

            state.hovered_port = graph.port_at(world, port_tolerance);
            state.hovered_link = match state.hovered_port {
                Some(_) => None,
                None => graph.link_at(world, link_tolerance),
            };
        }
        None => {
            state.mouse_world = (f64::NAN, f64::NAN);
            state.hovered_port = None;
            state.hovered_link = None;
        }
    }

    node_menu(state, graph, registry, response);

    let Some((_, world)) = hovered else {
        update_cursor(state, ui, response);
        return;
    };

    if ui.input(|i| i.pointer.middle_down()) && response.dragged_by(egui::PointerButton::Middle) {
        state.offset += response.drag_delta();
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        return;
    }

    let on_overlay = hovered
        .is_some_and(|(point, _)| overlays.iter().any(|rect| rect.contains(point)));

    if ui.input(|i| i.pointer.primary_pressed()) && !on_overlay {
        begin_drag(state, graph, world, port_tolerance, link_tolerance);
    }

    if ui.input(|i| i.pointer.primary_released()) && !on_overlay {
        finish_drag(state, graph, world, port_tolerance);
    }

    if response.dragged() && !on_overlay {
        apply_drag(state, graph, response.drag_delta(), world);
    }

    if ui.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace))
        && let Some(id) = state.selected.take()
    {
        graph.remove_node(id);
    }

    update_cursor(state, ui, response);
}

pub(super) fn source_path(
    graph: &Graph,
    registry: &NodeRegistry,
    world: (f64, f64),
) -> Option<std::path::PathBuf> {
    let node = graph.node_at(world).and_then(|id| graph.node(id))?;
    script_of(registry, node.kind)
}

fn script_of(registry: &NodeRegistry, kind: crate::nodes::KindId) -> Option<std::path::PathBuf> {
    registry.kind(kind)?.script.clone()
}

fn open_source(graph: &Graph, registry: &NodeRegistry, world: (f64, f64)) {
    let Some(script) = source_path(graph, registry, world) else {
        return;
    };
    launch(script);
}

fn open_node_source(graph: &Graph, registry: &NodeRegistry, id: crate::graph::NodeId) {
    let Some(node) = graph.node(id) else {
        return;
    };

    let Some(script) = script_of(registry, node.kind) else {
        return;
    };
    launch(script);
}

fn launch(script: std::path::PathBuf) {
    let _ = std::process::Command::new("cmd")
        .args(["/c", "start", "", ""])
        .arg(script)
        .spawn();
}

fn node_menu(
    state: &mut CanvasState,
    graph: &mut Graph,
    registry: &NodeRegistry,
    response: &Response,
) {
    if response.secondary_clicked() {
        state.menu_world = Some(state.mouse_world);
        state.palette_filter.clear();
    }

    let world = state.menu_world.unwrap_or(state.mouse_world);
    let subject = graph.node_at(world);
    let subject_title = subject
        .and_then(|id| graph.node(id))
        .map(|node| node.title.clone());

    let mut picked = None;
    let mut remove = None;
    let mut focus = None;
    let mut source = None;

    let shown = Popup::context_menu(response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_min_width(230.0);

            if let (Some(id), Some(title)) = (subject, subject_title) {
                if script_of(registry, graph.node(id).map(|node| node.kind).unwrap_or_default())
                    .is_some()
                    && ui.button(format!("Open source \"{title}\"")).clicked()
                {
                    source = Some(id);
                    ui.close();
                }

                if ui.button(format!("Delete \"{title}\"")).clicked() {
                    remove = Some(id);
                    ui.close();
                }
                ui.separator();
            }

            ui.label(egui::RichText::new("Add node").strong());
            picked = super::palette::render(ui, registry, &mut state.palette_filter);

            ui.separator();
            ui.label(
                egui::RichText::new(format!("Graph nodes ({})", graph.nodes.len())).strong(),
            );

            for node in graph.nodes.iter().rev().take(12) {
                if ui.button(&node.title).clicked() {
                    focus = Some(node.id);
                    ui.close();
                }
            }

            if graph.nodes.len() > 12 {
                ui.label(egui::RichText::new(format!("+{} more", graph.nodes.len() - 12)).weak());
            }
        });

    state.menu_open = shown.is_some();

    if picked.is_some() {
        Popup::close_all(&response.ctx);
    }

    if let Some(kind) = picked {
        if let Some(id) = registry.instantiate(graph, kind, world) {
            state.selected = Some(id);
        }
    }

    if let Some(id) = remove {
        graph.remove_node(id);
        state.selected = None;
    }

    if let Some(id) = source {
        open_node_source(graph, registry, id);
    }

    if let Some(id) = focus {
        state.selected = Some(id);
    }
}

fn begin_drag(
    state: &mut CanvasState,
    graph: &mut Graph,
    world: (f64, f64),
    port_tolerance: f64,
    link_tolerance: f64,
) {
    if let Some(port) = graph.port_at(world, port_tolerance) {
        state.drag = DragMode::NewLink {
            from: port,
            cursor: world,
        };
        return;
    }

    if let Some(id) = graph.node_at(world) {
        let grab = graph
            .node(id)
            .map(|node| (world.0 - node.position.0, world.1 - node.position.1))
            .unwrap_or((0.0, 0.0));

        graph.bring_to_front(id);
        state.selected = Some(id);
        state.drag = DragMode::MoveNode { node: id, grab };
        return;
    }

    if let Some(index) = graph.link_at(world, link_tolerance) {
        graph.links.remove(index);
        state.hovered_link = None;
        return;
    }

    state.selected = None;
    state.drag = DragMode::Pan;
}

fn finish_drag(state: &mut CanvasState, graph: &mut Graph, world: (f64, f64), tolerance: f64) {
    if let DragMode::NewLink { from, .. } = state.drag
        && let Some(port) = graph.port_at(world, tolerance)
    {
        let (output, input) = match (from.kind, port.kind) {
            (PortKind::Input, PortKind::Output) => (port, from),
            _ => (from, port),
        };
        graph.connect(output, input);
    }

    state.drag = DragMode::None;
}

fn apply_drag(
    state: &mut CanvasState,
    graph: &mut Graph,
    delta: egui::Vec2,
    world: (f64, f64),
) {
    if state.drag == DragMode::Pan {
        state.offset += delta;
        return;
    }

    match &mut state.drag {
        DragMode::MoveNode { node, grab } => {
            if let Some(target) = graph.node_mut(*node) {
                target.position = (world.0 - grab.0, world.1 - grab.1);
            }
        }
        DragMode::NewLink { cursor, .. } => *cursor = world,
        DragMode::Pan | DragMode::None => {}
    }
}

fn update_cursor(state: &CanvasState, ui: &mut egui::Ui, response: &Response) {
    let icon = match state.drag {
        DragMode::Pan | DragMode::MoveNode { .. } => CursorIcon::Grabbing,
        DragMode::NewLink { .. } => CursorIcon::Crosshair,
        DragMode::None => {
            if state.hovered_port.is_some() {
                CursorIcon::PointingHand
            } else if response.dragged() {
                CursorIcon::Grabbing
            } else if state.hovered_link.is_some() {
                CursorIcon::Default
            } else {
                CursorIcon::Grab
            }
        }
    };

    ui.ctx().set_cursor_icon(icon);
}