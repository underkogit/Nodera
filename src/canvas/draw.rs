use egui::{Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};

use super::state::{CanvasState, DragMode, GRID_STEP_MM};
use super::textures::Textures;
use super::transform::{self, CanvasTransform};
use super::widgets;
use crate::app::WINDOW_BG;
use crate::graph::{Graph, HANDLE_REACH, Handle, PORT_RADIUS, PortKind, link_points};
use crate::luau::LuauEngine;

const NODE_FILL: Color32 = Color32::from_rgb(30, 30, 34);
const NODE_HEADER: Color32 = Color32::from_rgb(38, 38, 44);
const NODE_STROKE: Color32 = Color32::from_rgb(70, 70, 80);
const NODE_SELECTED: Color32 = Color32::from_rgb(120, 170, 255);
const NODE_HIGHLIGHT: Color32 = Color32::from_rgb(110, 112, 126);
const LINK: Color32 = Color32::from_rgb(140, 140, 160);
const LINK_ACTIVE: Color32 = Color32::from_rgb(120, 170, 255);
const PORT_INPUT: Color32 = Color32::from_rgb(120, 200, 160);
const PORT_OUTPUT: Color32 = Color32::from_rgb(230, 170, 90);
const TEXT: Color32 = Color32::from_rgb(215, 215, 220);
const TEXT_DIM: Color32 = Color32::from_rgb(150, 150, 160);
const SELECT_BOX_FILL: Color32 = Color32::from_rgba_premultiplied(40, 60, 90, 60);
const SELECT_BOX_STROKE: Color32 = Color32::from_rgb(120, 170, 255);

pub fn render_background(painter: &Painter, transform: &CanvasTransform) {
    painter.rect_filled(transform.rect, 0.0, WINDOW_BG);
    draw_grid(painter, transform, GRID_STEP_MM);
    draw_axes(painter, transform);
}

pub fn render_graph(
    painter: &Painter,
    transform: &CanvasTransform,
    state: &CanvasState,
    graph: &Graph,
    engine: &LuauEngine,
    textures: &mut Textures,
) {
    for (index, link) in graph.links.iter().enumerate() {
        let Some((from, to)) = graph.link_endpoints(link) else {
            continue;
        };

        let hovered = state.hovered_link == Some(index);
        let color = if hovered { LINK_ACTIVE } else { LINK };
        let width = if hovered { 2.5 } else { 1.8 };

        draw_link(painter, transform, from, to, color, width);
    }

    if let DragMode::NewLink { from, cursor } = &state.drag
        && let Some(node) = graph.node(from.node)
    {
        let anchor = node.port_position(from.kind, from.index);
        let (start, end) = match from.kind {
            PortKind::Output => (anchor, *cursor),
            PortKind::Input => (*cursor, anchor),
        };

        draw_link(painter, transform, start, end, LINK_ACTIVE, 2.0);
    }

    let visible: Vec<&crate::graph::Node> = graph
        .nodes
        .iter()
        .filter(|node| {
            let (min_x, min_y, max_x, max_y) = node.bounds();
            Rect::from_two_pos(
                transform.to_screen(min_x, max_y),
                transform.to_screen(max_x, min_y),
            )
            .intersects(transform.rect)
        })
        .collect();

    for node in visible {
        draw_node(
            painter,
            transform,
            node,
            state.is_selected(node.id),
            state.hovered_handle.filter(|(id, _)| *id == node.id).map(|(_, h)| h),
            engine,
            textures,
        );
    }

    draw_selection_box(painter, transform, state);
}

pub fn render_readout(
    painter: &Painter,
    state: &CanvasState,
    graph: &Graph,
    engine: &LuauEngine,
    shift_held: bool,
) {
    let (mouse_x, mouse_y) = state.mouse_world;
    let on_canvas = mouse_x.is_finite() && mouse_y.is_finite();

    let color = if on_canvas {
        Color32::LIGHT_GRAY
    } else {
        Color32::DARK_GRAY
    };

    let snapped = if on_canvas && !shift_held {
        format!(
            " ({:.1}, {:.1})",
            (mouse_x / GRID_STEP_MM).round() * GRID_STEP_MM,
            (mouse_y / GRID_STEP_MM).round() * GRID_STEP_MM,
        )
    } else {
        String::new()
    };

    let text = rust_i18n::t!(
        "readout",
        x = format!("{mouse_x:.1}"),
        y = format!("{mouse_y:.1}"),
        snapped = snapped,
        nodes = graph.nodes.len(),
        links = graph.links.len(),
        scripts = engine.script_count(),
        zoom = format!("{:.0}%", state.zoom * 100.0)
    )
    .to_string();

    painter.text(
        egui::pos2(state.rect.min.x + 10.0, state.rect.max.y - 20.0),
        egui::Align2::LEFT_TOP,
        text,
        FontId::monospace(13.0),
        color,
    );

    render_messages(painter, state, engine);
}

