use egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, Vec2};

use super::textures::Textures;
use super::theme;
use super::transform::{self, CanvasTransform, TextRaster};
use crate::elements::{self, Element, ImageSource};
use crate::graph::Node;

pub struct Placement<'a> {
    pub element: &'a Element,
    pub rect: Rect,
}

pub fn layout<'a>(
    node: &Node,
    elements: &'a [Element],
    transform: &CanvasTransform,
) -> Vec<Placement<'a>> {
    let mut placed = Vec::new();

    if !elements.is_empty()
        && let Some(area) = body_area(transform, node)
    {
        let inner = area.shrink(transform.length(elements::PAD));
        stack(elements, transform, inner, &mut placed);
    }

    placed
}

pub fn draw(
    painter: &Painter,
    transform: &CanvasTransform,
    node: &Node,
    elements: &[Element],
    textures: &mut Textures,
    raster: &mut TextRaster,
) {
    if elements.is_empty() {
        return;
    }

    let Some(area) = body_area(transform, node) else {
        return;
    };

    let clipped = painter.with_clip_rect(area.intersect(painter.clip_rect()));
    clipped.rect_filled(area, theme::BODY_RADIUS * transform.scale, theme::BODY_FILL);

    for placement in layout(node, elements, transform) {
        draw_element(
            &clipped,
            transform,
            placement.element,
            placement.rect,
            textures,
            raster,
        );
    }
}

fn body_area(transform: &CanvasTransform, node: &Node) -> Option<Rect> {
    let rect = transform.bounds_rect(node.bounds());
    let ports = Node::HEADER_HEIGHT + node.rows() as f64 * Node::PORT_ROW;
    let top = rect.min.y + transform.length(ports);
    let bottom = rect.max.y - transform.length(Node::FOOTER);

    (bottom - top > 1.0)
        .then(|| Rect::from_min_max(Pos2::new(rect.min.x, top), Pos2::new(rect.max.x, bottom)))
}

fn stack<'a>(
    elements: &'a [Element],
    transform: &CanvasTransform,
    area: Rect,
    placed: &mut Vec<Placement<'a>>,
) {
    let gap = transform.length(elements::GAP);
    let mut y = area.min.y;

    for element in elements {
        let height = transform.length(element.height());
        let cell = Rect::from_min_max(
            Pos2::new(area.min.x, y),
            Pos2::new(area.max.x, (y + height).min(area.max.y)),
        );

        placed.push(Placement {
            element,
            rect: cell,
        });
        y += height + gap;

        match element {
            Element::Row { children } => row(children, transform, cell, placed),
            Element::Column { children } => stack(children, transform, cell, placed),
            _ => {}
        }
    }
}

fn row<'a>(
    children: &'a [Element],
    transform: &CanvasTransform,
    area: Rect,
    placed: &mut Vec<Placement<'a>>,
) {
    if children.is_empty() {
        return;
    }

    let gap = transform.length(elements::GAP);
    let count = children.len() as f32;
    let width = ((area.width() - gap * (count - 1.0)) / count).max(1.0);
    let mut x = area.min.x;

    for child in children {
        let cell = Rect::from_min_size(Pos2::new(x, area.min.y), Vec2::new(width, area.height()));
        placed.push(Placement {
            element: child,
            rect: cell,
        });
        x += width + gap;

        match child {
            Element::Row { children } => row(children, transform, cell, placed),
            Element::Column { children } => stack(children, transform, cell, placed),
            _ => {}
        }
    }
}

