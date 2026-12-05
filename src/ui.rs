use egui::{Button, Color32, Response, RichText, Vec2};

const BUTTON_SIZE: Vec2 = Vec2::new(40.0, 25.0);
const CORNER_RADIUS: u8 = 0;
const TEXT_SIZE: f32 = 12.0;
const BUTTON_BG: Color32 = Color32::from_rgb(0x1d, 0x1f, 0x23);
const BUTTON_BG_ACTIVE: Color32 = Color32::from_rgb(0x33, 0x38, 0x42);
const BUTTON_TEXT: Color32 = Color32::from_rgb(0xf5, 0xf5, 0xf6);

pub fn button(ui: &mut egui::Ui, label: &str, active: bool) -> Response {
    let fill = if active { BUTTON_BG_ACTIVE } else { BUTTON_BG };

    ui.add(
        Button::new(RichText::new(label).size(TEXT_SIZE).color(BUTTON_TEXT))
            .min_size(BUTTON_SIZE)
            .fill(fill)
            .corner_radius(CORNER_RADIUS),
    )
}
