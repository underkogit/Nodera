mod canvas;
mod elements;
mod graph;
mod luau;
mod nodes;
mod ui;

use canvas::CVanvas;

pub const WINDOW_BG: egui::Color32 = egui::Color32::from_rgb(0x15, 0x15, 0x17);

struct NoderaApp {
    canvas: CVanvas,
    centered: bool,
}

impl NoderaApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            canvas: CVanvas::new(),
            centered: false,
        }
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
        egui::Frame::default().fill(WINDOW_BG).show(ui, |ui| {
            egui::Panel::top("menu")
                .resizable(false)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let _ = ui::button(ui, "File", false);
                        let _ = ui::button(ui, "View", false);
                    });
                });

            egui::Panel::bottom("transport")
                .resizable(false)
                .show(ui, |ui| self.canvas.transport(ui));

            egui::CentralPanel::default()
                .frame(egui::Frame::default())
                .show(ui, |ui| self.canvas.ui(ui));
        });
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