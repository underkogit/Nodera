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

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn system_text() -> Option<String> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    clipboard.get_text().ok().filter(|text| !text.is_empty())
}

pub struct Tab {
    pub canvas: CVanvas,
    pub project: Option<PathBuf>,
}

impl Tab {
    fn new() -> Self {
        Self {
            canvas: CVanvas::new(),
            project: None,
        }
    }
}

pub struct NoderaApp {
    tabs: Vec<Tab>,
    active: usize,
    pub console: bool,
    centered: bool,
    closing: bool,
    styled: bool,
    darkened: bool,
}

impl NoderaApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::fresh();

        app.install(&cc.egui_ctx);
        app
    }

    fn fresh() -> Self {
        Self {
            tabs: vec![Tab::new()],
            active: 0,
            console: false,
            centered: false,
            closing: false,
            styled: false,
            darkened: false,
        }
    }

    pub fn install(&mut self, ctx: &egui::Context) {
        ui::fonts::install(ctx);
        ctx.set_theme(egui::ThemePreference::Dark);
        ctx.all_styles_mut(|style| *style = ui::theme::style());
        self.styled = true;
    }

    #[cfg(test)]
    pub fn headless() -> Self {
        Self {
            console: true,
            ..Self::fresh()
        }
    }

    pub fn canvas(&self) -> &CVanvas {
        &self.tabs[self.active].canvas
    }

    pub fn canvas_mut(&mut self) -> &mut CVanvas {
        &mut self.tabs[self.active].canvas
    }

    pub fn project(&self) -> Option<&Path> {
        self.tabs[self.active].project.as_deref()
    }

    pub fn set_project(&mut self, path: Option<PathBuf>) {
        self.tabs[self.active].project = path;
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn active_tab(&self) -> usize {
        self.active
    }

    pub fn tab_title(&self, index: usize) -> String {
        self.tabs
            .get(index)
            .and_then(|tab| tab.project.as_ref())
            .and_then(|path| path.file_stem())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| t!("tab.untitled").to_string())
    }

    pub fn select_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active = index;
        }
    }

    pub fn new_tab(&mut self) {
        self.tabs.push(Tab::new());
        self.active = self.tabs.len() - 1;
    }

    pub fn close_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }

        let mut tab = self.tabs.remove(index);

        tab.canvas.stop();

        if self.tabs.is_empty() {
            self.tabs.push(Tab::new());
            self.active = 0;
            return;
        }

        if self.active > index {
            self.active -= 1;
        }

        self.active = self.active.min(self.tabs.len() - 1);
    }

    pub fn can_undo(&self) -> bool {
        self.canvas().history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.canvas().history.can_redo()
    }

    pub fn perform(&mut self, action: Action) {
        match action {
            Action::Open => self.open(),
            Action::Close => self.close(),
            Action::Save => self.save(None),
            Action::SaveAs => self.save_as(),
            Action::Undo => {
                self.canvas_mut().undo();
            }
            Action::Redo => {
                self.canvas_mut().redo();
            }
            Action::ToggleConsole => self.console = !self.console,
            Action::ToggleSnapPosition => {
                let snap = self.canvas().state.snap_position;
                self.canvas_mut().state.snap_position = !snap;
            }
            Action::ToggleSnapSize => {
                let snap = self.canvas().state.snap_size;
                self.canvas_mut().state.snap_size = !snap;
            }
            Action::Exit => self.closing = true,
        }
    }

    pub fn open(&mut self) {
        if let Some(path) = dialog::pick_project() {
            self.open_file(path);
        }
    }

    pub fn open_file(&mut self, path: PathBuf) {
        if let Some(index) = self.tab_with(&path) {
            self.select_tab(index);

            self.canvas_mut().engine.notify(
                t!("message.project_focused", path = path.display().to_string()).to_string(),
            );

            return;
        }

        if !self.active_tab_is_pristine() {
            self.new_tab();
        }

        self.load(&path);
    }

    fn active_tab_is_pristine(&self) -> bool {
        let tab = &self.tabs[self.active];

        tab.project.is_none() && !tab.canvas.history.can_undo()
    }

    fn tab_with(&self, path: &Path) -> Option<usize> {
        let target = canonical(path);

        self.tabs
            .iter()
            .position(|tab| tab.project.as_deref().is_some_and(|open| canonical(open) == target))
    }

    pub fn close(&mut self) {
        self.canvas_mut().close();
        self.set_project(None);

        self.canvas_mut()
            .engine
            .notify(t!("message.project_closed").to_string());
    }

    pub fn save(&mut self, path: Option<PathBuf>) {
        let Some(target) = path
            .or_else(|| self.project().map(Path::to_path_buf))
            .or_else(dialog::pick_project_target)
        else {
            return;
        };

        match self.canvas().save_project(&target) {
            Ok(()) => {
                self.set_project(Some(target.clone()));
                self.canvas_mut().engine.notify(
                    t!("message.project_saved", path = target.display().to_string()).to_string(),
                );
            }
            Err(error) => self.canvas_mut().engine.report(error),
        }
    }

    pub fn save_as(&mut self) {
        let Some(path) = dialog::pick_project_target() else {
            return;
        };

        self.save(Some(path));
    }

    pub fn load(&mut self, path: &Path) {
        match self.canvas_mut().load_project(path) {
            Ok(()) => {
                self.set_project(Some(path.to_path_buf()));
                self.canvas_mut()
                    .engine
                    .notify(t!("message.project_opened").to_string());
            }
            Err(error) => self.canvas_mut().engine.report(error),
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
            self.canvas_mut().redo();
        }

        if undo {
            self.canvas_mut().undo();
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
            self.canvas_mut().copy_selection();
        }

        if cut {
            self.canvas_mut().cut_selection();
        }

        if paste {
            self.canvas_mut().paste_clipboard();
        }

        if select_all {
            self.canvas_mut().select_all();
        }
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        if !self.styled {
            self.install(ui.ctx());
        }

        egui::Frame::default().fill(ui::theme::BG).show(ui, |ui| {
            egui::Panel::top("menu")
                .resizable(false)
                .frame(ui::top::frame())
                .show(ui, |ui| ui::top::bar(self, ui));

            egui::Panel::bottom("transport")
                .resizable(false)
                .frame(egui::Frame::default())
                .show(ui, |ui| ui::bottom::bar(self, ui));

            egui::CentralPanel::default()
                .frame(egui::Frame::default())
                .show(ui, |ui| self.canvas_mut().ui(ui));
        });

        self.poll_hidden_tabs(ui.ctx());

        let ctx = ui.ctx().clone();
        ui::windows::console::show(self, &ctx);
    }

    fn poll_hidden_tabs(&mut self, ctx: &egui::Context) {
        let active = self.active;

        for (index, tab) in self.tabs.iter_mut().enumerate() {
            if index == active {
                continue;
            }

            tab.canvas.engine.poll_processes();

            if tab.canvas.engine.is_draining() {
                ctx.request_repaint();
            }
        }
    }
}

