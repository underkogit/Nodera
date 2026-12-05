use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2};

use super::textures::Textures;
use super::transform::{self, CanvasTransform};
use crate::elements::{self, Element, ImageSource};
use crate::graph::Node;

const TEXT: Color32 = Color32::from_rgb(215, 215, 220);
const TEXT_DIM: Color32 = Color32::from_rgb(150, 150, 160);
const BODY_FILL: Color32 = Color32::from_rgb(26, 26, 30);
const TRACK: Color32 = Color32::from_rgb(48, 48, 56);
const BAR: Color32 = Color32::from_rgb(120, 170, 255);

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
        let inner = area.shrink(elements::PAD as f32 * transform.scale);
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
) {
    if elements.is_empty() {
        return;
    }

    let Some(area) = body_area(transform, node) else {
        return;
    };

    let clipped = painter.with_clip_rect(area.intersect(painter.clip_rect()));
    clipped.rect_filled(area, 3.0 * transform.scale, BODY_FILL);

    for placement in layout(node, elements, transform) {
        draw_element(
            &clipped,
            transform,
            placement.element,
            placement.rect,
            textures,
        );
    }
}

fn body_area(transform: &CanvasTransform, node: &Node) -> Option<Rect> {
    let (min_x, min_y, max_x, max_y) = node.bounds();
    let rect = Rect::from_two_pos(
        transform.to_screen(min_x, max_y),
        transform.to_screen(max_x, min_y),
    );

    let scale = transform.scale;
    let ports = Node::HEADER_HEIGHT + node.rows() as f64 * Node::PORT_ROW;
    let top = rect.min.y + ports as f32 * scale;
    let bottom = rect.max.y - Node::FOOTER as f32 * scale;

    (bottom - top > 1.0)
        .then(|| Rect::from_min_max(Pos2::new(rect.min.x, top), Pos2::new(rect.max.x, bottom)))
}

fn stack<'a>(
    elements: &'a [Element],
    transform: &CanvasTransform,
    area: Rect,
    placed: &mut Vec<Placement<'a>>,
) {
    let scale = transform.scale;
    let gap = elements::GAP as f32 * scale;
    let mut y = area.min.y;

    for element in elements {
        let height = element.height() as f32 * scale;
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

    let gap = elements::GAP as f32 * transform.scale;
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
) {
    match element {
        Element::Text { value, size, color } => {
            if !value.is_empty()
                && let Some(pixels) = transform::font_px(*size, transform.scale)
            {
                painter.text(
                    rect.left_top(),
                    Align2::LEFT_TOP,
                    value,
                    FontId::proportional(pixels),
                    color.map_or(TEXT, |[r, g, b]| Color32::from_rgb(r, g, b)),
                );
            }
        }
        Element::Bar { value } => {
            let radius = rect.height() / 2.0;
            painter.rect_filled(rect, radius, TRACK);

            let filled = Rect::from_min_max(
                rect.min,
                Pos2::new(rect.min.x + rect.width() * *value as f32, rect.max.y),
            );
            painter.rect_filled(filled, radius, BAR);
        }
        Element::Separator => {
            painter.line_segment(
                [rect.left_center(), rect.right_center()],
                Stroke::new(1.0, TRACK),
            );
        }
        Element::Spacer { .. } => {}
        Element::Image { source, width, .. } => {
            draw_image(painter, transform, source, *width, rect, textures)
        }        Element::TextInput { .. } | Element::NumberInput { .. } | Element::FileInput { .. } => {
            painter.rect_filled(rect, 2.0 * transform.scale, TRACK);
        }
        Element::Row { .. } | Element::Column { .. } => {}
        Element::Unknown { kind } => {
            painter.rect_filled(rect, 2.0 * transform.scale, TRACK);

            if let Some(pixels) = transform::font_px(11.0, transform.scale) {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    kind,
                    FontId::proportional(pixels),
                    TEXT_DIM,
                );
            }
        }
    }
}

fn draw_image(
    painter: &Painter,
    transform: &CanvasTransform,
    source: &ImageSource,
    width: Option<f64>,
    rect: Rect,
    textures: &mut Textures,
) {
    let loaded = match source {
        ImageSource::Path(path) => textures.get(path),
        ImageSource::Bytes(data) => textures.get_bytes(data),
    };

    let Some((handle, [pixels_x, pixels_y])) = loaded else {
        placeholder(painter, transform, rect, source);
        return;
    };

    let aspect = pixels_x as f32 / pixels_y.max(1) as f32;
    let mut height = rect.height();
    let mut image_width = width.map_or(height * aspect, |value| value as f32 * transform.scale);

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

fn placeholder(painter: &Painter, transform: &CanvasTransform, rect: Rect, source: &ImageSource) {
    painter.rect_filled(rect, 2.0 * transform.scale, TRACK);

    if let Some(pixels) = transform::font_px(10.0, transform.scale) {
        let label = match source {
            ImageSource::Path(path) if !path.is_empty() => path.as_str(),
            _ => "no image",
        };

        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(pixels),
            TEXT_DIM,
        );
    }
}
