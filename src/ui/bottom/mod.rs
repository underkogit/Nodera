pub mod play;
pub mod status;
pub mod stop;

use crate::app::NoderaApp;

pub fn bar(app: &mut NoderaApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        play::button(app, ui);
        stop::button(app, ui);
        ui.add_space(12.0);
        status::indicator(app, ui);
    });

    ui.add_space(6.0);
}
