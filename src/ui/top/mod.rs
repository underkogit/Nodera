pub mod file;
pub mod tabs;
pub mod view;

use crate::app::NoderaApp;
use crate::ui::theme;

const PAD_X: i8 = 8;
const PAD_TOP: i8 = 0;
const PAD_BUTTOM: i8 = 0;
const MENU_GAP: f32 = 6.0;

pub fn frame() -> egui::Frame {
    egui::Frame::default()
        .fill(theme::BG)
        .inner_margin(egui::Margin {
            left: PAD_X,
            right: PAD_X,
            top: PAD_TOP,
            bottom: PAD_BUTTOM,
        })
}

pub fn bar(app: &mut NoderaApp, ui: &mut egui::Ui) {
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        file::menu(app, ui);
        view::menu(app, ui);
        ui.add_space(MENU_GAP);
        tabs::bar(app, ui);
    });

    let bottom = row.response.rect.bottom();
    let screen = ui.ctx().content_rect();

    ui.painter().with_clip_rect(screen).hline(
        screen.x_range(),
        bottom,
        egui::Stroke::new(1.0, theme::LINE),
    );
}
