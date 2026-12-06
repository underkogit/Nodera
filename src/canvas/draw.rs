use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};

use super::state::{CanvasState, DragMode, GRID_STEP_MM};
use super::textures::Textures;
use super::theme;
use super::transform::{CanvasTransform, TextRaster};
use super::widgets;
use crate::app::WINDOW_BG;
use crate::graph::{Graph, HANDLE_REACH, Handle, PORT_RADIUS, PortKind, link_points};
use crate::luau::LuauEngine;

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
    raster: &mut TextRaster,
) {
    let mut visible: Vec<&crate::graph::Node> = graph
        .nodes
        .iter()
        .filter(|node| transform.bounds_rect(node.bounds()).intersects(transform.rect))
        .collect();

    visible.sort_by_key(|node| graph.depth(node.id));

    for node in &visible {
        if node.container {
            draw_container_body(painter, transform, node, engine);
        }
    }

    for (index, link) in graph.links.iter().enumerate() {
        let Some((from, to)) = graph.link_endpoints(link) else {
            continue;
        };

        let points = screen_link(transform, from, to);

        if !Rect::from_points(&points).intersects(transform.rect) {
            continue;
        }

        let hovered = state.hovered_link == Some(index);
        let color = if hovered { theme::LINK_ACTIVE } else { theme::LINK };
        let width = if hovered {
            theme::LINK_ACTIVE_STROKE_WIDTH
        } else {
            theme::LINK_STROKE_WIDTH
        };

        draw_link(painter, points, color, width);
    }

    if let DragMode::NewLink { from, cursor } = &state.drag
        && let Some(node) = graph.node(from.node)
    {
        let anchor = node.port_position(from.kind, from.index);
        let (start, end) = match from.kind {
            PortKind::Output => (anchor, *cursor),
            PortKind::Input => (*cursor, anchor),
        };

        draw_link(
            painter,
            screen_link(transform, start, end),
            theme::LINK_ACTIVE,
            2.0,
        );
    }

    for node in visible {
        draw_node(
            painter,
            transform,
            node,
            state.is_selected(node.id),
            state.hovered_handle.filter(|(id, _)| *id == node.id).map(|(_, h)| h),
            engine,
            textures,
            raster,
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
        theme::READOUT
    } else {
        theme::READOUT_OFF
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
        Pos2::new(
            state.rect.min.x + theme::READOUT_INSET,
            state.rect.max.y - theme::READOUT_BOTTOM,
        ),
        Align2::LEFT_TOP,
        text,
        FontId::monospace(theme::READOUT_SIZE),
        color,
    );

    render_messages(painter, state, engine);
}

fn render_messages(painter: &Painter, state: &CanvasState, engine: &LuauEngine) {
    for (index, (message, error)) in engine.messages().enumerate() {
        let color = if error { theme::ERROR } else { theme::MESSAGE };

        painter.text(
            Pos2::new(
                state.rect.min.x + theme::READOUT_INSET,
                state.rect.max.y
                    - theme::MESSAGE_BOTTOM
                    - (index + 1) as f32 * theme::MESSAGE_ROW,
            ),
            Align2::LEFT_TOP,
            message,
            FontId::monospace(theme::MESSAGE_SIZE),
            color,
        );
    }
}

fn draw_selection_box(painter: &Painter, transform: &CanvasTransform, state: &CanvasState) {
    let Some(bounds) = state.drag.selection_box() else {
        return;
    };

    let rect = transform.bounds_rect(bounds);

    painter.rect_filled(rect, 0.0, theme::SELECT_BOX_FILL);
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, theme::SELECT_BOX_STROKE),
        StrokeKind::Inside,
    );
}

fn screen_link(transform: &CanvasTransform, from: (f64, f64), to: (f64, f64)) -> [Pos2; 4] {
    link_points(from, to).map(|(x, y)| transform.to_screen(x, y))
}

fn draw_link(painter: &Painter, points: [Pos2; 4], color: Color32, width: f32) {
    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
        points,
        false,
        Color32::TRANSPARENT,
        Stroke::new(width, color),
    ));
}

fn draw_container_body(
    painter: &Painter,
    transform: &CanvasTransform,
    node: &crate::graph::Node,
    engine: &LuauEngine,
) {
    let rect = transform.bounds_rect(node.bounds());
    let radius = theme::NODE_RADIUS * transform.scale;

    painter.rect_filled(
        rect,
        radius,
        if engine.flag(node.id) == Some(false) {
            theme::CONTAINER_OFF_FILL
        } else {
            theme::CONTAINER_FILL
        },
    );
}