impl eframe::App for NoderaApp {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.darkened {
            self.darkened = ui::titlebar::darken(frame);
        }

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
        ui::theme::BG.to_normalized_gamma_f32()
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

    #[test]
    fn a_new_tab_starts_empty_beside_the_others_and_takes_focus() {
        let mut app = NoderaApp::headless();
        let before = app.canvas().graph.nodes.len();

        assert_eq!(app.tab_title(0), "Untitled");

        app.new_tab();

        assert_eq!(app.tab_count(), 2);
        assert_eq!(app.active_tab(), 1);
        assert_eq!(app.canvas().graph.nodes.len(), before);
        assert!(app.project().is_none());
        assert_eq!(app.tab_title(1), "Untitled");
        assert_eq!(app.tab_title(9), "Untitled");

        app.set_project(Some(std::path::PathBuf::from("somewhere/thing.nodera")));
        assert_eq!(app.tab_title(1), "thing");

        app.canvas_mut().graph.nodes.clear();

        app.select_tab(0);
        assert_eq!(app.canvas().graph.nodes.len(), before);
        assert_eq!(app.tab_title(0), "Untitled");
    }

    #[test]
    fn every_tab_keeps_its_own_project_and_history() {
        let mut app = NoderaApp::headless();
        let first = std::env::temp_dir().join(format!("nodera-tab-a-{}.nodera", std::process::id()));
        let second = std::env::temp_dir().join(format!("nodera-tab-b-{}.nodera", std::process::id()));
        let _ = std::fs::remove_file(&first);
        let _ = std::fs::remove_file(&second);

        app.save(Some(first.clone()));
        app.new_tab();
        app.save(Some(second.clone()));

        assert_eq!(app.project(), Some(second.as_path()));
        assert!(app.tab_title(1).starts_with("nodera-tab-b-"));

        app.canvas_mut().graph.nodes.clear();

        assert!(app.canvas().graph.nodes.is_empty());

        app.select_tab(0);

        assert_eq!(app.project(), Some(first.as_path()));
        assert_eq!(app.canvas().graph.nodes.len(), 3);
        assert!(app.tab_title(0).starts_with("nodera-tab-a-"));
        assert!(!app.can_undo());

        let before = app.canvas().snapshot();

        {
            let canvas = app.canvas_mut();
            let kind = canvas.registry.id_of("Clamp").expect("Clamp");

            canvas.registry.instantiate(&mut canvas.graph, kind, (0.0, 0.0));
        }

        app.canvas_mut().commit(&before);

        assert!(app.can_undo());
        assert_eq!(app.canvas().graph.nodes.len(), 4);

        app.select_tab(1);

        assert!(!app.can_undo());
        assert!(app.canvas().graph.nodes.is_empty());

        let _ = std::fs::remove_file(&first);
        let _ = std::fs::remove_file(&second);
    }

    #[test]
    fn opening_a_file_focuses_its_tab_or_takes_a_new_one() {
        let mut app = NoderaApp::headless();
        let path = std::env::temp_dir().join(format!("nodera-open-{}.nodera", std::process::id()));
        let _ = std::fs::remove_file(&path);

        app.save(Some(path.clone()));
        app.close();
        app.open_file(path.clone());

        assert_eq!(app.tab_count(), 1);
        assert_eq!(app.project(), Some(path.as_path()));

        app.new_tab();
        app.open_file(path.clone());

        assert_eq!(app.tab_count(), 2);
        assert_eq!(app.active_tab(), 0);
        assert_eq!(app.project(), Some(path.as_path()));

        app.open_file(path.clone());

        assert_eq!(app.tab_count(), 2);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn closing_a_tab_moves_the_focus_to_the_neighbour() {
        let mut app = NoderaApp::headless();

        app.new_tab();
        app.new_tab();
        assert_eq!(app.active_tab(), 2);

        app.close_tab(0);
        assert_eq!(app.tab_count(), 2);
        assert_eq!(app.active_tab(), 1);

        app.select_tab(0);
        app.close_tab(0);
        assert_eq!(app.tab_count(), 1);
        assert_eq!(app.active_tab(), 0);

        app.close_tab(0);
        assert_eq!(app.tab_count(), 1);
        assert_eq!(app.active_tab(), 0);
        assert!(app.project().is_none());
    }
}
