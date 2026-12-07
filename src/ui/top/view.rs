use rust_i18n::t;

use crate::app::{Action, NoderaApp};
use crate::ui::widgets;

pub fn menu(app: &mut NoderaApp, ui: &mut egui::Ui) {
    let mut action = None;
    let shown = app.console;
    let snap_position = app.canvas().state.snap_position;
    let snap_size = app.canvas().state.snap_size;

    widgets::menu_button(ui, &t!("menu.view"), |ui| {
        if widgets::action(ui, &t!("menu.console"), "", shown) {
            action = Some(Action::ToggleConsole);
        }

        ui.separator();

        if widgets::action(ui, &t!("menu.snap_position"), "", snap_position) {
            action = Some(Action::ToggleSnapPosition);
        }

        if widgets::action(ui, &t!("menu.snap_size"), "", snap_size) {
            action = Some(Action::ToggleSnapSize);
        }
    });

    if let Some(action) = action {
        app.perform(action);
    }
}