fn draw_node(
    painter: &Painter,
    transform: &CanvasTransform,
    node: &crate::graph::Node,
    selected: bool,
    hovered_handle: Option<Handle>,
    engine: &LuauEngine,
    textures: &mut Textures,
    raster: &mut TextRaster,
) {
    let rect = transform.bounds_rect(node.bounds());
    let radius = theme::NODE_RADIUS * transform.scale;
    let skipped = engine.is_skipped(node.id);
    let header = Rect::from_min_max(
        rect.min,
        Pos2::new(
            rect.max.x,
            rect.min.y + transform.length(crate::graph::Node::HEADER_HEIGHT),
        ),
    );

    let gate = if node.container {
        engine.flag(node.id)
    } else {
        None
    };

    if !node.container {
        painter.rect_filled(rect, radius, theme::NODE_FILL);
        widgets::draw(painter, transform, node, engine.elements(node.id), textures, raster);
    }

    let header_fill = if node.container {
        theme::CONTAINER_HEADER
    } else {
        theme::NODE_HEADER
    };

    painter.rect_filled(
        header,
        radius,
        if selected {
            header_fill.linear_multiply(theme::NODE_HEADER_BOOST)
        } else {
            header_fill
        },
    );

    let stroke = if node.container {
        theme::CONTAINER_STROKE
    } else {
        theme::NODE_STROKE
    };

    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(
            if selected {
                theme::SELECTED_STROKE_WIDTH
            } else {
                theme::NODE_STROKE_WIDTH
            },
            if selected { theme::NODE_SELECTED } else { stroke },
        ),
        StrokeKind::Inside,
    );

    if node.container {
        painter.rect_stroke(
            rect.shrink(transform.length(crate::graph::Node::CONTAINER_GRIP)),
            radius,
            Stroke::new(theme::NODE_STROKE_WIDTH, theme::CONTAINER_GRIP),
            StrokeKind::Inside,
        );

        painter.circle_filled(
            Pos2::new(
                rect.min.x + transform.length(theme::TITLE_INSET + theme::HELP_SIZE * 0.5),
                header.center().y,
            ),
            transform.length(theme::HELP_SIZE * 0.3),
            match gate {
                Some(true) => theme::ZONE_ON,
                Some(false) => theme::ZONE_OFF,
                None => theme::TEXT_DIM,
            },
        );
    }

    let inset = transform.length(theme::TITLE_INSET);
    let duration = engine.duration(node.id).and_then(|ms| {
        let style = transform.text(theme::DURATION_SIZE)?;

        Some(style.paint(
            painter,
            raster,
            Pos2::new(
                rect.max.x - inset - transform.length(theme::HELP_SIZE + theme::HELP_GAP),
                header.center().y,
            ),
            Align2::RIGHT_CENTER,
            format!("{ms:.2} ms"),
            theme::TEXT_DIM,
        ))
    });

    if let Some(style) = transform.text(theme::TITLE_SIZE) {
        let right = duration.map_or(header.max.x, |rect| rect.min.x - inset);
        let clip = Rect::from_min_max(header.min, Pos2::new(right, header.max.y))
            .intersect(painter.clip_rect());

        if clip.width() > 1.0 {
            let left = rect.min.x
                + inset
                + if node.container {
                    transform.length(theme::HELP_SIZE)
                } else {
                    0.0
                };

            style.paint(
                &painter.with_clip_rect(clip),
                raster,
                Pos2::new(left, header.center().y),
                Align2::LEFT_CENTER,
                &node.title,
                if skipped { theme::TEXT_DIM } else { theme::TEXT },
            );
        }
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
                PortKind::Input => theme::PORT_INPUT,
                PortKind::Output => theme::PORT_OUTPUT,
            };

            painter.circle_filled(center, transform.length(PORT_RADIUS), color);

            let Some(label) = node.port_label(kind, index) else {
                continue;
            };

            let Some(style) = transform.text(theme::LABEL_SIZE) else {
                continue;
            };

            let painter = &painter.with_clip_rect(rect.intersect(painter.clip_rect()));

            let offset = transform.length(PORT_RADIUS + theme::PORT_LABEL_OFFSET);
            let (anchor, x) = match kind {
                PortKind::Input => (Align2::LEFT_CENTER, center.x + offset),
                PortKind::Output => (Align2::RIGHT_CENTER, center.x - offset),
            };

            let Some(ty) = node.port_type(kind, index) else {
                style.paint(
                    painter,
                    raster,
                    Pos2::new(x, center.y),
                    anchor,
                    label,
                    theme::TEXT_DIM,
                );
                continue;
            };

            let gap = transform.length(theme::PORT_TYPE_GAP);

            match kind {
                PortKind::Input => {
                    let name = style.paint(
                        painter,
                        raster,
                        Pos2::new(x, center.y),
                        Align2::LEFT_CENTER,
                        label,
                        theme::TEXT_DIM,
                    );

                    style.paint(
                        painter,
                        raster,
                        Pos2::new(name.max.x + gap, center.y),
                        Align2::LEFT_CENTER,
                        format!("({ty})"),
                        theme::TEXT_TYPE,
                    );
                }
                PortKind::Output => {
                    let ty = style.paint(
                        painter,
                        raster,
                        Pos2::new(x, center.y),
                        Align2::RIGHT_CENTER,
                        format!("({ty})"),
                        theme::TEXT_TYPE,
                    );

                    style.paint(
                        painter,
                        raster,
                        Pos2::new(ty.min.x - gap, center.y),
                        Align2::RIGHT_CENTER,
                        label,
                        theme::TEXT_DIM,
                    );
                }
            }
        }
    }

    if skipped {
        painter.rect_filled(rect, radius, theme::SKIPPED);
    }
}

