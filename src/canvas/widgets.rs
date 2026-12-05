use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke};

use super::textures::Textures;
use super::transform::CanvasTransform;
use crate::elements::{self, Element};
use crate::graph::Node;

const TEXT: Color32 = Color32::from_rgb(215, 215, 220);
const TEXT_DIM: Color32 = Color32::from_rgb(150, 150, 160);
const BODY_FILL: Color32 = Color32::from_rgb(26, 26, 30);
const TRACK: Color32 = Color32::from_rgb(48, 48, 56);
const BAR: Color32 = Color32::from_rgb(120, 170, 255);
const MIN_TEXT_PX: f32 = 6.0;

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

    let inner = area.shrink(elements::PAD as f32 * transform.scale);
    stack(&clipped, transform, elements, inner, textures);
}

fn body_area(transform: &CanvasTransform, node: &Node) -> Option<Rect> {
    let (min_x, min_y, max_x, max_y) = node.bounds();
    let rect = Rect::from_two_pos(
        transform.to_screen(min_x, max_y),
        transform.to_screen(max_x, min_y),
    );

    let scale = transform.scale;
    let top = rect.min.y + Node::HEADER_HEIGHT as f32 * scale;
    let bottom =
        rect.max.y - (node.rows() as f32 * Node::PORT_ROW as f32 + Node::FOOTER as f32) * scale;

    (bottom - top > 1.0)
        .then(|| Rect::from_min_max(Pos2::new(rect.min.x, top), Pos2::new(rect.max.x, bottom)))
}

fn stack(
    painter: &Painter,
    transform: &CanvasTransform,
    elements: &[Element],
    area: Rect,
    textures: &mut Textures,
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

        draw_element(painter, transform, element, cell, textures);
        y += height + gap;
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
            let font = *size as f32 * transform.scale;

            if font >= MIN_TEXT_PX && !value.is_empty() {
                painter.text(
                    rect.left_top(),
                    Align2::LEFT_TOP,
                    value,
                    FontId::proportional(font),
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
        }
        Element::Row { children } => draw_row(painter, transform, children, rect, textures),
        Element::Column { children } => stack(painter, transform, children, rect, textures),
        Element::Unknown { kind } => {
            painter.rect_filled(rect, 2.0 * transform.scale, TRACK);

            let font = 11.0 * transform.scale;
            if font >= MIN_TEXT_PX {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    kind,
                    FontId::proportional(font),
                    TEXT_DIM,
                );
            }
        }
    }
}

fn draw_row(
    painter: &Painter,
    transform: &CanvasTransform,
    children: &[Element],
    rect: Rect,
    textures: &mut Textures,
) {
    if children.is_empty() {
        return;
    }

    let gap = elements::GAP as f32 * transform.scale;
    let count = children.len() as f32;
    let width = ((rect.width() - gap * (count - 1.0)) / count).max(1.0);
    let mut x = rect.min.x;

    for child in children {
        let cell = Rect::from_min_size(Pos2::new(x, rect.min.y), egui::vec2(width, rect.height()));
        draw_element(painter, transform, child, cell, textures);
        x += width + gap;
    }
}

fn draw_image(
    painter: &Painter,
    transform: &CanvasTransform,
    source: &str,
    width: Option<f64>,
    rect: Rect,
    textures: &mut Textures,
) {
    let Some((handle, [pixels_x, pixels_y])) = textures.get(painter.ctx(), source) else {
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
        Rect::from_min_size(rect.left_top(), egui::vec2(image_width, height)),
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

fn placeholder(painter: &Painter, transform: &CanvasTransform, rect: Rect, source: &str) {
    painter.rect_filled(rect, 2.0 * transform.scale, TRACK);

    let font = 10.0 * transform.scale;
    if font >= MIN_TEXT_PX {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            if source.is_empty() { "no image" } else { source },
            FontId::proportional(font),
            TEXT_DIM,
        );
    }
}