fn draw_element(
    painter: &Painter,
    transform: &CanvasTransform,
    element: &Element,
    rect: Rect,
    textures: &mut Textures,
    raster: &mut TextRaster,
) {
    match element {
        Element::Text { value, size, color } => {
            if value.is_empty() {
                return;
            }

            let Some(style) = transform::text_style(*size, transform.scale) else {
                return;
            };

            let tint = color.map_or(theme::TEXT, |[r, g, b]| Color32::from_rgb(r, g, b));
            style.paint(painter, raster, rect.left_center(), Align2::LEFT_CENTER, value, tint);
        }
        Element::Bar { value } => {
            let radius = rect.height() / 2.0;
            painter.rect_filled(rect, radius, theme::TRACK);

            let filled = Rect::from_min_max(
                rect.min,
                Pos2::new(rect.min.x + rect.width() * *value as f32, rect.max.y),
            );
            painter.rect_filled(filled, radius, theme::BAR);
        }
        Element::Separator => {
            painter.line_segment(
                [rect.left_center(), rect.right_center()],
                Stroke::new(1.0, theme::TRACK),
            );
        }
        Element::Spacer { .. } => {}
        Element::Image { source, width, .. } => {
            draw_image(painter, transform, source, *width, rect, textures, raster);
        }
        Element::TextInput { .. }
        | Element::NumberInput { .. }
        | Element::FileInput { .. }
        | Element::Select { .. } => {
            painter.rect_filled(
                rect,
                theme::ELEMENT_RADIUS * transform.scale,
                theme::TRACK,
            );
        }
        Element::Toggle { value, .. } => {
            toggle(painter, transform, rect, *value, false, raster);
        }
        Element::Row { .. } | Element::Column { .. } => {}
        Element::Unknown { kind } => {
            painter.rect_filled(
                rect,
                theme::ELEMENT_RADIUS * transform.scale,
                theme::TRACK,
            );

            if let Some(style) = transform.text(theme::UNKNOWN_SIZE) {
                style.paint(
                    painter,
                    raster,
                    rect.center(),
                    Align2::CENTER_CENTER,
                    kind,
                    theme::TEXT_DIM,
                );
            }
        }
    }
}

pub fn toggle(
    painter: &Painter,
    transform: &CanvasTransform,
    rect: Rect,
    value: bool,
    hovered: bool,
    raster: &mut TextRaster,
) {
    if rect.height() < 2.0 || rect.width() < 2.0 {
        return;
    }

    let radius = rect.height() / 2.0;
    let track = if value {
        theme::SWITCH_ON
    } else if hovered {
        theme::TRACK_HOVER
    } else {
        theme::TRACK
    };

    painter.rect_filled(rect, radius, track);

    let knob = (radius - transform.length(1.5)).max(1.0);
    let center = Pos2::new(
        if value {
            rect.max.x - radius
        } else {
            rect.min.x + radius
        },
        rect.center().y,
    );

    painter.circle_filled(center, knob, theme::SWITCH_KNOB);

    if let Some(style) = transform::text_style(theme::FIELD_SIZE, transform.scale) {
        style.paint(
            painter,
            raster,
            rect.center(),
            Align2::CENTER_CENTER,
            if value { "true" } else { "false" },
            if value { theme::TEXT } else { theme::TEXT_DIM },
        );
    }
}

fn draw_image(
    painter: &Painter,
    transform: &CanvasTransform,
    source: &ImageSource,
    width: Option<f64>,
    rect: Rect,
    textures: &mut Textures,
    raster: &mut TextRaster,
) {
    if !rect.intersects(painter.clip_rect()) {
        return;
    }

    let loaded = match source {
        ImageSource::Path(path) => textures.get(path),
        ImageSource::Bytes(data) => textures.get_bytes(data),
    };

    let Some((handle, [pixels_x, pixels_y])) = loaded else {
        placeholder(painter, transform, rect, source, raster);
        return;
    };

    let aspect = pixels_x as f32 / pixels_y.max(1) as f32;
    let mut height = rect.height();
    let mut image_width = width.map_or(height * aspect, |value| transform.length(value));

    if image_width > rect.width() {
        let factor = rect.width() / image_width;
        image_width *= factor;
        height *= factor;
    }

    painter.image(
        handle.id(),
        Rect::from_min_size(rect.left_top(), Vec2::new(image_width, height)),
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

fn placeholder(
    painter: &Painter,
    transform: &CanvasTransform,
    rect: Rect,
    source: &ImageSource,
    raster: &mut TextRaster,
) {
    painter.rect_filled(
        rect,
        theme::ELEMENT_RADIUS * transform.scale,
        theme::TRACK,
    );

    let Some(style) = transform.text(theme::PLACEHOLDER_SIZE) else {
        return;
    };

    let label = match source {
        ImageSource::Path(path) if !path.is_empty() => path.as_str(),
        _ => "no image",
    };

    style.paint(
        painter,
        raster,
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::TEXT_DIM,
    );
}
