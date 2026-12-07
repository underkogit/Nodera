use egui::{CursorIcon, Key, Popup, PopupCloseBehavior, Response};
use rust_i18n::t;

use super::state::{CanvasState, DragMode, snap};
use super::transform::CanvasTransform;
use crate::graph::{Graph, HANDLE_REACH, Handle, Node, NodeId, PortKind};
use crate::history::History;
use crate::nodes::NodeRegistry;

pub struct Scene<'a> {
    pub registry: &'a NodeRegistry,
    pub fields: &'a crate::project::Fields,
    pub overlays: &'a [egui::Rect],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Copy,
    Cut,
    Paste,
    Group,
}

pub fn handle_interaction(
    state: &mut CanvasState,
    graph: &mut Graph,
    scene: &Scene<'_>,
    history: &mut History,
    ui: &mut egui::Ui,
    response: &Response,
    transform: &CanvasTransform,
) -> Option<MenuAction> {
    let port_tolerance = state.world_tolerance(10.0);
    let link_tolerance = state.world_tolerance(6.0);
    let handle_reach = state.world_tolerance(HANDLE_REACH);
    let hovered = response.hover_pos().map(|pos| (pos, transform.to_world(pos)));

    match hovered {
        Some((pos, world)) => {
            state.mouse_world = world;

            if response.double_clicked() {
                open_source(graph, scene.registry, world);
            }

            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            state.zoom_by_scroll(scroll, pos);

            state.hovered_port = graph.port_at(world, port_tolerance);
            state.hovered_handle = match state.hovered_port {
                Some(_) => None,
                None => graph.handle_at(world, handle_reach),
            };
            state.hovered_link = match (state.hovered_port, state.hovered_handle) {
                (Some(_), _) | (_, Some(_)) => None,
                _ => graph.link_at(world, link_tolerance),
            };
        }
        None => {
            state.mouse_world = (f64::NAN, f64::NAN);
            state.hovered_port = None;
            state.hovered_handle = None;
            state.hovered_link = None;
        }
    }

    let action = node_menu(state, graph, scene, history, response);

    let Some((_, world)) = hovered else {
        update_cursor(state, ui, response);
        return action;
    };

    if ui.input(|i| i.pointer.middle_down()) && response.dragged_by(egui::PointerButton::Middle) {
        state.offset += response.drag_delta();
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        return action;
    }

    let on_overlay = hovered
        .is_some_and(|(point, _)| scene.overlays.iter().any(|rect| rect.contains(point)));
    let shift = ui.input(|i| i.modifiers.shift);
    let (pressed, released, delete) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_released(),
            i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
        )
    });
    let editing = pressed || released || delete || response.dragged();

    if editing {
        let touched = pressed || released || delete;
        let before = touched.then(|| snapshot(graph, scene.registry, scene.fields));

        if pressed && !on_overlay {
            begin_drag(
                state,
                graph,
                world,
                port_tolerance,
                link_tolerance,
                handle_reach,
                shift,
            );

            if matches!(
                state.drag,
                DragMode::MoveNodes { .. } | DragMode::ResizeNode { .. }
            ) && let Some(earlier) = &before
            {
                state.pending = Some(earlier.clone());
            }
        }

        if released && !on_overlay {
            finish_drag(state, graph, world, port_tolerance);
        }

        if response.dragged() && !on_overlay {
            apply_drag(state, graph, response.drag_delta(), world);
        }

        if delete {
            remove_selection(state, graph);
        }

        if state.drag.is_idle()
            && let Some(earlier) = state.pending.take().or(before)
        {
            history.record(&earlier, &snapshot(graph, scene.registry, scene.fields));
        }
    }

    update_cursor(state, ui, response);
    action
}

