use egui::Color32;
use rust_i18n::t;

use crate::app::NoderaApp;
use crate::ui::widgets;

const RUNNING: Color32 = Color32::from_rgb(0x6d, 0xd0, 0x8a);
const IDLE: Color32 = Color32::from_rgb(0x77, 0x78, 0x80);

pub fn indicator(app: &NoderaApp, ui: &mut egui::Ui) {
    let (mut label, color) = match &app.canvas().state.run {
        Some(run) => {
            let (done, total) = run.progress();

            (
                t!("transport.running", done = done, total = total).to_string(),
                RUNNING,
            )
        }
        None => (t!("transport.idle").to_string(), IDLE),
    };

    if let Some(ms) = app.canvas().state.elapsed_ms() {
        label.push_str(&t!("transport.elapsed", ms = format!("{ms:.1}")));
    }

    widgets::status(ui, &label, color);
}
