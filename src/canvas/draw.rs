use egui::{Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};

use super::state::{CanvasState, DragMode, GRID_STEP_MM};
use super::transform::CanvasTransform;
use crate::WINDOW_BG;
use crate::graph::{Graph, PORT_RADIUS, PortKind, link_points};
use crate::luau::{LuauEngine, Value};

const NODE_FILL: Color32 = Color32::from_rgb(30, 30, 34);
const NODE_HEADER: Color32 = Color32::from_rgb(38, 38, 44);
const NODE_STROKE: Color32 = Color32::from_rgb(70, 70, 80);
const NODE_SELECTED: Color32 = Color32::from_rgb(120, 170, 255);
const LINK: Color32 = Color32::from_rgb(140, 140, 160);
const LINK_ACTIVE: Color32 = Color32::from_rgb(120, 170, 255);
const PORT_INPUT: Color32 = Color32::from_rgb(120, 200, 160);
const PORT_OUTPUT: Color32 = Color32::from_rgb(230, 170, 90);
const TEXT: Color32 = Color32::from_rgb(215, 215, 220);
const TEXT_DIM: Color32 = Color32::from_rgb(150, 150, 160);
const VALUE_TEXT: Color32 = Color32::from_rgb(130, 200, 230);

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

    if let DragMode::NewLink { from, cursor } = state.drag
        && let Some(node) = graph.node(from.node)
    {
        let anchor = node.port_position(from.kind, from.index);
        let (start, end) = match from.kind {
            PortKind::Output => (anchor, cursor),
            PortKind::Input => (cursor, anchor),
        };

        draw_link(painter, transform, start, end, LINK_ACTIVE, 2.0);
    }

    for node in &graph.nodes {
        draw_node(
            painter,
            transform,
            node,
            state.selected == Some(node.id),
            engine.lines(node.id),
        );
    }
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

    let text = format!(
        "X: {:.1}  Y: {:.1}{}   nodes: {}  links: {}  scripts: {}   {:.0}%",
        mouse_x,
        mouse_y,
        snapped,
        graph.nodes.len(),
        graph.links.len(),
        engine.script_count(),
        state.zoom * 100.0,
    );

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
    values: &[(String, Value)],
) {
    let (min_x, min_y, max_x, max_y) = node.bounds();
    let rect = Rect::from_two_pos(
        transform.to_screen(min_x, max_y),
        transform.to_screen(max_x, min_y),
    );

    if !rect.intersects(transform.rect) {
        return;
    }

    let radius = 4.0 * transform.scale;
    let header = Rect::from_min_max(
        rect.min,
        Pos2::new(rect.max.x, rect.min.y + crate::graph::Node::HEADER_HEIGHT as f32 * transform.scale),
    );

    painter.rect_filled(rect, radius, NODE_FILL);
    painter.rect_filled(
        header,
        radius,
        if selected { NODE_HEADER.linear_multiply(1.3) } else { NODE_HEADER },
    );

    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { NODE_SELECTED } else { NODE_STROKE }),
        StrokeKind::Inside,
    );

    painter.text(
        Pos2::new(rect.min.x + 8.0, header.center().y),
        egui::Align2::LEFT_CENTER,
        &node.title,
        FontId::proportional(13.0),
        TEXT,
    );

    for kind in [PortKind::Input, PortKind::Output] {
        for index in 0..node.port_count(kind) {
            let (px, py) = node.port_position(kind, index);
            let center = transform.to_screen(px, py);
            let color = match kind {
                PortKind::Input => PORT_INPUT,
                PortKind::Output => PORT_OUTPUT,
            };

            painter.circle_filled(center, PORT_RADIUS as f32 * transform.scale, color);

            if let Some(label) = node.port_label(kind, index) {
                let offset = (PORT_RADIUS + 6.0) as f32 * transform.scale;
                let (anchor, x) = match kind {
                    PortKind::Input => (egui::Align2::LEFT_CENTER, center.x + offset),
                    PortKind::Output => (egui::Align2::RIGHT_CENTER, center.x - offset),
                };
                painter.text(
                    Pos2::new(x, center.y),
                    anchor,
                    label,
                    FontId::proportional(11.0),
                    TEXT_DIM,
                );
            }
        }
    }

    draw_values(painter, transform, node, values);
}

fn draw_values(
    painter: &Painter,
    transform: &CanvasTransform,
    node: &crate::graph::Node,
    values: &[(String, Value)],
) {
    let (min_x, min_y, _, _) = node.bounds();
    let start = min_y
        + crate::graph::Node::HEADER_HEIGHT
        + node.rows() as f64 * crate::graph::Node::PORT_ROW;

    for (index, (name, value)) in values.iter().enumerate() {
        let world = start + (index as f64 + 0.5) * crate::graph::Node::VALUE_ROW;
        let position = transform.to_screen(min_x + 8.0, world);

        painter.text(
            position,
            egui::Align2::LEFT_CENTER,
            fit(&format!("{name} = {}", value.display()), 26),
            FontId::monospace(10.0),
            VALUE_TEXT,
        );
    }
}

fn fit(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }

    let head: String = text.chars().take(width.saturating_sub(1)).collect();
    format!("{head}…")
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