pub fn snapshot(graph: &Graph, registry: &NodeRegistry, fields: &crate::project::Fields) -> String {
    crate::project::to_string(graph, registry, fields).unwrap_or_default()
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

fn open_node_source(graph: &Graph, registry: &NodeRegistry, id: NodeId) {
    let Some(node) = graph.node(id) else {
        return;
    };

    let Some(script) = script_of(registry, node.kind) else {
        return;
    };
    launch(script);
}

fn launch(script: std::path::PathBuf) {
    if !script.is_file() {
        return;
    }

    let _ = std::process::Command::new("cmd")
        .args(["/c", "start", ""])
        .arg(script)
        .spawn();
}

fn node_menu(
    state: &mut CanvasState,
    graph: &mut Graph,
    scene: &Scene<'_>,
    history: &mut History,
    response: &Response,
) -> Option<MenuAction> {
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
    let mut action = None;
    let targets = if state.selection.is_empty() {
        subject.into_iter().collect::<Vec<_>>()
    } else {
        state.selection.clone()
    };

    let shown = Popup::context_menu(response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_min_width(230.0);

            if !targets.is_empty() {
                if ui.button(t!("canvas.copy", count = targets.len())).clicked() {
                    state.selection = targets.clone();
                    action = Some(MenuAction::Copy);
                    ui.close();
                }

                if ui.button(t!("canvas.cut", count = targets.len())).clicked() {
                    state.selection = targets.clone();
                    action = Some(MenuAction::Cut);
                    ui.close();
                }
            }

            if ui
                .add_enabled(
                    !state.clipboard.is_empty(),
                    egui::Button::new(t!("canvas.paste")),
                )
                .clicked()
            {
                state.paste_at = Some(world);
                action = Some(MenuAction::Paste);
                ui.close();
            }

            if !targets.is_empty() {
                ui.separator();

                if ui
                    .button(t!("canvas.group", count = targets.len()))
                    .clicked()
                {
                    state.selection = targets.clone();
                    action = Some(MenuAction::Group);
                    ui.close();
                }
            }

            if let (Some(id), Some(title)) = (subject, subject_title) {
                if script_of(
                    scene.registry,
                    graph.node(id).map(|node| node.kind).unwrap_or_default(),
                )
                    .is_some()
                    && ui
                        .button(t!("canvas.open_source", title = title.as_str()))
                        .clicked()
                {
                    source = Some(id);
                    ui.close();
                }

                if ui
                    .button(t!("canvas.delete", title = title.as_str()))
                    .clicked()
                {
                    remove = Some(id);
                    ui.close();
                }
                ui.separator();
            }

            ui.label(egui::RichText::new(t!("canvas.add_node")).strong());
            picked = super::palette::render(ui, scene.registry, &mut state.palette_filter);

            ui.separator();
            ui.label(
                egui::RichText::new(t!("canvas.graph_nodes", count = graph.nodes.len())).strong(),
            );

            for node in graph.nodes.iter().rev().take(12) {
                if ui.button(&node.title).clicked() {
                    focus = Some(node.id);
                    ui.close();
                }
            }

            if graph.nodes.len() > 12 {
                ui.label(
                    egui::RichText::new(t!("canvas.more", count = graph.nodes.len() - 12)).weak(),
                );
            }
        });

    state.menu_open = shown.is_some();

    if picked.is_some() {
        Popup::close_all(&response.ctx);
    }

    if let Some(kind) = picked {
        let before = snapshot(graph, scene.registry, scene.fields);

        if let Some(id) = scene.registry.instantiate(graph, kind, world) {
            state.select_only(id);
            history.record(&before, &snapshot(graph, scene.registry, scene.fields));
        }
    }

    if let Some(id) = remove {
        let before = snapshot(graph, scene.registry, scene.fields);
        graph.remove_node(id);
        state.selection.retain(|current| *current != id);
        history.record(&before, &snapshot(graph, scene.registry, scene.fields));
    }

    if let Some(id) = source {
        open_node_source(graph, scene.registry, id);
    }

    if let Some(id) = focus {
        state.select_only(id);
    }

    action
}

fn begin_drag(
    state: &mut CanvasState,
    graph: &mut Graph,
    world: (f64, f64),
    port_tolerance: f64,
    link_tolerance: f64,
    handle_reach: f64,
    shift: bool,
) {
    if let Some(port) = graph.port_at(world, port_tolerance) {
        state.drag = DragMode::NewLink {
            from: port,
            cursor: world,
        };
        return;
    }

    if let Some((id, handle)) = graph.handle_at(world, handle_reach) {
        state.select_only(id);
        graph.bring_to_front(id);

        let start = graph.node(id).map(Node::bounds).unwrap_or_default();

        state.drag = DragMode::ResizeNode {
            id,
            handle,
            origin: world,
            start,
        };
        return;
    }

    if let Some(id) = graph.node_at(world) {
        if shift {
            state.toggle(id);
        } else if !state.is_selected(id) {
            state.select_only(id);
        }

        for selected in state.selected_ids().to_vec() {
            graph.bring_to_front(selected);
        }

        let selected: Vec<NodeId> = state.selection.clone();
        let mut members: Vec<NodeId> = Vec::new();

        for id in &selected {
            for member in graph.members(*id) {
                if !selected.contains(&member) && !members.contains(&member) {
                    members.push(member);
                }
            }
        }

        let start = selected
            .iter()
            .chain(members.iter())
            .filter_map(|id| graph.node(*id).map(|node| (*id, node.position)))
            .collect();

        state.drag = DragMode::MoveNodes {
            origin: world,
            start,
        };
        return;
    }

    if let Some(index) = graph.link_at(world, link_tolerance) {
        graph.links.remove(index);
        state.hovered_link = None;
        return;
    }

    if !shift {
        state.selection.clear();
    }

    state.drag = DragMode::Select {
        origin: world,
        cursor: world,
    };
}

