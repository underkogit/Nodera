use rust_i18n::t;

use crate::app::NoderaApp;
use crate::ui::widgets;

pub fn button(app: &mut NoderaApp, ui: &mut egui::Ui) {
    if widgets::button(ui, &t!("transport.play")).clicked() {
        app.canvas.play();
    }
}
