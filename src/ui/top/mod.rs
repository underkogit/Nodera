pub mod file;
pub mod view;

use crate::app::NoderaApp;

pub fn bar(app: &mut NoderaApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        file::menu(app, ui);
        view::menu(app, ui);
    });
}
