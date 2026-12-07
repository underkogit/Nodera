use egui::{
    Align2, Color32, CursorIcon, FontId, FontSelection, Response, RichText, Sense, Stroke,
    StrokeKind, Vec2, WidgetText,
};

use super::theme;

const BUTTON_SIZE: Vec2 = Vec2::new(68.0, 28.0);
const MENU_WIDTH: f32 = 240.0;
const MENU_ROW: f32 = 28.0;
const MARKER_WIDTH: f32 = 14.0;
const CHECK: &str = "✓";
const TEXT_SIZE: f32 = 13.0;
const TEXT_MARGIN: Vec2 = Vec2::new(13.0, 5.0);
const DOT_SIZE: f32 = 8.0;

#[derive(Clone, Copy)]
pub struct Skin {
    fill: Color32,
    hover: Color32,
    pressed: Color32,
    stroke: Color32,
    stroke_hover: Color32,
    text: Color32,
    text_hover: Color32,
}

pub const PRIMARY: Skin = Skin {
    fill: theme::ACCENT,
    hover: theme::ACCENT_HOVER,
    pressed: theme::ACCENT_PRESSED,
    stroke: theme::ACCENT,
    stroke_hover: theme::ACCENT_HOVER,
    text: theme::ON_ACCENT,
    text_hover: theme::ON_ACCENT,
};

pub const OUTLINE: Skin = Skin {
    fill: Color32::TRANSPARENT,
    hover: theme::HOVER,
    pressed: theme::PANEL_LIGHT,
    stroke: theme::BORDER,
    stroke_hover: theme::BORDER_HOVER,
    text: theme::TEXT,
    text_hover: Color32::WHITE,
};

pub fn button(ui: &mut egui::Ui, label: &str) -> Response {
    painted(ui, label, PRIMARY)
}

pub fn outline(ui: &mut egui::Ui, label: &str) -> Response {
    painted(ui, label, OUTLINE)
}

fn painted(ui: &mut egui::Ui, label: &str, skin: Skin) -> Response {
    let measured = galley(ui, label, skin.text);
    let desired = Vec2::new(
        BUTTON_SIZE.x.max(measured.size().x + TEXT_MARGIN.x * 2.0),
        BUTTON_SIZE.y.max(measured.size().y + TEXT_MARGIN.y * 2.0),
    );

    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let (fill, stroke, color) = state(
        response.is_pointer_button_down_on(),
        response.hovered(),
        &skin,
    );

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, theme::RADIUS, fill);
    painter.rect_stroke(
        rect,
        theme::RADIUS,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );

    let text = galley(ui, label, color);
    painter.galley(rect.min + (rect.size() - text.size()) * 0.5, text, color);

    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn state(pressed: bool, hovered: bool, skin: &Skin) -> (Color32, Color32, Color32) {
    if pressed {
        (skin.pressed, skin.stroke_hover, skin.text_hover)
    } else if hovered {
        (skin.hover, skin.stroke_hover, skin.text_hover)
    } else {
        (skin.fill, skin.stroke, skin.text)
    }
}

pub fn status(ui: &mut egui::Ui, label: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(DOT_SIZE), Sense::hover());

    ui.painter()
        .circle_filled(rect.center(), DOT_SIZE * 0.5, color);

    ui.add_space(TEXT_MARGIN.x * 0.5);
    ui.label(RichText::new(label).size(TEXT_SIZE).color(theme::MUTED));
}

