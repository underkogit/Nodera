use rust_i18n::t;

use crate::app::{Action, NoderaApp};
use crate::ui::widgets;

pub fn menu(app: &mut NoderaApp, ui: &mut egui::Ui) {
    let mut action = None;

    widgets::menu_button(ui, &t!("menu.file"), |ui| {
        if widgets::action(ui, &t!("menu.open"), &t!("keys.open"), false) {
            action = Some(Action::Open);
        }

        if widgets::action(ui, &t!("menu.close"), &t!("keys.close"), false) {
            action = Some(Action::Close);
        }

        if widgets::action(ui, &t!("menu.save"), &t!("keys.save"), false) {
            action = Some(Action::Save);
        }

        if widgets::action(ui, &t!("menu.save_as"), &t!("keys.save_as"), false) {
            action = Some(Action::SaveAs);
        }

        ui.separator();

        if widgets::action(ui, &t!("menu.undo"), &t!("keys.undo"), !app.can_undo()) {
            action = Some(Action::Undo);
        }

        if widgets::action(ui, &t!("menu.redo"), &t!("keys.redo"), !app.can_redo()) {
            action = Some(Action::Redo);
        }

        ui.separator();

        if widgets::action(ui, &t!("menu.exit"), "", false) {
            action = Some(Action::Exit);
        }
    });

    if let Some(action) = action {
        app.perform(action);
    }
}
