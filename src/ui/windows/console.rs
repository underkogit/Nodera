use rust_i18n::t;

use crate::app::NoderaApp;
use crate::ui::widgets;

pub fn show(app: &mut NoderaApp, ctx: &egui::Context) {
    if !app.console {
        return;
    }

    let logs = app.canvas.engine.logs();
    let title = t!("console.title").to_string();
    let mut open = true;

    egui::Window::new(title)
        .open(&mut open)
        .default_width(560.0)
        .min_width(320.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if widgets::button(ui, &t!("console.clear")).clicked() {
                    app.canvas.engine.clear_logs();
                }

                ui.label(t!("console.lines", count = logs.len()));
            });

            ui.separator();

            if logs.is_empty() {
                ui.label(t!("console.empty"));
                return;
            }

            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (text, error) in &logs {
                        let color = if *error {
                            egui::Color32::from_rgb(235, 140, 120)
                        } else {
                            egui::Color32::from_rgb(200, 200, 205)
                        };

                        ui.label(egui::RichText::new(text.as_str()).monospace().color(color));
                    }
                });
        });

    if !open {
        app.console = false;
    }
}
