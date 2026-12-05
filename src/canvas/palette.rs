use egui::{RichText, Ui};

use crate::nodes::{KindId, NodeRegistry};

pub fn render(ui: &mut Ui, registry: &NodeRegistry, filter: &mut String) -> Option<KindId> {
    ui.set_min_width(230.0);

    ui.horizontal(|ui| {
        ui.label("Filter");
        ui.add(
            egui::TextEdit::singleline(filter)
                .desired_width(150.0)
                .hint_text("node name"),
        );
    });

    ui.separator();

    let needle = filter.trim().to_lowercase();
    let mut picked = None;

    if needle.is_empty() {
        for (category, kinds) in registry.grouped() {
            let _ = ui.menu_button(category, |ui| {
                for kind in kinds {
                    if ui.button(&kind.name).clicked() {
                        picked = Some(kind.id);
                    }
                }
            });
        }
    } else {
        let matches = registry.matching(&needle);

        if matches.is_empty() {
            ui.label(RichText::new("no matches").weak());
        }

        for kind in matches {
            if ui.button(format!("{} ({})", kind.name, kind.category)).clicked() {
                picked = Some(kind.id);
            }
        }
    }

    picked
}