fn render_messages(painter: &Painter, state: &CanvasState, engine: &LuauEngine) {
    for (index, (message, error)) in engine.messages().enumerate() {
        let color = if error {
            Color32::from_rgb(235, 140, 120)
        } else {
            Color32::from_rgb(120, 190, 235)
        };

        painter.text(
            egui::pos2(
                state.rect.min.x + 10.0,
                state.rect.max.y - 28.0 - (index + 1) as f32 * 15.0,
            ),
            egui::Align2::LEFT_TOP,
            message,
            FontId::monospace(12.0),
            color,
        );
    }
}

fn draw_selection_box(painter: &Painter, transform: &CanvasTransform, state: &CanvasState) {
    let Some((min_x, min_y, max_x, max_y)) = state.drag.selection_box() else {
        return;
    };

    let rect = Rect::from_two_pos(
        transform.to_screen(min_x, max_y),
        transform.to_screen(max_x, min_y),
    );

    painter.rect_filled(rect, 0.0, SELECT_BOX_FILL);
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, SELECT_BOX_STROKE),
        StrokeKind::Inside,
    );
}

fn draw_link(
    painter: &Painter,
    transform: &CanvasTransform,
    from: (f64, f64),
    to: (f64, f64),
    color: Color32,
    width: f32,
) {
    let points = link_points(from, to).map(|(x, y)| transform.to_screen(x, y));

    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
        points,
        false,
        Color32::TRANSPARENT,
        Stroke::new(width, color),
    ));
}

fn draw_node(
    painter: &Painter,
    transform: &CanvasTransform,
    node: &crate::graph::Node,
    selected: bool,
    hovered_handle: Option<Handle>,
    engine: &LuauEngine,
    textures: &mut Textures,
) {
    let (min_x, min_y, max_x, max_y) = node.bounds();
    let rect = Rect::from_two_pos(
        transform.to_screen(min_x, max_y),
        transform.to_screen(max_x, min_y),
    );

    let radius = 4.0 * transform.scale;
    let header = Rect::from_min_max(
        rect.min,
        Pos2::new(
            rect.max.x,
            rect.min.y + crate::graph::Node::HEADER_HEIGHT as f32 * transform.scale,
        ),
    );

    painter.rect_filled(rect, radius, NODE_FILL);

    widgets::draw(painter, transform, node, engine.elements(node.id), textures);

    painter.rect_filled(
        header,
        radius,
        if selected {
            NODE_HEADER.linear_multiply(1.3)
        } else {
            NODE_HEADER
        },
    );

    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(
            if selected { 2.0 } else { 1.0 },
            if selected { NODE_SELECTED } else { NODE_STROKE },
        ),
        StrokeKind::Inside,
    );

    if let Some(size) = transform::font_px(13.0, transform.scale) {
        painter.text(
            Pos2::new(rect.min.x + 8.0 * transform.scale, header.center().y),
            egui::Align2::LEFT_CENTER,
            &node.title,
            FontId::proportional(size),
            TEXT,
        );
    }

    if let Some(ms) = engine.duration(node.id)
        && let Some(size) = transform::font_px(11.0, transform.scale)
    {
        painter.text(
            Pos2::new(rect.max.x - 8.0 * transform.scale, header.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("{ms:.2} ms"),
            FontId::proportional(size),
            TEXT_DIM,
        );
    }

    for handle in Handle::ALL {
        draw_handle(
            painter,
            transform,
            node,
            handle,
            hovered_handle == Some(handle),
            selected,
        );
    }

    for kind in [PortKind::Input, PortKind::Output] {
        for index in 0..node.port_count(kind) {
            let (px, py) = node.port_position(kind, index);
            let center = transform.to_screen(px, py);
            let color = match kind {
                PortKind::Input => PORT_INPUT,
                PortKind::Output => PORT_OUTPUT,
            };

            painter.circle_filled(center, PORT_RADIUS as f32 * transform.scale, color);

            if let Some(label) = node.port_label(kind, index)
                && let Some(size) = transform::font_px(11.0, transform.scale)
            {
                let offset = (PORT_RADIUS + 6.0) as f32 * transform.scale;
                let (anchor, x) = match kind {
                    PortKind::Input => (egui::Align2::LEFT_CENTER, center.x + offset),
                    PortKind::Output => (egui::Align2::RIGHT_CENTER, center.x - offset),
                };
                painter.text(
                    Pos2::new(x, center.y),
                    anchor,
                    label,
                    FontId::proportional(size),
                    TEXT_DIM,
                );
            }
        }
    }
}