pub fn action(ui: &mut egui::Ui, label: &str, shortcut: &str, active: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(MENU_WIDTH, MENU_ROW), Sense::click());

    let painter = ui.painter_at(rect);

    let fill = if active {
        theme::PANEL_LIGHT
    } else if response.hovered() {
        theme::HOVER
    } else {
        Color32::TRANSPARENT
    };

    painter.rect_filled(rect, 6, fill);

    let marker = rect.min.x + TEXT_MARGIN.x;

    if active {
        painter.text(
            egui::pos2(marker, rect.center().y),
            Align2::LEFT_CENTER,
            CHECK,
            FontId::proportional(TEXT_SIZE),
            theme::TEXT,
        );
    }

    let label_galley = galley(ui, label, theme::TEXT);
    painter.galley(
        egui::pos2(
            marker + MARKER_WIDTH,
            rect.center().y - label_galley.size().y * 0.5,
        ),
        label_galley,
        theme::TEXT,
    );

    if !shortcut.is_empty() {
        let hint = galley(ui, shortcut, theme::MUTED);
        painter.galley(
            egui::pos2(
                rect.max.x - TEXT_MARGIN.x - hint.size().x,
                rect.center().y - hint.size().y * 0.5,
            ),
            hint,
            theme::MUTED,
        );
    }

    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn galley(ui: &egui::Ui, text: &str, color: Color32) -> std::sync::Arc<egui::Galley> {
    WidgetText::from(RichText::new(text).size(TEXT_SIZE).color(color)).into_galley(
        ui,
        None,
        f32::INFINITY,
        FontSelection::Default,
    )
}

pub fn menu_button<R>(
    ui: &mut egui::Ui,
    label: &str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Response {
    let rest = ui.style().visuals.widgets.clone();

    let button = egui::Button::new(WidgetText::from(RichText::new(label).size(TEXT_SIZE)))
        .min_size(BUTTON_SIZE)
        .corner_radius(theme::RADIUS);

    ui.scope(|ui| {
        let widgets = &mut ui.style_mut().visuals.widgets;

        widgets.inactive.bg_fill = OUTLINE.fill;
        widgets.inactive.weak_bg_fill = OUTLINE.fill;
        widgets.inactive.bg_stroke = Stroke::new(1.0, OUTLINE.stroke);
        widgets.inactive.fg_stroke = Stroke::new(1.0, OUTLINE.text);

        widgets.hovered = widgets.inactive;
        widgets.hovered.bg_fill = OUTLINE.hover;
        widgets.hovered.weak_bg_fill = OUTLINE.hover;
        widgets.hovered.bg_stroke = Stroke::new(1.0, OUTLINE.stroke_hover);
        widgets.hovered.fg_stroke = Stroke::new(1.0, OUTLINE.text_hover);

        widgets.active = widgets.hovered;
        widgets.active.bg_fill = OUTLINE.pressed;
        widgets.active.weak_bg_fill = OUTLINE.pressed;

        widgets.open = widgets.hovered;

        egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
            ui.style_mut().visuals.widgets = rest.clone();
            add_contents(ui)
        })
    })
    .inner
    .0
    .on_hover_cursor(CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_changes_its_colours_when_hovered_and_pressed() {
        let idle = state(false, false, &OUTLINE);

        assert_eq!(idle, (OUTLINE.fill, OUTLINE.stroke, OUTLINE.text));
        assert_eq!(
            state(false, false, &PRIMARY),
            (PRIMARY.fill, PRIMARY.stroke, PRIMARY.text)
        );

        let hovered = state(false, true, &OUTLINE);
        assert_eq!(
            hovered,
            (OUTLINE.hover, OUTLINE.stroke_hover, OUTLINE.text_hover)
        );
        assert_ne!(hovered.0, idle.0);
        assert_ne!(hovered.2, idle.2);

        let pressed = state(true, true, &OUTLINE);
        assert_eq!(pressed.0, OUTLINE.pressed);
        assert_ne!(pressed.0, idle.0);
        assert_ne!(pressed.0, hovered.0);
    }

    #[test]
    fn the_primary_skin_is_light_on_dark_and_the_outline_one_is_the_opposite() {
        assert!(PRIMARY.fill.r() > 0x80 && PRIMARY.text.r() < 0x40);
        assert_eq!(OUTLINE.fill, Color32::TRANSPARENT);
        assert!(OUTLINE.text.r() > 0x80);
        assert_eq!(PRIMARY.hover, Color32::WHITE);
    }
}
