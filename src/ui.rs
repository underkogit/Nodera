use egui::{Color32, FontSelection, Response, RichText, Sense, Vec2, WidgetText};

const BUTTON_SIZE: Vec2 = Vec2::new(40.0, 25.0);
const CORNER_RADIUS: u8 = 0;
const TEXT_SIZE: f32 = 12.0;
const BUTTON_BG: Color32 = Color32::from_rgb(0x1d, 0x1f, 0x23);
const BUTTON_BG_ACTIVE: Color32 = Color32::from_rgb(0x33, 0x38, 0x42);
const BUTTON_TEXT: Color32 = Color32::from_rgb(0xf5, 0xf5, 0xf6);
const TEXT_MARGIN: Vec2 = Vec2::new(8.0, 5.0);

pub fn button(ui: &mut egui::Ui, label: &str, active: bool) -> Response {
    let fill = if active { BUTTON_BG_ACTIVE } else { BUTTON_BG };

    let text = WidgetText::from(RichText::new(label).size(TEXT_SIZE).color(BUTTON_TEXT));
    let galley = text.into_galley(ui, None, f32::INFINITY, FontSelection::Default);

    let desired = Vec2::new(
        BUTTON_SIZE.x.max(galley.size().x + TEXT_MARGIN.x),
        BUTTON_SIZE.y.max(galley.size().y + TEXT_MARGIN.y),
    );

    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CORNER_RADIUS, fill);
    painter.galley(rect.min + (rect.size() - galley.size()) * 0.5, galley, BUTTON_TEXT);

    response
}

pub fn menu_button<R>(
    ui: &mut egui::Ui,
    label: &str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Response {
    let rest = ui.style().visuals.widgets.clone();
    let button = egui::Button::new(WidgetText::from(
        RichText::new(label).size(TEXT_SIZE).color(BUTTON_TEXT),
    ))
    .fill(BUTTON_BG)
    .corner_radius(CORNER_RADIUS)
    .min_size(BUTTON_SIZE);

    ui.scope(|ui| {
        let widgets = &mut ui.style_mut().visuals.widgets;
        widgets.hovered = widgets.inactive.clone();
        widgets.active = widgets.inactive.clone();

        egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
            ui.style_mut().visuals.widgets = rest.clone();
            add_contents(ui)
        })
    })
    .inner
    .0
}