fn draw_handle(
    painter: &Painter,
    transform: &CanvasTransform,
    node: &crate::graph::Node,
    handle: Handle,
    active: bool,
    selected: bool,
) {
    let corner = (handle.west() || handle.east()) && (handle.north() || handle.south());

    if !active && !selected && !corner {
        return;
    }

    let reach = HANDLE_REACH / transform.scale.max(0.0001) as f64;
    let (min_x, min_y, max_x, max_y) = node.handle_box(handle, reach);
    let grip = Rect::from_two_pos(
        transform.to_screen(min_x, max_y),
        transform.to_screen(max_x, min_y),
    );

    let side = if active {
        9.0
    } else if corner {
        6.0
    } else {
        5.0
    };

    let color = if active {
        NODE_SELECTED
    } else if selected {
        NODE_HIGHLIGHT
    } else {
        TEXT_DIM
    };

    painter.rect_filled(
        Rect::from_center_size(grip.center(), egui::Vec2::splat(side)),
        1.5,
        color,
    );
}

fn draw_grid(painter: &Painter, transform: &CanvasTransform, step_mm: f64) {
    if step_mm <= 0.0 || transform.scale <= 0.0 {
        return;
    }

    let step_px = step_mm as f32 * transform.scale;
    if step_px < 4.0 {
        return;
    }

    let rect = transform.rect;
    let (wmin_x, wmin_y) = transform.to_world(egui::pos2(rect.min.x, rect.max.y));
    let (wmax_x, wmax_y) = transform.to_world(egui::pos2(rect.max.x, rect.min.y));

    let x_start = (wmin_x / step_mm).floor() as i64;
    let x_end = (wmax_x / step_mm).ceil() as i64;
    let y_start = (wmin_y / step_mm).floor() as i64;
    let y_end = (wmax_y / step_mm).ceil() as i64;
    let count = (x_end - x_start).max(0) + (y_end - y_start).max(0);

    if count > 4000 {
        return;
    }

    let stroke = Stroke::new(1.0, Color32::from_rgb(40, 40, 50));

    for i in x_start..=x_end {
        let x = i as f64 * step_mm;
        let top = transform.to_screen(x, wmax_y);
        let bot = transform.to_screen(x, wmin_y);
        painter.line_segment([top, bot], stroke);
    }

    for j in y_start..=y_end {
        let y = j as f64 * step_mm;
        let left = transform.to_screen(wmin_x, y);
        let right = transform.to_screen(wmax_x, y);
        painter.line_segment([left, right], stroke);
    }
}

fn draw_axes(painter: &Painter, transform: &CanvasTransform) {
    let rect = transform.rect;
    let (wmin_x, wmin_y) = transform.to_world(egui::pos2(rect.min.x, rect.max.y));
    let (wmax_x, wmax_y) = transform.to_world(egui::pos2(rect.max.x, rect.min.y));

    if wmin_y <= 0.0 && wmax_y >= 0.0 {
        let a = transform.to_screen(wmin_x, 0.0);
        let b = transform.to_screen(wmax_x, 0.0);
        painter.line_segment([a, b], Stroke::new(1.0, Color32::from_rgb(180, 60, 60)));
    }

    if wmin_x <= 0.0 && wmax_x >= 0.0 {
        let a = transform.to_screen(0.0, wmin_y);
        let b = transform.to_screen(0.0, wmax_y);
        painter.line_segment([a, b], Stroke::new(1.0, Color32::from_rgb(60, 180, 60)));
    }
}
