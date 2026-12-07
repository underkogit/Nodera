use rust_i18n::t;

use crate::ui::widgets;

pub fn button(ui: &mut egui::Ui) -> egui::Response {
    widgets::outline(ui, &t!("transport.stop"))
}
