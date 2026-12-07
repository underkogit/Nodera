pub mod play;
pub mod status;
pub mod stop;

use crate::app::NoderaApp;

const PAD: f32 = 6.0;
const GAP: f32 = 12.0;

struct Row {
    play: egui::Response,
    stop: egui::Response,
}

pub fn bar(app: &mut NoderaApp, ui: &mut egui::Ui) -> egui::Rect {
    let size = row_size(app, ui);

        ui.add_space(PAD);

    let row = ui
        .vertical_centered(|ui| {
            ui.allocate_ui_with_layout(
                size,
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| row(app, ui),
            )
        })
        .inner;

    ui.add_space(PAD);

    if row.inner.play.clicked() {
        app.canvas.play();
    }

    if row.inner.stop.clicked() {
        app.canvas.stop();
    }

    row.response.rect
}

fn row(app: &NoderaApp, ui: &mut egui::Ui) -> Row {
    let play = play::button(ui);
    let stop = stop::button(ui);

    ui.add_space(GAP);
    status::indicator(app, ui);

    Row { play, stop }
}

fn row_size(app: &NoderaApp, ui: &mut egui::Ui) -> egui::Vec2 {
    let mut probe = ui.new_child(
        egui::UiBuilder::new()
            .invisible()
            .sizing_pass()
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );

    row(app, &mut probe);

    probe.min_rect().size()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))
    }

    fn input() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(screen()),
            ..Default::default()
        }
    }

    #[test]
    fn the_row_sits_in_the_middle_of_the_bar() {
        let ctx = egui::Context::default();
        let mut app = NoderaApp::headless();
        let mut bounds = (egui::Rect::NOTHING, egui::Rect::NOTHING);

        let mut output = ctx.run_pass(input(), |ctx| {
            ctx.root_ui(|ui| {
                let available = ui.available_rect_before_wrap();

                bounds = (bar(&mut app, ui), available);
            });
        });

        output.textures_delta.clear();

        let (row, available) = bounds;

        assert!(
            row.width() < available.width() * 0.5,
            "the row fills the bar: {row:?}"
        );
        assert!(
            (row.center().x - available.center().x).abs() < 1.0,
            "row {row:?} is not centered in {available:?}"
        );
    }

    #[test]
    fn the_bar_paints_no_panel_background() {
        let ctx = egui::Context::default();
        let mut app = NoderaApp::headless();
        let mut fill = egui::Color32::TRANSPARENT;

        let mut output = ctx.run_pass(input(), |ctx| {
            ctx.root_ui(|ui| {
                fill = ui.style().visuals.panel_fill;

                app.draw(ui);
            });
        });

        output.textures_delta.clear();

        let strip = egui::Rect::from_min_max(
            egui::pos2(screen().left(), screen().bottom() - 40.0),
            screen().right_bottom(),
        );

        assert!(
            !output
                .shapes
                .iter()
                .any(|clipped| clipped.clip_rect.intersects(strip)
                    && paints(&clipped.shape, strip, fill)),
            "the bar paints the panel background"
        );
    }

    fn paints(shape: &egui::Shape, strip: egui::Rect, fill: egui::Color32) -> bool {
        match shape {
            egui::Shape::Rect(rect) => rect.fill == fill && rect.rect.intersects(strip),
            egui::Shape::Vec(shapes) => shapes.iter().any(|shape| paints(shape, strip, fill)),
            _ => false,
        }
    }
}