fn finish_drag(state: &mut CanvasState, graph: &mut Graph, world: (f64, f64), tolerance: f64) {
    let moved: Vec<NodeId> = match &state.drag {
        DragMode::MoveNodes { start, .. } => start.iter().map(|(id, _)| *id).collect(),
        _ => Vec::new(),
    };

    if let DragMode::NewLink { from, .. } = state.drag
        && let Some(port) = graph.port_at(world, tolerance)
    {
        let (output, input) = match (from.kind, port.kind) {
            (PortKind::Input, PortKind::Output) => (port, from),
            _ => (from, port),
        };
        graph.connect(output, input);
    }

    if let Some((min_x, min_y, max_x, max_y)) = state.drag.selection_box() {
        let picked: Vec<NodeId> = graph
            .nodes
            .iter()
            .filter(|node| {
                let (nx, ny, nxx, nyy) = node.bounds();
                nx <= max_x && nxx >= min_x && ny <= max_y && nyy >= min_y
            })
            .map(|node| node.id)
            .collect();

        for id in picked {
            if !state.is_selected(id) {
                state.selection.push(id);
            }
        }
    }

    for id in moved {
        graph.adopt(id);
    }

    state.drag = DragMode::None;
}

fn apply_drag(state: &mut CanvasState, graph: &mut Graph, delta: egui::Vec2, world: (f64, f64)) {
    if state.drag == DragMode::Pan {
        state.offset += delta;
        return;
    }

    let snap_position = state.snap_position;
    let snap_size = state.snap_size;

    match &mut state.drag {
        DragMode::MoveNodes { origin, start } => {
            let shift = (world.0 - origin.0, world.1 - origin.1);
            let moves: Vec<(NodeId, (f64, f64))> = start
                .iter()
                .map(|(id, from)| {
                    let moved = (from.0 + shift.0, from.1 + shift.1);
                    let moved = if snap_position {
                        (snap(moved.0), snap(moved.1))
                    } else {
                        moved
                    };

                    (*id, moved)
                })
                .collect();

            for (id, position) in moves {
                if let Some(node) = graph.node_mut(id) {
                    node.position = position;
                }
            }
        }
        DragMode::ResizeNode {
            id,
            handle,
            origin,
            start,
        } => {
            let delta = (world.0 - origin.0, world.1 - origin.1);

            if let Some(node) = graph.node_mut(*id) {
                node.resize_from(*handle, *start, delta, snap_size);
            }
        }
        DragMode::NewLink { cursor, .. } => *cursor = world,
        DragMode::Select { cursor, .. } => *cursor = world,
        DragMode::Pan | DragMode::None => {}
    }
}

fn remove_selection(state: &mut CanvasState, graph: &mut Graph) {
    if !state.has_selection() {
        return;
    }

    for id in state.selection.drain(..) {
        graph.remove_node(id);
    }
}

fn update_cursor(state: &CanvasState, ui: &mut egui::Ui, response: &Response) {
    let icon = match state.drag {
        DragMode::Pan | DragMode::MoveNodes { .. } => CursorIcon::Grabbing,
        DragMode::ResizeNode { handle, .. } => resize_cursor(handle),
        DragMode::Select { .. } => CursorIcon::Crosshair,
        DragMode::NewLink { .. } => CursorIcon::Crosshair,
        DragMode::None if !response.hovered() => return,
        DragMode::None => {
            if state.hovered_port.is_some() {
                CursorIcon::PointingHand
            } else if let Some((_, handle)) = state.hovered_handle {
                resize_cursor(handle)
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

fn resize_cursor(handle: Handle) -> CursorIcon {
    match (handle.west() || handle.east(), handle.north() || handle.south()) {
        (true, true) => {
            if handle.west() == handle.north() {
                CursorIcon::ResizeNwSe
            } else {
                CursorIcon::ResizeNeSw
            }
        }
        (true, false) => CursorIcon::ResizeHorizontal,
        (false, true) => CursorIcon::ResizeVertical,
        (false, false) => CursorIcon::Default,
    }
}
