mod canvas;
mod dialog;
mod elements;
mod graph;
mod luau;
mod nodes;
mod project;
mod ui;

use std::path::PathBuf;

use canvas::CVanvas;
use dialog::{Dialog, Outcome, Purpose};

pub const WINDOW_BG: egui::Color32 = egui::Color32::from_rgb(0x15, 0x15, 0x17);

struct NoderaApp {
    canvas: CVanvas,
    centered: bool,
    dialog: Option<Dialog>,
    project: Option<PathBuf>,
    console: bool,
}

impl NoderaApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            canvas: CVanvas::new(),
            centered: false,
            dialog: None,
            project: None,
            console: false,
        }
    }

    fn file_menu(&mut self, ui: &mut egui::Ui) {
        let mut open = false;
        let mut save = false;
        let mut save_as = false;
        let mut exit = false;

        ui::menu_button(ui, "File", |ui| {
            if ui::button(ui, "Открыть…", false).clicked() {
                open = true;
            }

            if ui::button(ui, "Сохранить", false).clicked() {
                save = true;
            }

            if ui::button(ui, "Сохранить как…", false).clicked() {
                save_as = true;
            }

            if ui::button(ui, "Выход", false).clicked() {
                exit = true;
            }
        });

        if open {
            self.dialog = Some(Dialog::open());
        }

        if save_as {
            self.dialog = Some(Dialog::save());
        }

        if save {
            self.save(None);
        }

        if exit {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn view_menu(&mut self, ui: &mut egui::Ui) {
        let mut console = false;

        ui::menu_button(ui, "View", |ui| {
            let label = if self.console {
                "[x] Консоль"
            } else {
                "[ ] Консоль"
            };

            if ui::button(ui, label, self.console).clicked() {
                console = true;
            }
        });

        if console {
            self.console = !self.console;
        }
    }

    fn save(&mut self, path: Option<PathBuf>) {
        let target = path.or_else(|| self.project.clone());

        let Some(path) = target else {
            self.dialog = Some(Dialog::save());
            return;
        };

        match self.canvas.save_project(&path) {
            Ok(()) => {
                self.project = Some(path.clone());
                self.canvas
                    .engine
                    .notify(format!("проект сохранён: {}", path.display()));
            }
            Err(error) => self.canvas.engine.report(error),
        }
    }

    fn handle_dialog(&mut self, ctx: &egui::Context) {
        let outcome = self
            .dialog
            .as_mut()
            .map(|dialog| dialog.show(ctx));

        match outcome {
            None | Some(Outcome::Pending) => {}
            Some(Outcome::Cancelled) => self.dialog = None,
            Some(Outcome::Accepted { purpose, path }) => {
                self.dialog = None;

                match purpose {
                    Purpose::Open => match self.canvas.load_project(&path) {
                        Ok(()) => {
                            self.project = Some(path);
                            self.canvas.engine.notify("проект открыт".to_owned());
                        }
                        Err(error) => self.canvas.engine.report(error),
                    },
                    Purpose::Save => self.save(Some(path)),
                }
            }
        }
    }

    fn console_window(&mut self, ctx: &egui::Context) {
        if !self.console {
            return;
        }

        let logs = self.canvas.engine.logs();
        let mut open = true;

        egui::Window::new("Console")
            .open(&mut open)
            .default_width(560.0)
            .min_width(320.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui::button(ui, "Очистить", false).clicked() {
                        self.canvas.engine.clear_logs();
                    }

                    ui.label(format!("строк: {}", logs.len()));
                });

                ui.separator();

                if logs.is_empty() {
                    ui.label("Пусто. print(...) из нод и сообщения движка попадают сюда.");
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
                            ui.label(
                                egui::RichText::new(text.as_str())
                                    .monospace()
                                    .color(color),
                            );
                        }
                    });
            });

        if !open {
            self.console = false;
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        egui::Frame::default().fill(WINDOW_BG).show(ui, |ui| {
            egui::Panel::top("menu")
                .resizable(false)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        self.file_menu(ui);
                        self.view_menu(ui);
                    });
                });

            egui::Panel::bottom("transport")
                .resizable(false)
                .show(ui, |ui| self.canvas.transport(ui));

            egui::CentralPanel::default()
                .frame(egui::Frame::default())
                .show(ui, |ui| self.canvas.ui(ui));

            let ctx = ui.ctx().clone();
            self.handle_dialog(&ctx);
            self.console_window(&ctx);
        });
    }
}

impl eframe::App for NoderaApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.centered
            && let Some(command) = egui::ViewportCommand::center_on_screen(ctx)
        {
            ctx.send_viewport_cmd(command);
            self.centered = true;
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        WINDOW_BG.to_normalized_gamma_f32()
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "Nodera",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("Nodera")
                .with_inner_size([1280.0, 800.0])
                .with_min_inner_size([800.0, 600.0]),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(NoderaApp::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(dialog: bool) -> NoderaApp {
        NoderaApp {
            canvas: CVanvas::new(),
            centered: false,
            dialog: dialog.then(Dialog::open),
            project: None,
            console: true,
        }
    }

    fn texts(output: &egui::FullOutput) -> Vec<String> {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect()
    }

    fn run(app: &mut NoderaApp) -> egui::FullOutput {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 700.0),
            )),
            ..Default::default()
        };

        let mut output = ctx.run_pass(input, |ctx| {
            ctx.root_ui(|ui| {
                egui::CentralPanel::default().show(ui, |ui| app.draw(ui));
            });
        });

        output.textures_delta.clear();
        output
    }

    #[test]
    fn the_menus_the_transport_and_the_windows_render() {
        let mut app = app(true);
        let found = texts(&run(&mut app));

        assert!(found.iter().any(|text| text == "File"), "{found:?}");
        assert!(found.iter().any(|text| text == "View"), "{found:?}");
        assert!(found.iter().any(|text| text == "Play"), "{found:?}");
        assert!(found.iter().any(|text| text == "Stop"), "{found:?}");

        assert!(app.dialog.is_some());
        assert!(app.console);
    }

    #[test]
    fn a_project_is_saved_and_loaded_through_the_app() {
        let mut app = app(false);
        let path = std::env::temp_dir().join(format!("nodera-app-{}.nodera", std::process::id()));
        let _ = std::fs::remove_file(&path);

        app.save(Some(path.clone()));
        assert!(path.is_file());
        assert_eq!(app.project.as_deref(), Some(path.as_path()));

        let nodes = app.canvas.graph.nodes.len();
        app.canvas.load_project(&path).expect("load");

        assert_eq!(app.canvas.graph.nodes.len(), nodes);
        assert_eq!(app.canvas.graph.links.len(), 2);
        assert_eq!(app.canvas.graph.nodes[0].title, "Source");

        let _ = std::fs::remove_file(&path);
    }
}
