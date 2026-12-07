use egui::{Color32, CursorIcon, FontSelection, RichText, Sense, Stroke, Vec2, WidgetText};
use rust_i18n::t;

use crate::app::NoderaApp;
use crate::ui::theme;

const HEIGHT: f32 = 28.0;
const PAD: f32 = 11.0;
const GAP: f32 = 6.0;
const CLOSE: f32 = 15.0;
const CLOSE_INSET: f32 = 5.0;
const CLOSE_CROSS: f32 = 3.0;
const TEXT_SIZE: f32 = 12.0;
const MAX_TEXT: f32 = 150.0;
const ELLIPSIS: &str = "…";
const PLUS: Vec2 = Vec2::new(24.0, 24.0);
const PLUS_ARM: f32 = 5.0;
const THICKNESS: f32 = 1.4;

enum Hit {
    Select(usize),
    Close(usize),
    New,
}

pub fn bar(app: &mut NoderaApp, ui: &mut egui::Ui) {
    let mut hit = None;

    egui::ScrollArea::horizontal()
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;

                for index in 0..app.tab_count() {
                    let title = app.tab_title(index);

                    match tab(ui, &title, index == app.active_tab()) {
                        Some(Clicked::Select) => hit = Some(Hit::Select(index)),
                        Some(Clicked::Close) => hit = Some(Hit::Close(index)),
                        None => {}
                    }
                }

                if plus(ui) {
                    hit = Some(Hit::New);
                }
            });
        });

    match hit {
        Some(Hit::Select(index)) => app.select_tab(index),
        Some(Hit::Close(index)) => app.close_tab(index),
        Some(Hit::New) => app.new_tab(),
        None => {}
    }
}

enum Clicked {
    Select,
    Close,
}

fn tab(ui: &mut egui::Ui, title: &str, active: bool) -> Option<Clicked> {
    let measured = fitted(ui, title, theme::TAB_IDLE);
    let width = PAD + measured.size().x + GAP + CLOSE + CLOSE_INSET;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, HEIGHT), Sense::click());

    let close = egui::Rect::from_center_size(
        egui::pos2(rect.max.x - CLOSE_INSET - CLOSE * 0.5, rect.center().y),
        Vec2::splat(CLOSE),
    );

    let hovered = response.hover_pos();
    let on_close = hovered.is_some_and(|pos| close.contains(pos));
    let lit = response.hovered();
    let painter = ui.painter_at(rect);

    let fill = if active {
        theme::TAB_BG
    } else if lit {
        theme::HOVER
    } else {
        Color32::TRANSPARENT
    };

    painter.rect_filled(rect, theme::TAB_CORNERS, fill);

    if active {
        painter.rect_stroke(
            rect,
            theme::TAB_CORNERS,
            Stroke::new(1.0, theme::BORDER),
            egui::StrokeKind::Inside,
        );
    }

    let color = if active {
        theme::TAB_ACTIVE
    } else if lit {
        theme::TAB_HOVER
    } else {
        theme::TAB_IDLE
    };

    let text = fitted(ui, title, color);
    painter.galley(
        egui::pos2(rect.min.x + PAD, rect.center().y - text.size().y * 0.5),
        text,
        color,
    );

    if on_close {
        painter.rect_filled(close, 4, theme::RAISED);
    }

    let tint = if on_close { Color32::WHITE } else { color };
    let stroke = Stroke::new(THICKNESS, tint);
    let cross = close.shrink(CLOSE_CROSS);

    painter.line_segment([cross.left_top(), cross.right_bottom()], stroke);
    painter.line_segment([cross.right_top(), cross.left_bottom()], stroke);

    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let response = if on_close {
        response.on_hover_text(t!("tab.close").to_string())
    } else {
        response.on_hover_text(title.to_string())
    };

    if !response.clicked() {
        return None;
    }

    let at = response.interact_pointer_pos()?;

    Some(if close.contains(at) {
        Clicked::Close
    } else {
        Clicked::Select
    })
}

fn plus(ui: &mut egui::Ui) -> bool {
    let (rect, response) = ui.allocate_exact_size(PLUS, Sense::click());
    let painter = ui.painter_at(rect);
    let lit = response.hovered();

    if lit {
        painter.rect_filled(rect, 6, theme::HOVER);
    }

    let center = rect.center();
    let stroke = Stroke::new(THICKNESS, if lit { Color32::WHITE } else { theme::DIM });

    painter.line_segment(
        [
            egui::pos2(center.x - PLUS_ARM, center.y),
            egui::pos2(center.x + PLUS_ARM, center.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x, center.y - PLUS_ARM),
            egui::pos2(center.x, center.y + PLUS_ARM),
        ],
        stroke,
    );

    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(t!("tab.new").to_string())
        .clicked()
}

fn fitted(ui: &egui::Ui, title: &str, color: Color32) -> std::sync::Arc<egui::Galley> {
    let full = galley(ui, title, color);

    if full.size().x <= MAX_TEXT {
        return full;
    }

    let mut chars = title.chars().count();

    while chars > 1 {
        chars -= 1;

        let cut: String = title.chars().take(chars).collect();
        let short = galley(ui, &format!("{cut}{ELLIPSIS}"), color);

        if short.size().x <= MAX_TEXT {
            return short;
        }
    }

    galley(ui, ELLIPSIS, color)
}

fn galley(ui: &egui::Ui, text: &str, color: Color32) -> std::sync::Arc<egui::Galley> {
    WidgetText::from(RichText::new(text).size(TEXT_SIZE).color(color)).into_galley(
        ui,
        None,
        f32::INFINITY,
        FontSelection::Default,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(title: &str) -> (String, f32) {
        let ctx = egui::Context::default();
        let mut found = (String::new(), 0.0);

        let mut output = ctx.run_pass(Default::default(), |ctx| {
            ctx.root_ui(|ui| {
                let galley = fitted(ui, title, theme::TAB_IDLE);

                found = (galley.job.text.clone(), galley.size().x);
            });
        });

        output.textures_delta.clear();
        found
    }

    #[test]
    fn a_long_tab_title_is_elided_and_a_short_one_is_kept() {
        assert_eq!(drawn("Untitled").0, "Untitled");
        assert_eq!(drawn("two").0, "two");

        let long = "a-very-long-project-name-that-does-not-fit-into-a-tab";
        let (short, width) = drawn(long);

        assert!(short.ends_with(ELLIPSIS), "{short}");
        assert!(width <= MAX_TEXT, "{width}");
        assert!(short.chars().count() < long.chars().count());
        assert!(
            long.starts_with(short.trim_end_matches(ELLIPSIS)),
            "{short}"
        );
    }

    #[test]
    fn a_tab_is_as_wide_as_its_title_plus_the_close_button() {
        let (_, width) = drawn("Untitled");

        assert!(width > 0.0);
        assert!(PAD + width + GAP + CLOSE + CLOSE_INSET > width);
    }
}