pub fn help_rect(node: &crate::graph::Node, transform: &CanvasTransform) -> Rect {
    let (_, _, max_x, max_y) = node.bounds();
    let right = max_x - theme::TITLE_INSET;
    let center = max_y - crate::graph::Node::HEADER_HEIGHT / 2.0;
    let half = theme::HELP_SIZE / 2.0;

    transform.bounds_rect((right - theme::HELP_SIZE, center - half, right, center + half))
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
    let grip = transform.bounds_rect(node.handle_box(handle, reach));

    let side = if active {
        theme::HANDLE_ACTIVE_SIDE
    } else if corner {
        theme::HANDLE_CORNER_SIDE
    } else {
        theme::HANDLE_SIDE
    };

    let color = if active {
        theme::NODE_SELECTED
    } else if selected {
        theme::NODE_HIGHLIGHT
    } else {
        theme::TEXT_DIM
    };

    painter.rect_filled(
        Rect::from_center_size(grip.center(), egui::Vec2::splat(side)),
        theme::HANDLE_RADIUS,
        color,
    );
}

fn draw_grid(painter: &Painter, transform: &CanvasTransform, step_mm: f64) {
    if step_mm <= 0.0 || transform.scale <= 0.0 {
        return;
    }

    if transform.length(step_mm) < theme::GRID_MIN_PX {
        return;
    }

    let rect = transform.rect;
    let (wmin_x, wmin_y) = transform.to_world(Pos2::new(rect.min.x, rect.max.y));
    let (wmax_x, wmax_y) = transform.to_world(Pos2::new(rect.max.x, rect.min.y));

    let x_start = (wmin_x / step_mm).floor() as i64;
    let x_end = (wmax_x / step_mm).ceil() as i64;
    let y_start = (wmin_y / step_mm).floor() as i64;
    let y_end = (wmax_y / step_mm).ceil() as i64;
    let count = (x_end - x_start).max(0) + (y_end - y_start).max(0);

    if count > theme::GRID_MAX_LINES {
        return;
    }

    let stroke = Stroke::new(1.0, theme::GRID);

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
    let (wmin_x, wmin_y) = transform.to_world(Pos2::new(rect.min.x, rect.max.y));
    let (wmax_x, wmax_y) = transform.to_world(Pos2::new(rect.max.x, rect.min.y));

    if wmin_y <= 0.0 && wmax_y >= 0.0 {
        let a = transform.to_screen(wmin_x, 0.0);
        let b = transform.to_screen(wmax_x, 0.0);
        painter.line_segment([a, b], Stroke::new(1.0, theme::AXIS_X));
    }

    if wmin_x <= 0.0 && wmax_x >= 0.0 {
        let a = transform.to_screen(0.0, wmin_y);
        let b = transform.to_screen(0.0, wmax_y);
        painter.line_segment([a, b], Stroke::new(1.0, theme::AXIS_Y));
    }
}
