use std::path::{Path, PathBuf};

use rust_i18n::t;

use crate::canvas::CVanvas;
use crate::ui;
use crate::ui::dialog;

pub const WINDOW_BG: egui::Color32 = egui::Color32::from_rgb(0x15, 0x15, 0x17);

const SAVE: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
const SAVE_AS: egui::KeyboardShortcut = egui::KeyboardShortcut::new(
    egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
    egui::Key::S,
);
const OPEN: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O);
const CLOSE: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::W);
const UNDO: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);
const REDO: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Y);
const REDO_ALT: egui::KeyboardShortcut = egui::KeyboardShortcut::new(
    egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
    egui::Key::Z,
);
const COPY: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::C);
const CUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::X);
const PASTE: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::V);
const SELECT_ALL: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::A);

pub enum Action {
    Open,
    Close,
    Save,
    SaveAs,
    Undo,
    Redo,
    ToggleConsole,
    ToggleSnapPosition,
    ToggleSnapSize,
    Exit,
}

fn forward_to_text_edit(ctx: &egui::Context, copy: bool, cut: bool, paste: bool) {
    let mut events = Vec::new();

    if copy {
        events.push(egui::Event::Copy);
    }

    if cut {
        events.push(egui::Event::Cut);
    }

    if paste
        && let Some(text) = system_text()
    {
        events.push(egui::Event::Paste(text));
    }

    if !events.is_empty() {
        ctx.input_mut(|input| input.events.extend(events));
    }
}

fn system_text() -> Option<String> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    clipboard.get_text().ok().filter(|text| !text.is_empty())
}

pub struct NoderaApp {
    pub canvas: CVanvas,
    pub project: Option<PathBuf>,
    pub console: bool,
    centered: bool,
    closing: bool,
}

impl NoderaApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::fonts::install(&cc.egui_ctx);

        Self {
            canvas: CVanvas::new(),
            project: None,
            console: false,
            centered: false,
            closing: false,
        }
    }

    #[cfg(test)]
    pub fn headless() -> Self {
        Self {
            canvas: CVanvas::new(),
            project: None,
            console: true,
            centered: false,
            closing: false,
        }
    }

    pub fn can_undo(&self) -> bool {
        self.canvas.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.canvas.history.can_redo()
    }

    pub fn perform(&mut self, action: Action) {
        match action {
            Action::Open => self.open(),
            Action::Close => self.close(),
            Action::Save => self.save(None),
            Action::SaveAs => self.save_as(),
            Action::Undo => {
                self.canvas.undo();
            }
            Action::Redo => {
                self.canvas.redo();
            }
            Action::ToggleConsole => self.console = !self.console,
            Action::ToggleSnapPosition => {
                self.canvas.state.snap_position = !self.canvas.state.snap_position;
            }
            Action::ToggleSnapSize => {
                self.canvas.state.snap_size = !self.canvas.state.snap_size;
            }
            Action::Exit => self.closing = true,
        }
    }

    pub fn open(&mut self) {
        if let Some(path) = dialog::pick_project() {
            self.load(&path);
        }
    }

    pub fn close(&mut self) {
        self.canvas.close();
        self.project = None;

        self.canvas
            .engine
            .notify(t!("message.project_closed").to_string());
    }

    pub fn save(&mut self, path: Option<PathBuf>) {
        let Some(target) = path.or_else(|| self.project.clone()).or_else(dialog::pick_project_target)
        else {
            return;
        };

        match self.canvas.save_project(&target) {
            Ok(()) => {
                self.project = Some(target.clone());
                self.canvas.engine.notify(
                    t!("message.project_saved", path = target.display().to_string()).to_string(),
                );
            }
            Err(error) => self.canvas.engine.report(error),
        }
    }

    pub fn save_as(&mut self) {
        let Some(path) = dialog::pick_project_target() else {
            return;
        };

        self.save(Some(path));
    }

    pub fn load(&mut self, path: &Path) {
        match self.canvas.load_project(path) {
            Ok(()) => {
                self.project = Some(path.to_path_buf());
                self.canvas
                    .engine
                    .notify(t!("message.project_opened").to_string());
            }
            Err(error) => self.canvas.engine.report(error),
        }
    }

    pub fn shortcuts(&mut self, ctx: &egui::Context) {
        let (save_as, save, open, close, redo, redo_alt, undo) = ctx.input_mut(|input| {
            (
                input.consume_shortcut(&SAVE_AS),
                input.consume_shortcut(&SAVE),
                input.consume_shortcut(&OPEN),
                input.consume_shortcut(&CLOSE),
                input.consume_shortcut(&REDO),
                input.consume_shortcut(&REDO_ALT),
                input.consume_shortcut(&UNDO),
            )
        });

        if save_as {
            self.save_as();
        } else if save {
            self.save(None);
        }

        if open {
            self.open();
        }

        if close {
            self.close();
        }

        if redo || redo_alt {
            self.canvas.redo();
        }

        if undo {
            self.canvas.undo();
        }

        let (copy, cut, paste, select_all) = ctx.input_mut(|input| {
            (
                input.consume_shortcut(&COPY),
                input.consume_shortcut(&CUT),
                input.consume_shortcut(&PASTE),
                input.consume_shortcut(&SELECT_ALL),
            )
        });

        if ctx.text_edit_focused() {
            forward_to_text_edit(ctx, copy, cut, paste);
            return;
        }

        if copy {
            self.canvas.copy_selection();
        }

        if cut {
            self.canvas.cut_selection();
        }

        if paste {
            self.canvas.paste_clipboard();
        }

        if select_all {
            self.canvas.select_all();
        }
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        egui::Frame::default().fill(WINDOW_BG).show(ui, |ui| {
            egui::Panel::top("menu")
                .resizable(false)
                .show(ui, |ui| ui::top::bar(self, ui));

            egui::Panel::bottom("transport")
                .resizable(false)
                .frame(egui::Frame::default())
                .show(ui, |ui| ui::bottom::bar(self, ui));

            egui::CentralPanel::default()
                .frame(egui::Frame::default())
                .show(ui, |ui| self.canvas.ui(ui));
        });

        let ctx = ui.ctx().clone();
        ui::windows::console::show(self, &ctx);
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

        if self.closing {
            self.closing = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        self.shortcuts(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        WINDOW_BG.to_normalized_gamma_f32()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_focused_text_edit_receives_the_clipboard_events() {
        let ctx = egui::Context::default();
        let mut events = Vec::new();

        let mut output = ctx.run_pass(Default::default(), |ctx| {
            forward_to_text_edit(ctx, true, true, false);
            events = ctx.input(|input| input.events.clone());
        });
        output.textures_delta.clear();

        assert!(events.iter().any(|event| matches!(event, egui::Event::Copy)));
        assert!(events.iter().any(|event| matches!(event, egui::Event::Cut)));
        assert!(!events.iter().any(|item| matches!(item, egui::Event::Paste(_))));
    }
}
