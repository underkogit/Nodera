mod draw;
mod input;
mod palette;
pub mod state;
mod textures;
mod theme;
mod transform;
mod widgets;

pub use state::Run;

use std::path::Path;
use std::time::{Duration, Instant};

use egui::{Align2, FontId, Popup, PopupCloseBehavior, Rect, Sense};
use rust_i18n::t;

use state::CanvasState;
use textures::Textures;
use transform::{CanvasTransform, TextRaster};

use crate::elements::FileMode;
use crate::graph::{Graph, NodeId, Port};
use crate::history::History;
use crate::luau::LuauEngine;
use crate::nodes::{KindId, NodeRegistry};
use crate::project::Project;
use crate::ui::dialog;

const BROWSE_MIN: f32 = 9.0;
const BROWSE_MAX: f32 = 42.0;
#[cfg(test)]
const RUN_SLICE: Duration = Duration::from_secs(600);
#[cfg(not(test))]
const RUN_SLICE: Duration = Duration::from_millis(12);
const PASTE_OFFSET: f64 = 24.0;

fn help_text(registry: &NodeRegistry, kind: KindId) -> String {
    registry
        .kind(kind)
        .map(|kind| kind.help.clone())
        .filter(|help| !help.is_empty())
        .unwrap_or_else(|| "привет".to_owned())
}

#[derive(Clone)]
pub struct Field {
    pub node: NodeId,
    pub key: String,
    pub rect: Rect,
    pub mode: Option<FileMode>,
    pub default: String,
    pub options: Vec<String>,
    pub numeric: bool,
    pub toggle: bool,
}

pub struct CVanvas {
    pub state: CanvasState,
    pub graph: Graph,
    pub registry: NodeRegistry,
    pub engine: LuauEngine,
    pub textures: Textures,
    pub history: History,
    text_raster: TextRaster,
}

impl Default for CVanvas {
    fn default() -> Self {
        Self::new()
    }
}

impl CVanvas {
    pub fn new() -> Self {
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        let mut engine = LuauEngine::new("nodes");

        engine.scan(&mut registry, &mut graph, true);

        let source = registry.id_of("Source").expect("builtin Source");
        let add = registry.id_of("Add").expect("builtin Add");
        let output = registry.id_of("Output").expect("builtin Output");

        let source = registry.instantiate(&mut graph, source, (-260.0, 40.0));
        let add = registry.instantiate(&mut graph, add, (-30.0, 0.0));
        let output = registry.instantiate(&mut graph, output, (200.0, 40.0));

        if let (Some(source), Some(add), Some(output)) = (source, add, output) {
            graph.link(source, 0, add, 0);
            graph.link(add, 0, output, 0);
        }

        Self {
            state: CanvasState::default(),
            graph,
            registry,
            engine,
            textures: Textures::new("nodes"),
            history: History::new(),
            text_raster: TextRaster::new(),
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let (response, painter) =
            ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());

        let rect = response.rect;
        self.state.rect = rect;

        self.engine.scan(&mut self.registry, &mut self.graph, false);
        self.sync_params();

        if self.state.is_running() {
            self.step_run();
            ui.ctx().request_repaint();
        } else {
            self.engine.refresh_ui(&self.graph, &self.registry, false);
        }

        self.engine.poll_processes();

        if self.engine.is_draining() {
            ui.ctx().request_repaint();
        }

        self.textures.poll(ui.ctx());
        self.sync_bodies();
        self.text_raster.begin_frame();

        let transform = CanvasTransform::new(rect, self.state.zoom, self.state.offset);
        draw::render_background(&painter, &transform);

        let fields = self.field_placements(&transform);
        let mut overlays: Vec<Rect> = fields.iter().map(|field| field.rect).collect();
        overlays.extend(self.help_rects(&transform));

        let action = input::handle_interaction(
            &mut self.state,
            &mut self.graph,
            &input::Scene {
                registry: &self.registry,
                fields: self.engine.fields(),
                overlays: &overlays,
            },
            &mut self.history,
            ui,
            &response,
            &transform,
        );

        match action {
            Some(input::MenuAction::Copy) => self.copy_selection(),
            Some(input::MenuAction::Cut) => self.cut_selection(),
            Some(input::MenuAction::Paste) => self.paste_clipboard(),
            Some(input::MenuAction::Group) => self.group_selection(),
            None => {}
        }

        draw::render_graph(
            &painter,
            &transform,
            &self.state,
            &self.graph,
            &self.engine,
            &mut self.textures,
            &mut self.text_raster,
        );

        let shift_held = ui.input(|i| i.modifiers.shift);
        draw::render_readout(&painter, &self.state, &self.graph, &self.engine, shift_held);

        self.render_fields(ui, &transform, &fields);
        self.render_help(ui, &transform);
        self.controls(ui, rect);
    }

    fn help_rects(&self, transform: &CanvasTransform) -> Vec<Rect> {
        self.graph
            .nodes
            .iter()
            .map(|node| draw::help_rect(node, transform))
            .filter(|rect| rect.intersects(transform.rect))
            .collect()
    }

    fn render_help(&mut self, ui: &mut egui::Ui, transform: &CanvasTransform) {
        let buttons: Vec<(KindId, Rect)> = self
            .graph
            .nodes
            .iter()
            .map(|node| (node.kind, draw::help_rect(node, transform)))
            .filter(|(_, rect)| rect.intersects(ui.clip_rect()))
            .collect();

        for (kind, rect) in buttons {
            let response = ui.allocate_rect(rect, Sense::click());
            let painter = ui.painter_at(rect);
            let color = if response.hovered() {
                theme::HELP_HOVER
            } else {
                theme::HELP
            };

            painter.rect_filled(rect, theme::ELEMENT_RADIUS * transform.scale, theme::TRACK);

            if let Some(style) = transform.text(theme::LABEL_SIZE) {
                style.paint(
                    &painter,
                    &mut self.text_raster,
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "?",
                    color,
                );
            }

            response.on_hover_text(help_text(&self.registry, kind));
        }
    }

    fn field_placements(&self, transform: &CanvasTransform) -> Vec<Field> {
        let mut placed = Vec::new();

        for node in &self.graph.nodes {
            for item in widgets::layout(node, self.engine.elements(node.id), transform) {
                let (key, default, options, mode, numeric, toggle) = match item.element {
                    crate::elements::Element::TextInput { key, value } => {
                        (key.clone(), value.clone(), Vec::new(), None, false, false)
                    }
                    crate::elements::Element::NumberInput { key, value } => {
                        (key.clone(), value.clone(), Vec::new(), None, true, false)
                    }
                    crate::elements::Element::FileInput { key, value, mode } => {
                        (key.clone(), value.clone(), Vec::new(), Some(*mode), false, false)
                    }
                    crate::elements::Element::Select {
                        key,
                        value,
                        options,
                    } => (
                        key.clone(),
                        value.clone(),
                        options.clone(),
                        None,
                        false,
                        false,
                    ),
                    crate::elements::Element::Toggle { key, value } => {
                        (key.clone(), value.to_string(), Vec::new(), None, false, true)
                    }
                    _ => continue,
                };

                if key.is_empty() {
                    continue;
                }

                placed.push(Field {
                    node: node.id,
                    key,
                    rect: item.rect,
                    mode,
                    default,
                    options,
                    numeric,
                    toggle,
                });
            }
        }

        placed
    }

    fn render_fields(&mut self, ui: &mut egui::Ui, transform: &CanvasTransform, fields: &[Field]) {
        let clip = ui.clip_rect();
        let edits: Vec<Field> = fields
            .iter()
            .filter(|field| field.rect.intersects(clip))
            .cloned()
            .collect();

        for field in edits {
            if field.toggle {
                self.toggle_field(ui, transform, &field);
                continue;
            }

            if !field.options.is_empty() {
                self.select_field(ui, transform, &field);
                continue;
            }

            self.input_field(ui, transform, &field);
        }
    }

    fn toggle_field(&mut self, ui: &mut egui::Ui, transform: &CanvasTransform, field: &Field) {
        let rect = field.rect;
        let response = ui.allocate_rect(rect, Sense::click());
        let value = self
            .engine
            .field(field.node, &field.key)
            .map_or(field.default == "true", |text| text == "true");

        widgets::toggle(
            &ui.painter_at(rect),
            transform,
            rect,
            value,
            response.hovered(),
            &mut self.text_raster,
        );

        if response.clicked() {
            self.engine
                .set_field(field.node, &field.key, (!value).to_string());
        }
    }

    fn select_field(&mut self, ui: &mut egui::Ui, transform: &CanvasTransform, field: &Field) {
        let stored = self
            .engine
            .field(field.node, &field.key)
            .filter(|text| !text.is_empty());
        let mut current = stored.unwrap_or(&field.default).to_owned();

        if !field.options.iter().any(|option| option == &current) {
            current = field.options[0].clone();
        }

        let rect = field.rect;
        let response = ui.allocate_rect(rect, Sense::click());
        let painter = ui.painter_at(rect);
        let radius = theme::ELEMENT_RADIUS * transform.scale;
        let fill = if response.hovered() {
            theme::TRACK_HOVER
        } else {
            theme::TRACK
        };
        painter.rect_filled(rect, radius, fill);

        let inset = transform.length(theme::FIELD_INSET);

        if let Some(style) = transform::text_style(theme::FIELD_SIZE, transform.scale) {
            style.paint(
                &painter,
                &mut self.text_raster,
                egui::pos2(rect.min.x + inset, rect.center().y),
                Align2::LEFT_CENTER,
                &current,
                theme::TEXT,
            );
        }

        let center = egui::pos2(rect.max.x - inset - transform.length(4.0), rect.center().y);
        let half = transform.length(3.0);
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(center.x - half, center.y - half * 0.5),
                egui::pos2(center.x + half, center.y - half * 0.5),
                egui::pos2(center.x, center.y + half * 0.5),
            ],
            theme::TEXT_DIM,
            egui::Stroke::NONE,
        ));

        let mut chosen = None;
        Popup::menu(&response)
            .close_behavior(PopupCloseBehavior::CloseOnClick)
            .show(|ui| {
                ui.set_min_width(rect.width().max(140.0));

                for option in &field.options {
                    if ui.selectable_label(option == &current, option).clicked() {
                        chosen = Some(option.clone());
                    }
                }
            });

        if let Some(option) = chosen {
            self.engine.set_field(field.node, &field.key, option);
        }
    }

    fn input_field(&mut self, ui: &mut egui::Ui, transform: &CanvasTransform, field: &Field) {
        let scale = transform.scale;
        let font = transform::text_style(theme::FIELD_SIZE, scale)
            .map_or_else(|| FontId::proportional(transform::MIN_READABLE_PX), |style| {
                FontId::proportional(style.pixels)
            });
        let inset = transform.length(theme::FIELD_INSET);
        let button = transform.length(crate::elements::FILE_BUTTON_WIDTH).clamp(BROWSE_MIN, BROWSE_MAX);
        let rect = field.rect;
        let stored = self
            .engine
            .field(field.node, &field.key)
            .unwrap_or("")
            .to_owned();
        let mut text = stored.clone();
        let inner = rect.shrink(inset);
        let browse = field.mode.is_some() && inner.width() > BROWSE_MAX;
        let edit_rect = if browse {
            Rect::from_min_max(inner.min, egui::pos2(inner.max.x - button - inset, inner.max.y))
        } else {
            inner
        };

        let response = ui.put(
            edit_rect,
            egui::TextEdit::singleline(&mut text)
                .frame(egui::Frame::NONE)
                .font(font.clone())
                .text_color(theme::TEXT)
                .align(Align2::LEFT_CENTER),
        );

        if response.changed() {
            let accepted = !field.numeric || numeric_draft(&text);
            let kept = if accepted { text } else { stored };
            self.engine.set_field(field.node, &field.key, kept);
        }

        if !browse {
            return;
        }

        let rect = Rect::from_min_max(
            egui::pos2(inner.max.x - button, inner.min.y),
            egui::pos2(inner.max.x, inner.max.y),
        );
        let response = ui.allocate_rect(rect, Sense::click());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, theme::ELEMENT_RADIUS * scale, theme::TRACK);

        if let Some(style) = transform::text_style(theme::LABEL_SIZE, scale) {
            style.paint(
                &painter,
                &mut self.text_raster,
                rect.center(),
                Align2::CENTER_CENTER,
                "…",
                theme::TEXT,
            );
        }

        if !response.clicked() {
            return;
        }

        let picked = match field.mode {
            Some(FileMode::Save) => dialog::pick_target(),
            _ => dialog::pick_source(),
        };

        if let Some(path) = picked {
            self.engine
                .set_field(field.node, &field.key, path.to_string_lossy().into_owned());
        }
    }

    fn sync_bodies(&mut self) {
        for node in &mut self.graph.nodes {
            node.body = crate::elements::height(self.engine.elements(node.id));
        }
    }

    fn sync_params(&mut self) {
        for node in &mut self.graph.nodes {
            let Some(kind) = self.registry.kind(node.kind) else {
                continue;
            };

            let emits = match kind.name.as_str() {
                crate::composite::INPUT => true,
                crate::composite::OUTPUT => false,
                _ => continue,
            };

            let name = self
                .engine
                .field(node.id, "name")
                .filter(|name| !name.is_empty())
                .unwrap_or(if emits { "in" } else { "out" })
                .to_owned();
            let ty = self
                .engine
                .field(node.id, "type")
                .unwrap_or_default()
                .to_owned();
            let port = Port::typed(name, ty);
            let slot = if emits {
                &mut node.outputs
            } else {
                &mut node.inputs
            };

            if slot.len() != 1 || slot[0] != port {
                *slot = vec![port];
            }
        }
    }

    pub fn group_selection(&mut self) {
        if !self.require_selection() {
            return;
        }

        let Some(path) = dialog::pick_node_target() else {
            return;
        };

        self.save_selection(&path);
    }

    fn require_selection(&mut self) -> bool {
        if self.state.selection.is_empty() {
            self.engine.notify(t!("message.nothing_selected").to_string());
            return false;
        }

        true
    }

    pub fn save_selection(&mut self, path: &Path) {
        if !self.require_selection() {
            return;
        }

        let mut keep: Vec<NodeId> = self.state.selection.clone();

        for id in self.state.selection.clone() {
            for member in self.graph.members(id) {
                if !keep.contains(&member) {
                    keep.push(member);
                }
            }
        }

        let name = crate::composite::name_of(path);
        let category = crate::composite::category_of(path);

        let saved = crate::composite::save(
            &self.graph,
            &self.registry,
            self.engine.fields(),
            &keep,
            &name,
            &category,
            path,
        );

        match saved {
            Ok(()) => {
                self.engine.scan(&mut self.registry, &mut self.graph, true);

                if self.under_nodes(path) {
                    self.engine.notify(
                        t!(
                            "message.node_saved",
                            name = name,
                            path = path.display().to_string()
                        )
                        .to_string(),
                    );
                } else {
                    self.engine.notify(
                        t!(
                            "message.node_outside",
                            name = name,
                            path = path.display().to_string()
                        )
                        .to_string(),
                    );
                }
            }
            Err(error) => self.engine.report(error),
        }
    }

    fn under_nodes(&self, path: &Path) -> bool {
        std::fs::canonicalize(path)
            .ok()
            .zip(std::fs::canonicalize(self.engine.root()).ok())
            .is_some_and(|(file, root)| file.starts_with(root))
    }

    pub fn play(&mut self) {
        self.engine.reset();
        let order = self.engine.begin_run(&self.graph);
        self.state.start_run();
        self.state.run = Some(Run::new(order));
        self.step_run();
        self.sync_bodies();
    }

    pub fn stop(&mut self) {
        self.state.finish_run();
        self.engine.kill_processes();
    }

    pub fn close(&mut self) {
        self.graph = Graph::new();
        self.history = History::new();
        self.engine.clear();
        self.textures.clear();
        self.text_raster.reset();

        let snap_position = self.state.snap_position;
        let snap_size = self.state.snap_size;
        let clipboard = std::mem::take(&mut self.state.clipboard);
        self.state = CanvasState::default();
        self.state.snap_position = snap_position;
        self.state.snap_size = snap_size;
        self.state.clipboard = clipboard;
    }

    fn step_run(&mut self) {
        let started = Instant::now();

        loop {
            if self.state.run.as_ref().is_some_and(Run::done) {
                self.state.finish_run();
                self.engine.finish_run();
                return;
            }

            let Some(id) = self.state.run.as_mut().and_then(Run::advance) else {
                return;
            };

            self.engine.evaluate_node(&self.graph, &self.registry, id);

            if started.elapsed() >= RUN_SLICE {
                return;
            }
        }
    }

    pub fn snapshot(&self) -> String {
        input::snapshot(&self.graph, &self.registry, self.engine.fields())
    }

    pub fn commit(&mut self, before: &str) {
        let after = self.snapshot();
        self.history.record(before, &after);
    }

    pub fn copy_selection(&mut self) {
        let copied = crate::project::copy(
            &self.graph,
            &self.registry,
            self.engine.fields(),
            &self.state.selection,
        );

        let Some(text) = copied else {
            self.engine.notify(t!("message.nothing_selected").to_string());
            return;
        };

        let count = self.state.selection.len();
        self.state.clipboard = text;
        self.state.paste_step = 0;
        self.engine
            .notify(t!("message.copied", count = count).to_string());
    }

    pub fn cut_selection(&mut self) {
        if self.state.selection.is_empty() {
            self.engine.notify(t!("message.nothing_selected").to_string());
            return;
        }

        let copied = crate::project::copy(
            &self.graph,
            &self.registry,
            self.engine.fields(),
            &self.state.selection,
        );

        let Some(text) = copied else {
            self.engine.notify(t!("message.nothing_selected").to_string());
            return;
        };

        let count = self.state.selection.len();
        self.state.clipboard = text;
        self.state.paste_step = 0;

        let before = self.snapshot();
        let selected: Vec<NodeId> = self.state.selection.drain(..).collect();

        for id in selected {
            self.graph.remove_node(id);
        }

        self.commit(&before);
        self.engine
            .notify(t!("message.cut", count = count).to_string());
    }

    pub fn paste_clipboard(&mut self) {
        if self.state.clipboard.is_empty() {
            self.engine.notify(t!("message.paste_empty").to_string());
            return;
        }

        let before = self.snapshot();
        let at = self.paste_point();
        let pasted = crate::project::paste(
            &self.state.clipboard,
            &mut self.graph,
            &self.registry,
            self.engine.fields_mut(),
            at,
        );

        match pasted {
            Ok(mut ids) => {
                ids.sort_by_key(|id| id.0);
                self.state.selection = ids;
                self.sync_bodies();
                self.commit(&before);
                let count = self.state.selection.len();
                self.engine
                    .notify(t!("message.pasted", count = count).to_string());
            }
            Err(error) => self.engine.report(error),
        }
    }

    pub fn select_all(&mut self) {
        self.state.selection = self.graph.nodes.iter().map(|node| node.id).collect();
    }

    fn paste_point(&mut self) -> (f64, f64) {
        let step = self.state.paste_step as f64 * PASTE_OFFSET;
        self.state.paste_step += 1;

        let anchor = self
            .state
            .paste_at
            .take()
            .filter(|point| finite_point(*point))
            .unwrap_or_else(|| self.anchor_point());

        (anchor.0 + step, anchor.1 + step)
    }

    fn anchor_point(&self) -> (f64, f64) {
        let (x, y) = self.state.mouse_world;

        if x.is_finite() && y.is_finite() {
            return (x, y);
        }

        if self.state.rect.is_finite() {
            let transform =
                CanvasTransform::new(self.state.rect, self.state.zoom, self.state.offset);
            let center = transform.to_world(self.state.rect.center());

            if finite_point(center) {
                return center;
            }
        }

        (0.0, 0.0)
    }

    pub fn save_project(&self, path: &Path) -> Result<(), String> {
        crate::project::save(&self.graph, &self.registry, self.engine.fields(), path)
    }

    pub fn load_project(&mut self, path: &Path) -> Result<(), String> {
        let before = self.snapshot();
        let project = crate::project::load(path)?;

        self.install(project);
        self.commit(&before);
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        let Some(text) = self.history.undo(&self.snapshot()) else {
            self.engine.notify(t!("message.history_empty").to_string());
            return false;
        };

        self.restore(&text);
        self.engine.notify(t!("message.undone").to_string());
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(text) = self.history.redo(&self.snapshot()) else {
            self.engine.notify(t!("message.history_full").to_string());
            return false;
        };

        self.restore(&text);
        self.engine.notify(t!("message.redone").to_string());
        true
    }

    fn restore(&mut self, text: &str) {
        match crate::project::parse(text, "history") {
            Ok(project) => self.install(project),
            Err(error) => self.engine.report(error),
        }
    }

    fn install(&mut self, project: Project) {
        let mut graph = Graph::new();
        let mut missing: Vec<String> = Vec::new();
        let mut restored = 0;

        for node in &project.nodes {
            let Some(kind) = self.registry.id_of(&node.kind) else {
                if !missing.contains(&node.kind) {
                    missing.push(node.kind.clone());
                }
                continue;
            };

            let spec = self.registry.kind(kind).expect("kind by id");
            let id = graph.restore_node(
                node.id,
                kind,
                spec.name.clone(),
                node.position,
                node.size,
                &spec.inputs,
                &spec.outputs,
            );

            if let Some(created) = graph.node_mut(id) {
                created.container = spec.container;
            }

            restored += 1;
        }

        for link in &project.links {
            graph.link(link.from, link.from_index, link.to, link.to_index);
        }

        graph.adopt_all();

        self.graph = graph;
        self.state.selection.clear();
        self.state.drag = state::DragMode::None;
        self.state.run = None;
        self.engine.reset();
        self.engine.restore_fields(restored_fields(&project.fields, &self.graph));
        self.sync_bodies();
        self.engine.notify(
            t!("message.project_loaded", count = restored).to_string(),
        );

        if !missing.is_empty() {
            self.engine.notify(
                t!("message.missing_types", list = missing.join(", ")).to_string(),
            );
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let Self {
            state,
            graph,
            registry,
            ..
        } = self;

        egui::Area::new(egui::Id::unique("canvas_controls"))
            .fixed_pos(egui::pos2(rect.max.x - 190.0, rect.max.y - 44.0))
            .show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    let mut picked = None;

                    let _ = ui.menu_button(t!("canvas.node_button"), |ui| {
                        picked = palette::render(ui, registry, &mut state.palette_filter);
                    });

                    if let Some(kind) = picked {
                        let transform =
                            CanvasTransform::new(state.rect, state.zoom, state.offset);
                        let world = transform.to_world(state.rect.center());

                        if let Some(id) = registry.instantiate(graph, kind, world) {
                            state.select_only(id);
                        }
                    }

                    if ui.button("−").clicked() {
                        state.zoom_out();
                    }
                    if ui.button("+").clicked() {
                        state.zoom_in();
                    }
                    if ui.button("⊡").clicked() {
                        state.center_view();
                    }
                });
            });
    }
}

fn finite_point(point: (f64, f64)) -> bool {
    point.0.is_finite() && point.1.is_finite()
}

fn numeric_draft(text: &str) -> bool {
    let mut digits = 0;
    let mut dot = false;
    let mut exponent = false;
    let mut chars = text.chars().peekable();

    if matches!(chars.peek(), Some('+') | Some('-')) {
        chars.next();
    }

    for symbol in chars {
        match symbol {
            '0'..='9' => digits += 1,
            '.' if !dot && !exponent => dot = true,
            'e' | 'E' if digits > 0 && !exponent => exponent = true,
            _ => return false,
        }
    }

    true
}

fn restored_fields(fields: &[crate::project::SavedField], graph: &Graph) -> crate::project::Fields {
    fields
        .iter()
        .filter(|field| graph.node(field.node).is_some())
        .fold(crate::project::Fields::new(), |mut map, field| {
            map.entry(field.node)
                .or_default()
                .insert(field.key.clone(), field.value.clone());
            map
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::{Element, ImageSource};
    use crate::graph::PortKind;
    use crate::luau::Value;
    use std::sync::Arc;

    fn screen() -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))
    }

    fn frame(
        canvas: &mut CVanvas,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(screen()),
            events,
            ..Default::default()
        };

        let mut output = ctx.run_pass(input, |ctx| {
            ctx.root_ui(|ui| {
                egui::CentralPanel::default().show(ui, |ui| canvas.ui(ui));
            });
        });

        output.textures_delta.clear();
        output
    }

    fn button(pos: egui::Pos2, button: egui::PointerButton, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::default(),
        }
    }

    fn click(
        canvas: &mut CVanvas,
        ctx: &egui::Context,
        pos: egui::Pos2,
        button: egui::PointerButton,
    ) {
        frame(canvas, ctx, vec![egui::Event::PointerMoved(pos)]);
        frame(
            canvas,
            ctx,
            vec![
                egui::Event::PointerMoved(pos),
                self::button(pos, button, true),
            ],
        );
        frame(
            canvas,
            ctx,
            vec![
                egui::Event::PointerMoved(pos),
                self::button(pos, button, false),
            ],
        );
    }

    fn drag(canvas: &mut CVanvas, ctx: &egui::Context, from: egui::Pos2, to: egui::Pos2) {
        let middle = from + (to - from) * 0.5;

        frame(canvas, ctx, vec![egui::Event::PointerMoved(from)]);
        frame(
            canvas,
            ctx,
            vec![
                egui::Event::PointerMoved(from),
                self::button(from, egui::PointerButton::Primary, true),
            ],
        );

        for step in [middle, to] {
            frame(canvas, ctx, vec![egui::Event::PointerMoved(step)]);
        }

        frame(
            canvas,
            ctx,
            vec![
                egui::Event::PointerMoved(to),
                self::button(to, egui::PointerButton::Primary, false),
            ],
        );
    }

    fn position(canvas: &CVanvas, title: &str) -> (f64, f64) {
        canvas
            .graph
            .nodes
            .iter()
            .find(|node| node.title == title)
            .map(|node| node.position)
            .unwrap_or_else(|| panic!("{title}"))
    }

    #[test]
    fn a_graph_is_evaluated_once_per_play_press() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        assert!(canvas.registry.id_of("Sine").is_some());
        assert!(canvas.engine.script_count() >= 5);
        assert_eq!(canvas.graph.nodes.len(), 3);

        let add = canvas
            .graph
            .nodes
            .iter()
            .find(|node| node.title == "Add")
            .expect("Add node")
            .id;

        assert!(!canvas.state.is_running());
        assert!(canvas.engine.lines(add).is_empty());

        frame(&mut canvas, &ctx, Vec::new());
        assert!(canvas.engine.lines(add).is_empty());

        canvas.play();

        let lines = canvas.engine.lines(add);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].0, "result");
        assert!(matches!(lines[0].1, Value::Number(_)));
        assert!(!canvas.state.is_running());

        for _ in 0..3 {
            frame(&mut canvas, &ctx, Vec::new());
        }
        assert_eq!(canvas.engine.lines(add).len(), 1);

        canvas.play();
        assert_eq!(canvas.engine.lines(add).len(), 1);
        assert!(!canvas.state.is_running());
    }

    const DOUBLER: &str = "\
nodera-node|1
name|Doubler
category|Math
node|1|Group Input|0|0|170|0
node|2|Add|200|0|170|0
node|3|Group Input|0|-120|170|0
node|4|Group Output|400|0|170|0
link|1|0|2|0
link|3|0|2|1
link|2|0|4|0
field|1|name|a
field|1|type|number
field|3|name|b
field|3|type|number
field|4|name|sum
field|4|type|number
";

    fn grouped(canvas: &mut CVanvas, text: &str) -> KindId {
        let composite = crate::composite::parse(text, "test").expect("composite");
        canvas.registry.register(crate::composite::spec(composite))
    }

    #[test]
    fn a_grouped_node_runs_the_graph_inside_it() {
        let mut canvas = CVanvas::new();
        let kind = grouped(&mut canvas, DOUBLER);

        assert!(canvas.registry.kind(kind).expect("kind").help.contains("Add"));

        let group = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("group node");
        let group_node = canvas.graph.node(group).expect("group");

        assert_eq!(group_node.title, "Doubler");
        assert_eq!(group_node.inputs[0], Port::typed("a", "number"));
        assert_eq!(group_node.inputs[1], Port::typed("b", "number"));
        assert_eq!(group_node.outputs, vec![Port::typed("sum", "number")]);
        assert!(!group_node.container);

        let number = canvas.registry.id_of("Number").expect("Number script");
        let left = canvas
            .registry
            .instantiate(&mut canvas.graph, number, (-400.0, 0.0))
            .expect("left");
        let right = canvas
            .registry
            .instantiate(&mut canvas.graph, number, (-400.0, -200.0))
            .expect("right");
        let output = canvas.registry.id_of("Output").expect("Output script");
        let sink = canvas
            .registry
            .instantiate(&mut canvas.graph, output, (400.0, 0.0))
            .expect("sink");

        canvas.engine.set_field(left, "value", "3");
        canvas.engine.set_field(right, "value", "4");
        canvas.graph.link(left, 0, group, 0);
        canvas.graph.link(right, 0, group, 1);
        canvas.graph.link(group, 0, sink, 0);

        canvas.play();

        let lines = canvas.engine.lines(sink);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].0, "value");
        assert_eq!(lines[0].1, Value::Number(7.0));
        assert!(canvas.engine.duration(group).is_some());

        let errors: Vec<String> = canvas
            .engine
            .messages()
            .filter(|(_, error)| *error)
            .map(|(text, _)| text.to_owned())
            .collect();

        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn a_group_keeps_the_defaults_of_the_nodes_inside_it() {
        let mut canvas = CVanvas::new();
        let kind = grouped(
            &mut canvas,
            "nodera-node|1\nname|Reader\nnode|1|Group Output|0|0|170|0\nnode|2|Text Case|200|0|170|0\nlink|2|0|1|0\nfield|2|text|hello\nfield|2|mode|upper\n",
        );
        let group = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("group");
        let output = canvas.registry.id_of("Output").expect("Output script");
        let sink = canvas
            .registry
            .instantiate(&mut canvas.graph, output, (300.0, 0.0))
            .expect("sink");

        canvas.graph.link(group, 0, sink, 0);
        canvas.play();

        let lines = canvas.engine.lines(sink);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].1, Value::Text("HELLO".to_owned()));
    }

    #[test]
    fn a_group_input_shows_the_parameter_it_declares() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let kind = canvas
            .registry
            .id_of(crate::composite::INPUT)
            .expect("Group Input script");
        let input = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("input node");

        frame(&mut canvas, &ctx, Vec::new());
        assert_eq!(
            canvas.graph.node(input).expect("node").outputs,
            vec![Port::typed("in", "")]
        );

        let elements = canvas.engine.elements(input);
        assert!(
            elements
                .iter()
                .any(|element| matches!(element, Element::TextInput { key, .. } if key == "name")),
            "{elements:?}"
        );
        assert!(
            elements.iter().any(|element| matches!(element, Element::Select { key, options, .. } if key == "type" && options.len() == 5)),
            "{elements:?}"
        );

        canvas.engine.set_field(input, "name", "a");
        canvas.engine.set_field(input, "type", "number");
        frame(&mut canvas, &ctx, Vec::new());

        assert_eq!(
            canvas.graph.node(input).expect("node").outputs,
            vec![Port::typed("a", "number")]
        );
    }

    #[test]
    fn a_group_that_contains_itself_stops_at_the_depth_limit() {
        let mut canvas = CVanvas::new();
        let kind = grouped(
            &mut canvas,
            "nodera-node|1\nname|Loop\nnode|1|Loop|0|0|170|0\nnode|2|Group Output|200|0|170|0\nlink|1|0|2|0\n",
        );
        let looped = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("looped group");
        let output = canvas.registry.id_of("Output").expect("Output script");
        let sink = canvas
            .registry
            .instantiate(&mut canvas.graph, output, (300.0, 0.0))
            .expect("sink");

        canvas.graph.link(looped, 0, sink, 0);
        canvas.play();

        let errors: Vec<String> = canvas
            .engine
            .messages()
            .filter(|(_, error)| *error)
            .map(|(text, _)| text.to_owned())
            .collect();

        assert!(
            errors.iter().any(|error| error.contains("deep")),
            "{errors:?}"
        );
    }

    #[test]
    fn a_selection_is_saved_as_a_node_file() {
        let mut canvas = CVanvas::new();
        let input = canvas
            .registry
            .id_of(crate::composite::INPUT)
            .expect("Group Input script");
        let add = canvas.registry.id_of("Add").expect("Add script");
        let output = canvas
            .registry
            .id_of(crate::composite::OUTPUT)
            .expect("Group Output script");

        let input = canvas
            .registry
            .instantiate(&mut canvas.graph, input, (-300.0, 0.0))
            .expect("input");
        let add = canvas
            .registry
            .instantiate(&mut canvas.graph, add, (0.0, 0.0))
            .expect("add");
        let output = canvas
            .registry
            .instantiate(&mut canvas.graph, output, (300.0, 0.0))
            .expect("output");

        canvas.graph.link(input, 0, add, 0);
        canvas.graph.link(add, 0, output, 0);
        canvas.engine.set_field(input, "name", "seed");
        canvas.engine.set_field(input, "type", "number");
        canvas.engine.set_field(output, "name", "result");
        canvas.engine.set_field(output, "type", "number");

        canvas.state.select_only(input);
        canvas.state.selection.push(add);
        canvas.state.selection.push(output);

        let path = std::path::PathBuf::from(".build")
            .join("canvas-tests")
            .join("saved.node");
        let _ = std::fs::remove_file(&path);
        canvas.save_selection(&path);

        let composite = crate::composite::load(&path).expect("saved node");

        assert_eq!(composite.name, "saved");
        assert_eq!(composite.inputs, vec![Port::typed("seed", "number")]);
        assert_eq!(composite.outputs, vec![Port::typed("result", "number")]);
        assert_eq!(composite.links.len(), 2);

        let messages: Vec<String> = canvas
            .engine
            .messages()
            .map(|(text, _)| text.to_owned())
            .collect();

        assert!(
            messages.iter().any(|text| text.contains("nodes folder")),
            "{messages:?}"
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_shipped_example_group_is_loaded_from_the_nodes_folder() {
        let canvas = CVanvas::new();
        let kind = canvas
            .registry
            .id_of("Number Range")
            .expect("nodes/group/number_range.node");
        let spec = canvas.registry.kind(kind).expect("kind by id");

        assert_eq!(spec.category, "Group");
        assert_eq!(
            spec.inputs,
            vec![
                Port::typed("value", "number"),
                Port::typed("low", "number"),
                Port::typed("high", "number")
            ]
        );
        assert_eq!(spec.outputs, vec![Port::typed("result", "number")]);
        assert!(spec.composite.is_some());
        assert!(spec.help.contains("Clamp"), "{}", spec.help);
    }

    #[test]
    fn node_ui_is_rebuilt_only_when_something_changed() {        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let append = canvas
            .registry
            .id_of("Array Append")
            .expect("Array Append script");
        let append = canvas
            .registry
            .instantiate(&mut canvas.graph, append, (0.0, 0.0))
            .expect("append node");

        let output = canvas
            .registry
            .id_of("Output")
            .expect("Output script");
        let output = canvas
            .registry
            .instantiate(&mut canvas.graph, output, (240.0, 0.0))
            .expect("output node");

        canvas.graph.link(append, 0, output, 0);
        canvas.play();

        frame(&mut canvas, &ctx, Vec::new());
        let first = canvas.engine.elements(output).to_vec();
        let append_before = canvas.engine.elements(append).to_vec();
        let calls = canvas.engine.ui_calls();
        assert!(!first.is_empty());

        std::thread::sleep(Duration::from_millis(150));
        frame(&mut canvas, &ctx, Vec::new());
        assert_eq!(first, canvas.engine.elements(output).to_vec());
        assert_eq!(append_before, canvas.engine.elements(append).to_vec());
        assert_eq!(calls, canvas.engine.ui_calls());

        canvas.engine.set_field(append, "value", "7".to_owned());

        std::thread::sleep(Duration::from_millis(150));
        frame(&mut canvas, &ctx, Vec::new());
        assert!(calls < canvas.engine.ui_calls());
        assert!(canvas
            .engine
            .elements(append)
            .iter()
            .any(|element| matches!(element, Element::TextInput { value, .. } if value == "7")));
    }

    #[test]
    fn a_play_starts_the_values_from_scratch_and_a_stop_keeps_them() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let counter = canvas.registry.id_of("Counter").expect("Counter script");
        let counter = canvas
            .registry
            .instantiate(&mut canvas.graph, counter, (0.0, 0.0))
            .expect("counter node");

        canvas.play();
        assert_eq!(canvas.engine.lines(counter)[0].1, Value::Number(1.0));

        std::thread::sleep(std::time::Duration::from_millis(150));
        frame(&mut canvas, &ctx, Vec::new());
        assert_eq!(canvas.engine.lines(counter)[0].1, Value::Number(1.0));

        canvas.stop();
        frame(&mut canvas, &ctx, Vec::new());
        assert_eq!(canvas.engine.lines(counter)[0].1, Value::Number(1.0));

        canvas.play();
        assert_eq!(canvas.engine.lines(counter)[0].1, Value::Number(1.0));
    }

    #[test]
    fn a_run_started_by_hand_walks_the_graph_over_frames_and_ends() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let order = canvas.engine.begin_run(&canvas.graph);

        assert!(order.len() >= 3);

        canvas.state.run = Some(Run::new(order));
        assert!(canvas.state.is_running());

        frame(&mut canvas, &ctx, Vec::new());

        assert!(!canvas.state.is_running());

        for title in ["Source", "Add"] {
            let id = canvas
                .graph
                .nodes
                .iter()
                .find(|node| node.title == title)
                .expect(title)
                .id;

            assert!(!canvas.engine.lines(id).is_empty(), "{title}");
        }
    }

    #[test]
    fn a_node_with_ui_elements_grows_and_loads_its_image() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let preview = canvas.registry.id_of("Preview").expect("Preview script");
        let preview = canvas
            .registry
            .instantiate(&mut canvas.graph, preview, (0.0, 0.0))
            .expect("preview node");

        let before = canvas.graph.node(preview).expect("node").height();
        canvas.play();

        for _ in 0..400 {
            frame(&mut canvas, &ctx, Vec::new());

            if canvas.textures.loaded("assets/logo.png") {
                break;
            }

            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        let output = frame(&mut canvas, &ctx, Vec::new());

        assert!(!canvas.engine.elements(preview).is_empty());
        assert!(canvas.graph.node(preview).expect("node").height() > before);
        assert_eq!(
            canvas.textures.get("assets/logo.png").expect("texture").1,
            [128, 128]
        );
        assert!(output.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default()
        )));
    }

    #[test]
    fn a_text_input_node_produces_an_editable_field() {
        let mut canvas = CVanvas::new();

        let kind = canvas
            .registry
            .id_of("Text Input")
            .expect("Text Input script");
        let node = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("text input node");

        canvas.play();
        let transform = CanvasTransform::new(screen(), 1.0, egui::Vec2::ZERO);
        let fields = canvas.field_placements(&transform);

        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].node, node);
        assert_eq!(fields[0].key, "text");
        assert!(fields[0].mode.is_none());
        assert!(fields[0].rect.width() > 0.0 && fields[0].rect.height() > 0.0);

        canvas.engine.set_field(node, "text", "abc");
        canvas.play();
        assert_eq!(
            canvas.engine.lines(node)[0].1,
            Value::Text("abc".to_owned())
        );
    }

    #[test]
    fn typing_into_a_field_keeps_the_text() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let kind = canvas.registry.id_of("Text Input").expect("Text Input script");
        let node = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("text input node");

        canvas.play();
        frame(&mut canvas, &ctx, Vec::new());

        let transform = CanvasTransform::new(canvas.state.rect, canvas.state.zoom, canvas.state.offset);
        let field = canvas.field_placements(&transform)[0].rect.center();

        click(&mut canvas, &ctx, field, egui::PointerButton::Primary);

        for letter in ["h", "i"] {
            frame(&mut canvas, &ctx, vec![egui::Event::Text(letter.to_owned())]);
        }

        assert_eq!(canvas.engine.field(node, "text"), Some("hi"));
    }

    #[test]
    fn a_port_wins_over_the_resize_handle_under_it() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let kind = canvas.registry.id_of("Read File").expect("Read File script");
        let node = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("read file node");

        frame(&mut canvas, &ctx, Vec::new());
        let transform = CanvasTransform::new(canvas.state.rect, canvas.state.zoom, canvas.state.offset);
        let (px, py) = canvas
            .graph
            .node(node)
            .expect("node")
            .port_position(PortKind::Input, 0);
        let point = transform.to_screen(px, py);

        frame(&mut canvas, &ctx, vec![egui::Event::PointerMoved(point)]);

        assert_eq!(canvas.state.hovered_port.map(|port| port.node), Some(node));
        assert!(canvas.state.hovered_handle.is_none());

        frame(
            &mut canvas,
            &ctx,
            vec![
                egui::Event::PointerMoved(point),
                button(point, egui::PointerButton::Primary, true),
            ],
        );

        assert!(matches!(canvas.state.drag, state::DragMode::NewLink { .. }));
    }

    #[test]
    fn a_saved_project_brings_the_typed_text_back() {
        let mut canvas = CVanvas::new();

        let kind = canvas.registry.id_of("Text Input").expect("Text Input script");
        let node = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("text input node");
        canvas.engine.set_field(node, "text", "hello | world");

        let path = std::env::temp_dir().join(format!("nodera-fields-{}.nodera", std::process::id()));
        canvas.save_project(&path).expect("save");

        canvas.close();
        assert_eq!(canvas.engine.field(node, "text"), None);

        canvas.load_project(&path).expect("load");
        assert_eq!(canvas.engine.field(node, "text"), Some("hello | world"));

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn raw_bytes_from_a_file_reach_the_image_node() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let reader_kind = canvas.registry.id_of("Read Bytes").expect("Read Bytes script");
        let viewer_kind = canvas.registry.id_of("View Image").expect("View Image script");
        let reader = canvas
            .registry
            .instantiate(&mut canvas.graph, reader_kind, (0.0, 0.0))
            .expect("read bytes node");
        let viewer = canvas
            .registry
            .instantiate(&mut canvas.graph, viewer_kind, (240.0, 0.0))
            .expect("view image node");

        canvas.graph.link(reader, 0, viewer, 0);
        canvas
            .engine
            .set_field(reader, "path", "nodes/assets/logo.png");
        canvas.play();
        frame(&mut canvas, &ctx, Vec::new());

        let data = canvas
            .engine
            .elements(viewer)
            .iter()
            .find_map(|element| match element {
                Element::Image {
                    source: ImageSource::Bytes(data),
                    ..
                } => Some(Arc::clone(data)),
                _ => None,
            })
            .expect("image bytes");

        assert!(data.starts_with(&[0x89, b'P', b'N', b'G']), "{:?}", &data[..4]);
        assert_eq!(image_size(&mut canvas, &ctx, &data), Some([128, 128]));
    }

    #[test]
    fn numbers_grow_a_row_while_the_last_one_is_filled() {
        let mut canvas = CVanvas::new();
        let kind = canvas.registry.id_of("Numbers").expect("Numbers script");
        let node = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("numbers node");

        canvas.engine.set_field(node, "value1", "7");
        canvas.engine.refresh_ui(&canvas.graph, &canvas.registry, true);

        let keys: Vec<&str> = canvas
            .engine
            .elements(node)
            .iter()
            .filter_map(|element| match element {
                Element::NumberInput { key, .. } => Some(key.as_str()),
                _ => None,
            })
            .collect();

        assert_eq!(keys, vec!["value1", "value2"]);
    }

    #[test]
    fn numbers_report_their_values_and_skip_the_empty_rows() {
        let mut canvas = CVanvas::new();
        let kind = canvas.registry.id_of("Numbers").expect("Numbers script");
        let node = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("numbers node");

        canvas.play();

        let empty = canvas.engine.lines(node);
        assert_eq!(empty[0].1, Value::Text(String::new()));
        assert_eq!(empty[1].1, Value::Number(0.0));
        assert_eq!(empty[2].1, Value::Nil);
        assert_eq!(empty[3].1, Value::Bool(false));

        canvas.engine.set_field(node, "value1", "7");
        canvas.engine.set_field(node, "value2", "oops");
        canvas.engine.set_field(node, "value3", "3.5");
        canvas.play();

        let lines = canvas.engine.lines(node);
        assert_eq!(lines[0].1, Value::Text("7, 3.5".to_owned()));
        assert_eq!(lines[1].1, Value::Number(2.0));
        assert_eq!(lines[3].1, Value::Bool(false));

        match &lines[2].1 {
            Value::Bytes(data) => assert_eq!(data.as_slice(), &[7, 3]),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_byte_range_slices_the_incoming_bytes() {
        let mut canvas = CVanvas::new();
        let reader_kind = canvas.registry.id_of("Read Bytes").expect("Read Bytes script");
        let range_kind = canvas.registry.id_of("Byte Range").expect("Byte Range script");
        let reader = canvas
            .registry
            .instantiate(&mut canvas.graph, reader_kind, (0.0, 0.0))
            .expect("read bytes node");
        let range = canvas
            .registry
            .instantiate(&mut canvas.graph, range_kind, (300.0, 0.0))
            .expect("byte range node");

        canvas.graph.link(reader, 0, range, 0);
        canvas.engine.set_field(reader, "path", "nodes/assets/logo.png");
        canvas.engine.set_field(range, "offset", "0");
        canvas.engine.set_field(range, "length", "8");
        canvas.play();

        let lines = canvas.engine.lines(range);
        assert_eq!(lines[1].1, Value::Number(8.0));
        assert_eq!(lines[2].1, Value::Bool(true));

        match &lines[0].1 {
            Value::Bytes(data) => assert_eq!(data.as_slice(), b"\x89PNG\r\n\x1a\n"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn bytes_to_text_decodes_with_the_chosen_format() {
        let mut canvas = CVanvas::new();
        let reader_kind = canvas.registry.id_of("Read Bytes").expect("Read Bytes script");
        let decoder_kind = canvas
            .registry
            .id_of("Bytes to Text")
            .expect("Bytes to Text script");
        let reader = canvas
            .registry
            .instantiate(&mut canvas.graph, reader_kind, (0.0, 0.0))
            .expect("read bytes node");
        let decoder = canvas
            .registry
            .instantiate(&mut canvas.graph, decoder_kind, (300.0, 0.0))
            .expect("bytes to text node");

        canvas.graph.link(reader, 0, decoder, 0);
        canvas.engine.set_field(reader, "path", "nodes/assets/logo.png");
        canvas.engine.set_field(decoder, "format", "Latin-1");
        canvas.play();

        let lines = canvas.engine.lines(decoder);
        assert_eq!(lines[1].1, Value::Bool(true));

        match &lines[0].1 {
            Value::Text(text) => assert!(text.starts_with("\u{89}PNG\r\n\u{1a}\n"), "{text:?}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn text_nodes_read_and_transform_their_fields() {
        let mut canvas = CVanvas::new();

        let place = |canvas: &mut CVanvas, name: &str, x: f64| {
            let kind = canvas.registry.id_of(name).expect(name);
            canvas
                .registry
                .instantiate(&mut canvas.graph, kind, (x, 0.0))
                .expect(name)
        };

        let slice = place(&mut canvas, "Text Slice", 0.0);
        canvas.engine.set_field(slice, "text", "привет мир");
        canvas.engine.set_field(slice, "offset", "1");
        canvas.engine.set_field(slice, "length", "6");

        let find = place(&mut canvas, "Text Find", 300.0);
        canvas.engine.set_field(find, "text", "hello world");
        canvas.engine.set_field(find, "needle", "world");

        let replace = place(&mut canvas, "Text Replace", 600.0);
        canvas.engine.set_field(replace, "text", "a-b-c");
        canvas.engine.set_field(replace, "pattern", "-");
        canvas.engine.set_field(replace, "replacement", "+");

        let length = place(&mut canvas, "Text Length", 900.0);
        canvas.engine.set_field(length, "text", "привет");

        let case = place(&mut canvas, "Text Case", 1200.0);
        canvas.engine.set_field(case, "text", "hi");
        canvas.engine.set_field(case, "mode", "upper");

        let join = place(&mut canvas, "Text Join", 1500.0);
        canvas.engine.set_field(join, "a", "foo");
        canvas.engine.set_field(join, "b", "bar");
        canvas.engine.set_field(join, "separator", "-");

        let number = place(&mut canvas, "Text to Number", 1800.0);
        canvas.engine.set_field(number, "text", "42.5");

        canvas.play();

        let errors: Vec<String> = canvas
            .engine
            .messages()
            .filter(|(_, error)| *error)
            .map(|(text, _)| text.to_owned())
            .collect();
        assert!(errors.is_empty(), "{errors:?}");

        let lines = canvas.engine.lines(slice);
        assert_eq!(lines[0].1, Value::Text("привет".to_owned()));
        assert_eq!(lines[1].1, Value::Number(6.0));
        assert_eq!(lines[2].1, Value::Bool(true));

        let lines = canvas.engine.lines(find);
        assert_eq!(lines[0].1, Value::Number(6.0));
        assert_eq!(lines[1].1, Value::Bool(true));

        let lines = canvas.engine.lines(replace);
        assert_eq!(lines[0].1, Value::Text("a+b+c".to_owned()));
        assert_eq!(lines[1].1, Value::Bool(true));

        let lines = canvas.engine.lines(length);
        assert_eq!(lines[0].1, Value::Number(6.0));
        assert_eq!(lines[1].1, Value::Number(12.0));
        assert_eq!(lines[2].1, Value::Bool(true));

        let lines = canvas.engine.lines(case);
        assert_eq!(lines[0].1, Value::Text("HI".to_owned()));
        assert_eq!(lines[1].1, Value::Bool(true));

        let lines = canvas.engine.lines(join);
        assert_eq!(lines[0].1, Value::Text("foo-bar".to_owned()));
        assert_eq!(lines[1].1, Value::Bool(true));

        let lines = canvas.engine.lines(number);
        assert_eq!(lines[0].1, Value::Number(42.5));
        assert_eq!(lines[1].1, Value::Bool(true));
    }

    #[test]
    fn byte_nodes_join_xor_and_checksum_the_bytes() {
        let mut canvas = CVanvas::new();

        let from = canvas
            .registry
            .id_of("Text to Bytes")
            .expect("Text to Bytes script");
        let first = canvas
            .registry
            .instantiate(&mut canvas.graph, from, (0.0, 0.0))
            .expect("first text to bytes node");
        let second = canvas
            .registry
            .instantiate(&mut canvas.graph, from, (200.0, 0.0))
            .expect("second text to bytes node");
        canvas.engine.set_field(first, "text", "A");
        canvas.engine.set_field(second, "text", "B");

        let join_kind = canvas
            .registry
            .id_of("Join Bytes")
            .expect("Join Bytes script");
        let xor_kind = canvas.registry.id_of("XOR Bytes").expect("XOR Bytes script");
        let checksum_kind = canvas
            .registry
            .id_of("Checksum")
            .expect("Checksum script");
        let find_kind = canvas
            .registry
            .id_of("Find Bytes")
            .expect("Find Bytes script");

        let join = canvas
            .registry
            .instantiate(&mut canvas.graph, join_kind, (400.0, 0.0))
            .expect("join node");
        let xor = canvas
            .registry
            .instantiate(&mut canvas.graph, xor_kind, (600.0, 0.0))
            .expect("xor node");
        let checksum = canvas
            .registry
            .instantiate(&mut canvas.graph, checksum_kind, (800.0, 0.0))
            .expect("checksum node");
        let find = canvas
            .registry
            .instantiate(&mut canvas.graph, find_kind, (1000.0, 0.0))
            .expect("find node");

        canvas.graph.link(first, 0, join, 0);
        canvas.graph.link(second, 0, join, 1);
        canvas.graph.link(join, 0, xor, 0);
        canvas.graph.link(join, 0, find, 0);
        canvas.graph.link(xor, 0, checksum, 0);
        canvas.engine.set_field(xor, "key", "255");
        canvas.engine.set_field(find, "pattern", "B");

        canvas.play();

        let lines = canvas.engine.lines(join);
        match &lines[0].1 {
            Value::Bytes(data) => assert_eq!(data.as_slice(), &[65, 66]),
            other => panic!("{other:?}"),
        }
        assert_eq!(lines[1].1, Value::Number(2.0));
        assert_eq!(lines[2].1, Value::Bool(true));

        let lines = canvas.engine.lines(xor);
        match &lines[0].1 {
            Value::Bytes(data) => assert_eq!(data.as_slice(), &[190, 189]),
            other => panic!("{other:?}"),
        }
        assert_eq!(lines[1].1, Value::Number(2.0));
        assert_eq!(lines[2].1, Value::Bool(true));

        let lines = canvas.engine.lines(checksum);
        assert_eq!(lines[0].1, Value::Number(379.0));
        assert_eq!(lines[1].1, Value::Number(2.0));
        assert_eq!(lines[2].1, Value::Bool(true));

        let lines = canvas.engine.lines(find);
        assert_eq!(lines[0].1, Value::Number(1.0));
        assert_eq!(lines[1].1, Value::Bool(true));
    }

    #[test]
    fn selection_cuts_and_pastes_nodes_inside_the_canvas() {
        let mut canvas = CVanvas::new();

        canvas.select_all();
        assert_eq!(canvas.state.selection.len(), 3);

        canvas.copy_selection();
        assert!(canvas.state.clipboard.contains("|Source|"));
        assert!(!canvas.state.clipboard.contains("nodera|1X"));

        canvas.cut_selection();
        assert!(canvas.graph.nodes.is_empty());
        assert!(canvas.graph.links.is_empty());
        assert!(canvas.history.can_undo());

        canvas.paste_clipboard();
        assert_eq!(canvas.graph.nodes.len(), 3);
        assert_eq!(canvas.graph.links.len(), 2);
        assert_eq!(canvas.state.selection.len(), 3);
        assert!(canvas
            .graph
            .nodes
            .iter()
            .all(|node| node.position.0.is_finite() && node.position.1.is_finite()));

        canvas.paste_clipboard();
        assert_eq!(canvas.graph.nodes.len(), 6);
        assert_eq!(canvas.graph.links.len(), 4);

        canvas.state.clipboard.clear();
        canvas.paste_clipboard();
        assert_eq!(canvas.graph.nodes.len(), 6);
        assert!(canvas.engine.messages().any(|(text, _)| text.contains("clipboard")));
    }

    #[test]
    fn a_paste_carries_the_links_and_the_typed_text() {
        let mut canvas = CVanvas::new();
        let source = canvas
            .graph
            .nodes
            .iter()
            .find(|node| node.title == "Source")
            .expect("source")
            .id;

        canvas.engine.set_field(source, "text", "kept".to_owned());
        canvas.select_all();
        canvas.copy_selection();
        canvas.paste_clipboard();

        assert_eq!(canvas.graph.nodes.len(), 6);
        assert_eq!(canvas.graph.links.len(), 4);

        let pasted = canvas.state.selection.clone();
        assert_eq!(pasted.len(), 3);
        assert!(!pasted.contains(&source));
        assert!(pasted
            .iter()
            .any(|id| canvas.engine.field(*id, "text") == Some("kept")));
        assert!(canvas
            .graph
            .links
            .iter()
            .any(|link| pasted.contains(&link.from.node) && pasted.contains(&link.to.node)));
    }

    #[test]
    fn a_second_paste_lands_beside_the_first_one() {
        let mut canvas = CVanvas::new();
        canvas.select_all();
        canvas.copy_selection();

        canvas.paste_clipboard();
        let first = corner(&canvas);

        canvas.paste_clipboard();
        let second = corner(&canvas);

        assert!(second.0 > first.0);
        assert!(second.1 > first.1);
        assert_eq!(canvas.graph.nodes.len(), 9);
    }

    fn corner(canvas: &CVanvas) -> (f64, f64) {
        canvas
            .state
            .selection
            .iter()
            .filter_map(|id| canvas.graph.node(*id))
            .map(|node| node.position)
            .fold((f64::INFINITY, f64::INFINITY), |acc, position| {
                (acc.0.min(position.0), acc.1.min(position.1))
            })
    }

    #[test]
    fn a_number_node_takes_only_numeric_text() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let kind = canvas.registry.id_of("Number").expect("Number script");
        let node = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("number node");

        canvas.play();
        frame(&mut canvas, &ctx, Vec::new());

        let transform =
            CanvasTransform::new(canvas.state.rect, canvas.state.zoom, canvas.state.offset);
        let field = canvas.field_placements(&transform)[0].rect.center();

        click(&mut canvas, &ctx, field, egui::PointerButton::Primary);

        for letter in ["1", "2", "x", ".", "5"] {
            frame(&mut canvas, &ctx, vec![egui::Event::Text(letter.to_owned())]);
        }

        assert_eq!(canvas.engine.field(node, "value"), Some("12.5"));

        canvas.play();
        frame(&mut canvas, &ctx, Vec::new());

        let lines = canvas.engine.lines(node);
        assert_eq!(lines[0].1, Value::Number(12.5));
        assert_eq!(lines[1].1, Value::Text("12.5".to_owned()));
        assert_eq!(lines[2].1, Value::Bool(true));

        canvas.engine.set_field(node, "value", "-".to_owned());
        canvas.play();
        frame(&mut canvas, &ctx, Vec::new());

        let lines = canvas.engine.lines(node);
        assert_eq!(lines[0].1, Value::Number(0.0));
        assert_eq!(lines[2].1, Value::Bool(false));
    }

    #[test]
    fn array_nodes_build_sort_and_slice_lists() {
        let mut canvas = CVanvas::new();

        let place = |canvas: &mut CVanvas, name: &str, x: f64| {
            let kind = canvas.registry.id_of(name).expect(name);
            canvas
                .registry
                .instantiate(&mut canvas.graph, kind, (x, 0.0))
                .expect(name)
        };

        let create = place(&mut canvas, "Create List", 0.0);
        canvas.engine.set_field(create, "a", "9");
        canvas.engine.set_field(create, "items", "3, 1, 2");
        canvas.engine.set_field(create, "separator", ",");

        let length = place(&mut canvas, "Array Length", 300.0);
        let get = place(&mut canvas, "Array Get", 600.0);
        let slice = place(&mut canvas, "Array Slice", 900.0);
        let join = place(&mut canvas, "Array Join", 1200.0);
        let sort = place(&mut canvas, "Array Sort", 1500.0);
        let find = place(&mut canvas, "Array Find", 1800.0);
        let append = place(&mut canvas, "Array Append", 2100.0);
        let split = place(&mut canvas, "Split Text", 2400.0);

        for target in [length, get, slice, join, sort, find, append] {
            canvas.graph.link(create, 0, target, 0);
        }

        canvas.engine.set_field(get, "index", "2");
        canvas.engine.set_field(slice, "offset", "2");
        canvas.engine.set_field(slice, "length", "2");
        canvas.engine.set_field(join, "glue", "-");
        canvas.engine.set_field(sort, "order", "Descending");
        canvas.engine.set_field(find, "value", "2");
        canvas.engine.set_field(append, "value", "4");
        canvas.engine.set_field(split, "text", "x, y");

        canvas.play();

        let errors: Vec<String> = canvas
            .engine
            .messages()
            .filter(|(_, error)| *error)
            .map(|(text, _)| text.to_owned())
            .collect();
        assert!(errors.is_empty(), "{errors:?}");

        let lines = canvas.engine.lines(create);
        match &lines[0].1 {
            Value::List(items) => assert_eq!(items.len(), 4, "{items:?}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(lines[1].1, Value::Number(4.0));
        assert_eq!(lines[2].1, Value::Bool(true));

        let lines = canvas.engine.lines(length);
        assert_eq!(lines[0].1, Value::Number(4.0));
        assert_eq!(lines[1].1, Value::Bool(true));

        let lines = canvas.engine.lines(get);
        assert_eq!(lines[0].1, Value::Number(3.0));
        assert_eq!(lines[1].1, Value::Bool(true));

        let lines = canvas.engine.lines(slice);
        match &lines[0].1 {
            Value::List(items) => {
                assert_eq!(items.len(), 2, "{items:?}");
                assert_eq!(items[0], Value::Number(3.0));
                assert_eq!(items[1], Value::Number(1.0));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(lines[1].1, Value::Number(2.0));

        let lines = canvas.engine.lines(join);
        assert_eq!(lines[0].1, Value::Text("9-3-1-2".to_owned()));
        assert_eq!(lines[1].1, Value::Bool(true));

        let lines = canvas.engine.lines(sort);
        match &lines[0].1 {
            Value::List(items) => {
                assert_eq!(items.len(), 4, "{items:?}");
                assert_eq!(items[0], Value::Number(9.0));
                assert_eq!(items[3], Value::Number(1.0));
            }
            other => panic!("{other:?}"),
        }

        let lines = canvas.engine.lines(find);
        assert_eq!(lines[0].1, Value::Number(4.0));
        assert_eq!(lines[1].1, Value::Bool(true));

        let lines = canvas.engine.lines(append);
        match &lines[0].1 {
            Value::List(items) => assert_eq!(items.len(), 5, "{items:?}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(lines[1].1, Value::Number(5.0));

        let lines = canvas.engine.lines(split);
        match &lines[0].1 {
            Value::List(items) => {
                assert_eq!(items.len(), 2, "{items:?}");
                assert_eq!(items[0], Value::Text("x".to_owned()));
                assert_eq!(items[1], Value::Text("y".to_owned()));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(lines[1].1, Value::Number(2.0));
        assert_eq!(lines[2].1, Value::Bool(true));
    }

    #[test]
    fn regex_file_and_http_nodes_do_their_jobs() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let place = |canvas: &mut CVanvas, name: &str, x: f64| {
            let kind = canvas.registry.id_of(name).expect(name);
            canvas
                .registry
                .instantiate(&mut canvas.graph, kind, (x, 0.0))
                .expect(name)
        };

        let matched = place(&mut canvas, "Regex Match", 0.0);
        canvas.engine.set_field(matched, "text", "order 42 ships");
        canvas.engine.set_field(matched, "pattern", r"\d+");

        let all = place(&mut canvas, "Regex Find All", 300.0);
        canvas.engine.set_field(all, "text", "one two 3 three");
        canvas.engine.set_field(all, "pattern", "[a-z]+");

        let replaced = place(&mut canvas, "Regex Replace", 600.0);
        canvas.engine.set_field(replaced, "text", "a-b-c");
        canvas.engine.set_field(replaced, "pattern", "-");
        canvas.engine.set_field(replaced, "replacement", "+");

        let split = place(&mut canvas, "Regex Split", 900.0);
        canvas.engine.set_field(split, "text", "a  b c");
        canvas.engine.set_field(split, "pattern", r"\s+");

        let broken = place(&mut canvas, "Regex Match", 1200.0);
        canvas.engine.set_field(broken, "text", "text");
        canvas.engine.set_field(broken, "pattern", "[");

        let listing = place(&mut canvas, "List Dir", 1500.0);
        canvas.engine.set_field(listing, "path", "nodes");

        let found = place(&mut canvas, "Search Files", 1800.0);
        canvas.engine.set_field(found, "root", "nodes");
        canvas.engine.set_field(found, "pattern", ".luau");

        let made = place(&mut canvas, "Make Dir", 2100.0);
        let removed = place(&mut canvas, "Delete Dir", 2400.0);
        let created = std::env::temp_dir().join(format!("nodera-nodes-made-{}", std::process::id()));
        let doomed = std::env::temp_dir().join(format!("nodera-nodes-doomed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&created);
        let _ = std::fs::remove_dir_all(&doomed);
        std::fs::create_dir_all(&doomed).expect("doomed");
        canvas.engine.set_field(made, "path", created.to_string_lossy().into_owned());
        canvas.engine.set_field(removed, "path", doomed.to_string_lossy().into_owned());

        let request = place(&mut canvas, "HTTP GET", 2700.0);
        canvas.engine.set_field(request, "url", "http://127.0.0.1:1/");
        canvas.engine.set_field(request, "timeout", "500");

        let send = place(&mut canvas, "HTTP POST", 3000.0);
        canvas.engine.set_field(send, "url", "http://127.0.0.1:1/");
        canvas.engine.set_field(send, "body", "{}");
        canvas.engine.set_field(send, "timeout", "500");

        canvas.play();

        while canvas.state.is_running() {
            frame(&mut canvas, &ctx, Vec::new());
        }

        let errors: Vec<String> = canvas
            .engine
            .messages()
            .filter(|(_, error)| *error)
            .map(|(text, _)| text.to_owned())
            .collect();
        assert!(errors.is_empty(), "{errors:?}");

        let lines = canvas.engine.lines(matched);
        assert_eq!(lines[0].1, Value::Text("42".to_owned()));
        assert_eq!(lines[1].1, Value::Number(7.0));
        assert_eq!(lines[2].1, Value::Bool(true));

        let lines = canvas.engine.lines(broken);
        assert_eq!(lines[2].1, Value::Bool(false));

        let lines = canvas.engine.lines(all);
        match &lines[0].1 {
            Value::List(items) => assert_eq!(items.len(), 3, "{items:?}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(lines[1].1, Value::Number(3.0));

        let lines = canvas.engine.lines(replaced);
        assert_eq!(lines[0].1, Value::Text("a+b+c".to_owned()));
        assert_eq!(lines[1].1, Value::Number(2.0));

        let lines = canvas.engine.lines(split);
        match &lines[0].1 {
            Value::List(items) => assert_eq!(items.len(), 3, "{items:?}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(lines[1].1, Value::Number(3.0));

        let lines = canvas.engine.lines(listing);
        match &lines[1].1 {
            Value::Number(count) => assert!(*count >= 7.0, "{count}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(lines[2].1, Value::Bool(true));

        let lines = canvas.engine.lines(found);
        match &lines[0].1 {
            Value::List(items) => assert!(items.len() >= 40, "{}", items.len()),
            other => panic!("{other:?}"),
        }
        assert_eq!(lines[2].1, Value::Bool(true));

        let lines = canvas.engine.lines(made);
        assert_eq!(lines[0].1, Value::Bool(true));
        assert!(created.is_dir());

        let lines = canvas.engine.lines(removed);
        assert_eq!(lines[0].1, Value::Bool(true));
        assert!(!doomed.exists());

        let lines = canvas.engine.lines(request);
        assert_eq!(lines[0].1, Value::Number(0.0));
        assert_eq!(lines[2].1, Value::Bool(false));
        match &lines[3].1 {
            Value::Text(text) => assert!(!text.is_empty(), "{text}"),
            other => panic!("{other:?}"),
        }

        let lines = canvas.engine.lines(send);
        assert_eq!(lines[0].1, Value::Number(0.0));
        assert_eq!(lines[2].1, Value::Bool(false));

        let _ = std::fs::remove_dir_all(&created);
    }

    #[test]
    fn a_select_field_carries_its_options() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let kind = canvas
            .registry
            .id_of("Bytes to Text")
            .expect("Bytes to Text script");
        let node = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("bytes to text node");

        frame(&mut canvas, &ctx, Vec::new());

        let transform = CanvasTransform::new(screen(), 1.0, egui::Vec2::ZERO);
        let field = canvas
            .field_placements(&transform)
            .into_iter()
            .find(|field| field.key == "format")
            .expect("format field");

        assert_eq!(field.node, node);
        assert_eq!(field.default, "Auto (BOM)");
        assert!(field.options.iter().any(|option| option == "UTF-8"));
        assert_eq!(field.mode, None);
    }

    #[test]
    fn clicking_a_select_opens_the_option_list() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let kind = canvas
            .registry
            .id_of("Bytes to Text")
            .expect("Bytes to Text script");
        canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("bytes to text node");

        frame(&mut canvas, &ctx, Vec::new());

        let transform = CanvasTransform::new(screen(), 1.0, egui::Vec2::ZERO);
        let point = canvas
            .field_placements(&transform)
            .into_iter()
            .find(|field| field.key == "format")
            .expect("format field")
            .rect
            .center();

        frame(&mut canvas, &ctx, vec![egui::Event::PointerMoved(point)]);
        frame(
            &mut canvas,
            &ctx,
            vec![
                egui::Event::PointerMoved(point),
                button(point, egui::PointerButton::Primary, true),
            ],
        );
        frame(
            &mut canvas,
            &ctx,
            vec![
                egui::Event::PointerMoved(point),
                button(point, egui::PointerButton::Primary, false),
            ],
        );

        let output = frame(&mut canvas, &ctx, Vec::new());
        let labels: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect();

        assert!(
            labels.iter().any(|label| label == "CP866"),
            "{labels:?}"
        );

        let option = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.job.text == "CP866" => {
                    Some(egui::Rect::from_min_size(text.pos, text.galley.size()).center())
                }
                _ => None,
            })
            .expect("option row");

        let node = canvas
            .graph
            .nodes
            .iter()
            .find(|node| node.title == "Bytes to Text")
            .expect("bytes to text node")
            .id;

        frame(&mut canvas, &ctx, vec![egui::Event::PointerMoved(option)]);
        frame(
            &mut canvas,
            &ctx,
            vec![
                egui::Event::PointerMoved(option),
                button(option, egui::PointerButton::Primary, true),
            ],
        );
        frame(
            &mut canvas,
            &ctx,
            vec![
                egui::Event::PointerMoved(option),
                button(option, egui::PointerButton::Primary, false),
            ],
        );

        assert_eq!(canvas.engine.field(node, "format"), Some("CP866"));
    }

    fn image_size(canvas: &mut CVanvas, ctx: &egui::Context, data: &[u8]) -> Option<[usize; 2]> {
        for _ in 0..400 {
            canvas.textures.poll(ctx);

            if let Some((_, size)) = canvas.textures.get_bytes(data) {
                return Some(size);
            }

            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        None
    }

    #[test]
    fn a_file_node_produces_a_field_with_a_browse_button() {
        let mut canvas = CVanvas::new();

        let kind = canvas.registry.id_of("Read File").expect("Read File script");
        let node = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("read file node");

        canvas.play();
        let transform = CanvasTransform::new(screen(), 1.0, egui::Vec2::ZERO);
        let fields = canvas.field_placements(&transform);

        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].node, node);
        assert_eq!(fields[0].key, "path");
        assert_eq!(fields[0].mode, Some(FileMode::Open));
    }

    #[test]
    fn a_file_field_draws_a_browse_button() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let kind = canvas.registry.id_of("Read File").expect("Read File script");
        canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("read file node");
        canvas.play();

        let found = frame(&mut canvas, &ctx, Vec::new())
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect::<Vec<String>>();

        assert!(found.iter().any(|text| text == "…"), "{found:?}");
        assert!(found.iter().any(|text| text == "path"), "{found:?}");
    }

    #[test]
    fn a_freshly_placed_node_shows_its_fields_before_the_first_run() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let kind = canvas.registry.id_of("Read File").expect("Read File script");
        let node = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("read file node");

        assert!(!canvas.state.is_running());
        assert!(canvas.engine.elements(node).is_empty());

        frame(&mut canvas, &ctx, Vec::new());

        let transform = CanvasTransform::new(screen(), 1.0, egui::Vec2::ZERO);
        let fields = canvas.field_placements(&transform);

        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].node, node);
        assert_eq!(fields[0].key, "path");
        assert_eq!(fields[0].mode, Some(FileMode::Open));
        assert!(fields[0].rect.height() > 4.0);

        let node = canvas.graph.node(node).expect("node");
        let (x, y) = node.port_position(crate::graph::PortKind::Input, 0);
        let port = transform.to_screen(x, y);

        assert!(
            fields[0].rect.min.y > port.y,
            "the field must sit under the port row"
        );
    }

    #[test]
    fn typing_into_a_field_updates_the_node_value() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let kind = canvas.registry.id_of("Numbers").expect("Numbers");
        let id = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("number input node");
        canvas.play();

        let transform = CanvasTransform::new(screen(), canvas.state.zoom, canvas.state.offset);
        let point = canvas.field_placements(&transform)[0].rect.center();

        frame(&mut canvas, &ctx, vec![egui::Event::PointerMoved(point)]);
        frame(
            &mut canvas,
            &ctx,
            vec![
                egui::Event::PointerMoved(point),
                button(point, egui::PointerButton::Primary, true),
            ],
        );
        frame(
            &mut canvas,
            &ctx,
            vec![
                egui::Event::PointerMoved(point),
                button(point, egui::PointerButton::Primary, false),
            ],
        );
        frame(&mut canvas, &ctx, vec![egui::Event::Text("42".to_owned())]);

        assert_eq!(canvas.engine.field(id, "value1"), Some("42"));
    }

    #[test]
    fn no_text_inside_a_node_overlaps_another() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        canvas.play();

        let output = frame(&mut canvas, &ctx, Vec::new());
        let transform = CanvasTransform::new(screen(), canvas.state.zoom, canvas.state.offset);

        let texts: Vec<(egui::Rect, String)> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some((
                    text.galley.rect.translate(text.pos.to_vec2()),
                    text.galley.job.text.clone(),
                )),
                _ => None,
            })
            .collect();

        assert!(texts.len() >= 3, "текстов на канвасе: {}", texts.len());

        for node in &canvas.graph.nodes {
            let (min_x, min_y, max_x, max_y) = node.bounds();
            let rect = egui::Rect::from_two_pos(
                transform.to_screen(min_x, max_y),
                transform.to_screen(max_x, min_y),
            );

            let inside: Vec<&(egui::Rect, String)> = texts
                .iter()
                .filter(|text| rect.contains(text.0.center()))
                .collect();

            assert!(inside.len() >= 2, "{}: {}", node.title, inside.len());

            for (index, first) in inside.iter().enumerate() {
                for second in &inside[index + 1..] {
                    let overlap = first.0.intersect(second.0);
                    let hits = overlap.size().x > 1.0 && overlap.size().y > 1.0;
                    assert!(
                        !hits,
                        "{}: {:?} и {:?} наезжают на {:?} ({:?} / {:?})",
                        node.title,
                        first.1,
                        second.1,
                        overlap,
                        first.0,
                        second.0
                    );
                }
            }
        }
    }

    #[test]
    fn the_help_button_sits_in_the_header_corner() {
        let canvas = CVanvas::new();
        let transform = CanvasTransform::new(screen(), canvas.state.zoom, canvas.state.offset);
        let node = canvas.graph.nodes.first().expect("node");
        let (min_x, _, max_x, max_y) = node.bounds();
        let header = transform.bounds_rect((
            min_x,
            max_y - crate::graph::Node::HEADER_HEIGHT,
            max_x,
            max_y,
        ));
        let rect = draw::help_rect(node, &transform);

        assert!(header.contains_rect(rect));
        assert!(rect.center().x > header.center().x);
        assert_eq!(help_text(&canvas.registry, node.kind), "привет");
    }

    #[test]
    fn ports_print_their_type_and_every_node_shows_a_question_mark() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let output = frame(&mut canvas, &ctx, Vec::new());

        let texts: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect();

        assert!(texts.iter().any(|text| text == "(number)"), "{texts:?}");
        assert!(texts.iter().any(|text| text == "(any)"));
        assert_eq!(
            texts.iter().filter(|text| text.as_str() == "?").count(),
            canvas.graph.nodes.len()
        );
    }

    #[test]
    fn a_group_node_prints_the_parameters_it_was_grouped_with() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let kind = canvas
            .registry
            .id_of("Number Range")
            .expect("nodes/group/number_range.node");

        canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (-30.0, 0.0))
            .expect("group node");

        let output = frame(&mut canvas, &ctx, Vec::new());
        let texts: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect();

        for label in ["Number Range", "low", "high"] {
            assert!(
                texts.iter().any(|text| text == label),
                "{label} missing: {texts:?}"
            );
        }
    }

    #[test]
    fn a_box_drag_selects_every_node_it_covers() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        drag(
            &mut canvas,
            &ctx,
            egui::pos2(100.0, 100.0),
            egui::pos2(600.0, 520.0),
        );

        assert_eq!(canvas.state.selected_ids().len(), 3);
        assert!(canvas.state.drag.is_idle());
    }

    #[test]
    fn dragging_one_of_many_selected_nodes_moves_them_all() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        drag(
            &mut canvas,
            &ctx,
            egui::pos2(100.0, 100.0),
            egui::pos2(600.0, 520.0),
        );

        let before: Vec<(f64, f64)> = canvas
            .graph
            .nodes
            .iter()
            .map(|node| node.position)
            .collect();
        let source = position(&canvas, "Source");

        drag(
            &mut canvas,
            &ctx,
            egui::pos2(200.0, 230.0),
            egui::pos2(250.0, 230.0),
        );

        assert_eq!(canvas.state.selected_ids().len(), 3);

        for (node, was) in canvas.graph.nodes.iter().zip(before) {
            assert!(
                (node.position.0 - (was.0 + 50.0)).abs() < 0.5,
                "{}: {:?} вместо {:?}",
                node.title,
                node.position,
                (was.0 + 50.0, was.1)
            );
            assert!((node.position.1 - was.1).abs() < 0.5);
        }

        assert!((position(&canvas, "Source").0 - (source.0 + 50.0)).abs() < 0.5);
        assert!(canvas.history.can_undo());
    }

    #[test]
    fn a_move_is_a_single_undo_step() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let before = position(&canvas, "Source");
        let from = canvas.graph.nodes.len();

        drag(
            &mut canvas,
            &ctx,
            egui::pos2(200.0, 230.0),
            egui::pos2(280.0, 230.0),
        );

        assert_eq!(canvas.graph.nodes.len(), from);
        assert!((position(&canvas, "Source").0 - (before.0 + 80.0)).abs() < 0.5);

        canvas.undo();
        assert!((position(&canvas, "Source").0 - before.0).abs() < 0.5);

        canvas.redo();
        assert!((position(&canvas, "Source").0 - (before.0 + 80.0)).abs() < 0.5);
    }

    #[test]
    fn a_double_click_finds_the_script_of_a_node() {
        let mut canvas = CVanvas::new();
        let plain_kind = canvas.registry.id_of("Subtract").expect("Subtract builtin");
        let plain = canvas
            .registry
            .instantiate(&mut canvas.graph, plain_kind, (0.0, 300.0))
            .expect("plain node");

        let probe = |canvas: &CVanvas, title: &str| {
            let position = canvas
                .graph
                .nodes
                .iter()
                .find(|node| node.title == title)
                .unwrap_or_else(|| panic!("{title}"))
                .position;

            (position.0 + 10.0, position.1 + 40.0)
        };

        let path = input::source_path(
            &canvas.graph,
            &canvas.registry,
            probe(&canvas, "Output"),
        )
        .expect("script path");
        assert!(path.ends_with("output.luau"), "{}", path.display());
        assert!(path.is_absolute(), "{}", path.display());
        assert!(path.is_file(), "{}", path.display());

        assert!(
            input::source_path(&canvas.graph, &canvas.registry, probe(&canvas, "Subtract")).is_none()
        );
        assert!(canvas.graph.node(plain).is_some());
    }

    fn size(canvas: &CVanvas, title: &str) -> (f64, f64) {
        let node = canvas
            .graph
            .nodes
            .iter()
            .find(|node| node.title == title)
            .unwrap_or_else(|| panic!("{title}"));

        (node.width(), node.height())
    }

    #[test]
    fn dragging_the_corner_resizes_the_node_in_one_undo_step() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let before = size(&canvas, "Source");

        drag(
            &mut canvas,
            &ctx,
            egui::pos2(305.0, 255.0),
            egui::pos2(345.0, 295.0),
        );

        assert_eq!(size(&canvas, "Source"), (before.0 + 40.0, before.1 + 40.0));
        assert!(canvas.history.can_undo());

        canvas.undo();
        assert_eq!(size(&canvas, "Source"), before);
    }

    #[test]
    fn a_snapped_resize_lands_on_the_grid() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        canvas.state.snap_size = true;
        let before = size(&canvas, "Source");

        drag(
            &mut canvas,
            &ctx,
            egui::pos2(305.0, 255.0),
            egui::pos2(342.0, 292.0),
        );

        let grown = size(&canvas, "Source");

        assert!(grown.0 > before.0 && grown.1 > before.1);
        assert_eq!(grown.0 % 10.0, 0.0);
        assert_eq!(grown.1 % 10.0, 0.0);
    }

    #[test]
    fn a_snapped_move_lands_on_the_grid() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        canvas.state.snap_position = true;

        drag(
            &mut canvas,
            &ctx,
            egui::pos2(200.0, 230.0),
            egui::pos2(237.0, 230.0),
        );

        assert_eq!(position(&canvas, "Source"), (-220.0, 40.0));
    }

    #[test]
    fn a_resize_never_shrinks_a_node_below_its_content() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let before = size(&canvas, "Source");

        drag(
            &mut canvas,
            &ctx,
            egui::pos2(305.0, 255.0),
            egui::pos2(255.0, 205.0),
        );

        assert_eq!(size(&canvas, "Source"), (before.0 - 50.0, before.1));
    }

    #[test]
    fn a_right_click_opens_the_node_menu_and_a_click_closes_it() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        click(
            &mut canvas,
            &ctx,
            egui::pos2(400.0, 300.0),
            egui::PointerButton::Secondary,
        );

        assert!(canvas.state.menu_open);
        assert!(canvas.state.menu_world.is_some());
        click(
            &mut canvas,
            &ctx,
            egui::pos2(20.0, 20.0),
            egui::PointerButton::Primary,
        );

        assert!(!canvas.state.menu_open);
    }

    fn focus(canvas: &mut CVanvas, zoom: f32) {
        let (min_x, min_y, max_x, max_y) = canvas
            .graph
            .nodes
            .iter()
            .find(|node| node.title == "Add")
            .expect("Add node")
            .bounds();
        let transform = CanvasTransform::new(canvas.state.rect, canvas.state.zoom, canvas.state.offset);
        let anchor = transform.to_screen((min_x + max_x) / 2.0, (min_y + max_y) / 2.0);

        canvas.state.zoom_on_position(zoom / canvas.state.zoom, anchor);
        assert!((canvas.state.zoom - zoom).abs() < 1e-4, "{}", canvas.state.zoom);
    }

    fn text_height(canvas: &mut CVanvas, ctx: &egui::Context, label: &str) -> f32 {
        frame(canvas, ctx, Vec::new())
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.job.text == label => {
                    Some(text.galley.size().y)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("text {label}"))
    }

    #[test]
    fn text_scales_with_the_zoom_past_four_hundred_percent() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        canvas.play();
        frame(&mut canvas, &ctx, Vec::new());

        let mut measured = Vec::new();

        for zoom in [2.0, 4.0, 8.0] {
            focus(&mut canvas, zoom);
            let title = text_height(&mut canvas, &ctx, "Add");
            let label = text_height(&mut canvas, &ctx, "result");
            measured.push((title, label));
        }

        for pair in measured.windows(2) {
            let (small, big) = (pair[0], pair[1]);

            assert!((big.0 / small.0 - 2.0).abs() < 0.1, "{small:?} {big:?}");
            assert!((big.1 / small.1 - 2.0).abs() < 0.1, "{small:?} {big:?}");

            let ratio = big.1 / small.1;
            let title_ratio = big.0 / small.0;
            assert!((ratio / title_ratio - 1.0).abs() < 0.05);
        }
    }

    #[test]
    fn the_point_under_the_cursor_keeps_its_place_while_zooming() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        frame(&mut canvas, &ctx, Vec::new());

        let anchor = egui::pos2(520.0, 380.0);
        let before = CanvasTransform::new(canvas.state.rect, canvas.state.zoom, canvas.state.offset)
            .to_world(anchor);

        for _ in 0..40 {
            frame(
                &mut canvas,
                &ctx,
                vec![
                    egui::Event::PointerMoved(anchor),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, 40.0),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers: egui::Modifiers::default(),
                    },
                ],
            );
        }

        assert!(canvas.state.zoom > 2.0, "{}", canvas.state.zoom);

        let after = CanvasTransform::new(canvas.state.rect, canvas.state.zoom, canvas.state.offset)
            .to_world(anchor);

        assert!((before.0 - after.0).abs() < 0.5, "{before:?} {after:?}");
        assert!((before.1 - after.1).abs() < 0.5, "{before:?} {after:?}");
    }

    #[test]
    #[ignore = "benchmark, run with --ignored --nocapture"]
    fn zoom_frame_cost() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        for (column, name) in ["Preview", "Text Input", "Numbers", "Output", "Add"]
            .iter()
            .enumerate()
        {
            let kind = canvas.registry.id_of(name).unwrap_or_else(|| panic!("kind {name}"));

            for row in 0..8 {
                canvas.registry.instantiate(
                    &mut canvas.graph,
                    kind,
                    (-900.0 + column as f64 * 320.0, 300.0 - row as f64 * 260.0),
                );
            }
        }

        frame(&mut canvas, &ctx, Vec::new());
        let nodes = canvas.graph.nodes.len();
        let frames = 40;
        let mut worst: f64 = 0.0;
        let began = Instant::now();

        for step in 0..frames {
            canvas.state.zoom = 0.4 * 2f32.powf(3.0 * step as f32 / frames as f32);
            let mark = Instant::now();
            let mut output = frame(&mut canvas, &ctx, Vec::new());
            let _ = ctx.tessellate(std::mem::take(&mut output.shapes), 1.0);
            let spent = mark.elapsed().as_secs_f64() * 1000.0;
            worst = worst.max(spent);
        }

        let total = began.elapsed().as_secs_f64() * 1000.0;

        println!(
            "zoom_frame_cost: {nodes} nodes, {total:.1} ms total, {:.2} ms avg, {worst:.2} ms worst",
            total / frames as f64
        );

        canvas.state.zoom = 1.0;
        let settled = Instant::now();

        for _ in 0..20 {
            let mut output = frame(&mut canvas, &ctx, Vec::new());
            let _ = ctx.tessellate(std::mem::take(&mut output.shapes), 1.0);
        }

        println!(
            "settled_frame_cost: {:.2} ms avg at 100%",
            settled.elapsed().as_secs_f64() * 1000.0 / 20.0
        );
    }

    fn instantiate(canvas: &mut CVanvas, name: &str, at: (f64, f64)) -> NodeId {
        let kind = canvas.registry.id_of(name).unwrap_or_else(|| panic!("{name}"));
        canvas
            .registry
            .instantiate(&mut canvas.graph, kind, at)
            .unwrap_or_else(|| panic!("{name}"))
    }

    fn centre_of(canvas: &CVanvas, id: NodeId) -> (f64, f64) {
        let (min_x, min_y, max_x, max_y) = canvas.graph.node(id).expect("node").bounds();
        ((min_x + max_x) * 0.5, (min_y + max_y) * 0.5)
    }

    #[test]
    fn clicking_a_toggle_flips_the_value() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let flag = instantiate(&mut canvas, "Boolean", (-400.0, -300.0));

        frame(&mut canvas, &ctx, Vec::new());

        let transform = CanvasTransform::new(screen(), canvas.state.zoom, canvas.state.offset);
        let field = canvas
            .field_placements(&transform)
            .into_iter()
            .find(|field| field.node == flag)
            .expect("toggle field");

        assert!(field.toggle);

        click(
            &mut canvas,
            &ctx,
            field.rect.center(),
            egui::PointerButton::Primary,
        );
        assert_eq!(canvas.engine.field(flag, "value"), Some("true"));

        click(
            &mut canvas,
            &ctx,
            field.rect.center(),
            egui::PointerButton::Primary,
        );
        assert_eq!(canvas.engine.field(flag, "value"), Some("false"));
    }

    #[test]
    fn dropping_a_node_inside_a_zone_makes_it_a_member() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let zone = instantiate(&mut canvas, "Zone", (-400.0, -200.0));
        let node = instantiate(&mut canvas, "Add", (200.0, 100.0));

        let transform = CanvasTransform::new(screen(), canvas.state.zoom, canvas.state.offset);
        let from = transform.to_screen(centre_of(&canvas, node).0, centre_of(&canvas, node).1);
        let to = transform.to_screen(-250.0, -100.0);

        drag(&mut canvas, &ctx, from, to);

        assert_eq!(canvas.graph.node(node).unwrap().parent, Some(zone));
    }

    #[test]
    fn a_zone_keeps_its_members_through_a_round_trip() {
        let mut canvas = CVanvas::new();
        let zone = instantiate(&mut canvas, "Zone", (-400.0, -200.0));
        let node = instantiate(&mut canvas, "Add", (-300.0, -150.0));
        canvas.graph.adopt(node);

        assert_eq!(canvas.graph.node(node).unwrap().parent, Some(zone));

        let text = canvas.snapshot();
        canvas.close();
        canvas.restore(&text);

        assert!(canvas.graph.node(node).unwrap().parent == Some(zone));
        assert!(canvas.graph.node(zone).unwrap().container);
    }

    #[test]
    fn a_closed_zone_paints_the_nodes_inside_it_as_skipped() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let zone = instantiate(&mut canvas, "Zone", (-400.0, -200.0));
        let flag = instantiate(&mut canvas, "Boolean", (-400.0, 200.0));
        let node = instantiate(&mut canvas, "Add", (-300.0, -150.0));

        assert!(canvas.graph.link(flag, 0, zone, 0));
        canvas.engine.set_field(flag, "value", "false");
        canvas.graph.adopt(node);

        canvas.play();
        assert!(canvas.engine.is_skipped(node));

        let output = frame(&mut canvas, &ctx, Vec::new());
        let transform = CanvasTransform::new(screen(), canvas.state.zoom, canvas.state.offset);
        let (x, y) = centre_of(&canvas, node);
        let centre = transform.to_screen(x, y);

        let dimmed = output.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) => rect.fill == theme::SKIPPED && rect.rect.contains(centre),
            _ => false,
        });

        assert!(dimmed, "the node inside a closed zone must be dimmed");

        let zone_centre = {
            let (x, y) = centre_of(&canvas, zone);
            transform.to_screen(x, y)
        };

        assert!(output.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect)
                if rect.fill == theme::CONTAINER_OFF_FILL && rect.rect.contains(zone_centre)
        )));
        assert!(output.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Circle(circle) if circle.fill == theme::ZONE_OFF
        )));
    }

    #[test]
    fn a_compare_and_an_if_pick_the_value() {
        let mut canvas = CVanvas::new();

        let seven = instantiate(&mut canvas, "Number", (-600.0, 200.0));
        let three = instantiate(&mut canvas, "Number", (-600.0, 0.0));
        let compare = instantiate(&mut canvas, "Compare", (-350.0, 100.0));
        let yes = instantiate(&mut canvas, "Number", (-600.0, -300.0));
        let no = instantiate(&mut canvas, "Number", (-600.0, -450.0));
        let pick = instantiate(&mut canvas, "If", (-150.0, -100.0));

        canvas.engine.set_field(seven, "value", "7");
        canvas.engine.set_field(three, "value", "3");
        canvas.engine.set_field(compare, "op", ">");
        canvas.engine.set_field(yes, "value", "10");
        canvas.engine.set_field(no, "value", "20");

        assert!(canvas.graph.link(seven, 0, compare, 0));
        assert!(canvas.graph.link(three, 0, compare, 1));
        assert!(canvas.graph.link(compare, 0, pick, 0));
        assert!(canvas.graph.link(yes, 0, pick, 1));
        assert!(canvas.graph.link(no, 0, pick, 2));

        canvas.play();
        assert_eq!(canvas.engine.lines(pick)[0].1, Value::Number(10.0));

        canvas.engine.set_field(compare, "op", "<");
        canvas.play();
        assert_eq!(canvas.engine.lines(pick)[0].1, Value::Number(20.0));
    }

    #[test]
    fn a_zone_paints_its_status_marker_before_the_title() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let zone = instantiate(&mut canvas, "Zone", (-300.0, -100.0));
        canvas.play();

        let output = frame(&mut canvas, &ctx, Vec::new());
        let transform = CanvasTransform::new(screen(), canvas.state.zoom, canvas.state.offset);
        let rect = transform.bounds_rect(canvas.graph.node(zone).unwrap().bounds());
        let header = egui::Rect::from_min_max(
            rect.min,
            egui::pos2(
                rect.max.x,
                rect.min.y + transform.length(crate::graph::Node::HEADER_HEIGHT),
            ),
        );

        let marker = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Circle(circle) if header.contains(circle.center) => Some(*circle),
                _ => None,
            })
            .expect("status marker");

        let title = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if header.contains(text.pos) => Some(text.pos),
                _ => None,
            })
            .expect("title");

        assert_eq!(marker.fill, theme::ZONE_ON);
        assert!(marker.center.x + marker.radius <= title.x);
    }

    #[test]
    fn a_zone_is_painted_under_the_nodes_it_holds() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let zone = instantiate(&mut canvas, "Zone", (-400.0, -200.0));
        let node = instantiate(&mut canvas, "Add", (-300.0, -150.0));
        canvas.graph.adopt(node);
        canvas.play();

        let output = frame(&mut canvas, &ctx, Vec::new());
        let transform = CanvasTransform::new(screen(), canvas.state.zoom, canvas.state.offset);
        let fill_of = |id: NodeId, color: egui::Color32| {
            let (x, y) = centre_of(&canvas, id);
            let centre = transform.to_screen(x, y);

            output.shapes.iter().position(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) => rect.fill == color && rect.rect.contains(centre),
                _ => false,
            })
        };

        let zone_at = fill_of(zone, theme::CONTAINER_FILL).expect("zone fill");
        let node_at = fill_of(node, theme::NODE_FILL).expect("node fill");

        assert!(zone_at < node_at);
    }

    #[test]
    fn dragging_a_zone_carries_the_nodes_inside_it() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let zone = instantiate(&mut canvas, "Zone", (-400.0, -280.0));
        let node = instantiate(&mut canvas, "Add", (-300.0, -220.0));
        canvas.graph.adopt(node);

        let before = canvas.graph.node(node).unwrap().position;
        let transform = CanvasTransform::new(screen(), canvas.state.zoom, canvas.state.offset);
        let (min_x, _, max_x, max_y) = canvas.graph.node(zone).unwrap().bounds();
        let grab = max_y - crate::graph::Node::HEADER_HEIGHT * 0.5;
        let from = transform.to_screen((min_x + max_x) * 0.5, grab);
        let to = from + egui::vec2(80.0, 0.0);

        drag(&mut canvas, &ctx, from, to);

        let after = canvas.graph.node(node).unwrap().position;
        assert!((after.0 - (before.0 + 80.0)).abs() < 0.5);
        assert_eq!(canvas.graph.node(node).unwrap().parent, Some(zone));
    }

    #[test]
    fn selecting_an_area_keeps_the_nodes_inside_it_on_top() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let area = instantiate(&mut canvas, "If", (-400.0, -200.0));
        let inner = instantiate(&mut canvas, "Zone", (-320.0, -160.0));
        let node = instantiate(&mut canvas, "Add", (-290.0, -150.0));

        canvas.graph.node_mut(inner).unwrap().resize((200.0, 120.0));

        canvas.graph.adopt(inner);
        canvas.graph.adopt(node);

        assert_eq!(canvas.graph.node(inner).unwrap().parent, Some(area));
        assert_eq!(canvas.graph.node(node).unwrap().parent, Some(inner));

        let transform = CanvasTransform::new(screen(), canvas.state.zoom, canvas.state.offset);
        let (min_x, min_y, _, _) = canvas.graph.node(area).unwrap().bounds();
        let header = transform.to_screen(min_x + 120.0, min_y + 4.0);
        click(&mut canvas, &ctx, header, egui::PointerButton::Primary);

        assert!(canvas.state.is_selected(area));
        assert_eq!(canvas.graph.nodes.last().map(|node| node.id), Some(area));

        let output = frame(&mut canvas, &ctx, Vec::new());

        let body_of = |id: NodeId, fill: egui::Color32| {
            let at = transform
                .bounds_rect(canvas.graph.node(id).unwrap().bounds())
                .min;

            output.shapes.iter().position(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) => rect.fill == fill && rect.rect.min.distance(at) < 1.0,
                _ => false,
            })
        };

        let area_at = body_of(area, theme::CONTAINER_FILL).expect("area body");
        let inner_at = body_of(inner, theme::CONTAINER_FILL).expect("inner body");
        let node_at = body_of(node, theme::NODE_FILL).expect("node fill");

        assert!(area_at < inner_at, "the area covers the area inside it");
        assert!(inner_at < node_at, "the inner area covers its nodes");
    }

    #[test]
    fn a_link_inside_an_area_is_painted_above_its_body() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();
        let area = instantiate(&mut canvas, "Zone", (-400.0, -200.0));
        let from = instantiate(&mut canvas, "Add", (-360.0, -140.0));
        let to = instantiate(&mut canvas, "Multiply", (-140.0, -140.0));

        canvas.graph.adopt(from);
        canvas.graph.adopt(to);
        assert!(canvas.graph.link(from, 0, to, 0));

        let output = frame(&mut canvas, &ctx, Vec::new());
        let transform = CanvasTransform::new(screen(), canvas.state.zoom, canvas.state.offset);

        let link = canvas
            .graph
            .links
            .iter()
            .find(|link| link.from.node == from)
            .expect("link");
        let (start, end) = canvas.graph.link_endpoints(link).expect("endpoints");
        let anchor = transform.to_screen(start.0, start.1);
        let middle = transform.to_screen((start.0 + end.0) * 0.5, (start.1 + end.1) * 0.5);

        let body = output.shapes.iter().position(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) => {
                rect.fill == theme::CONTAINER_FILL && rect.rect.contains(middle)
            }
            _ => false,
        });
        let wire = output.shapes.iter().position(|clipped| match &clipped.shape {
            egui::Shape::CubicBezier(bezier) => {
                bezier.points[0].distance(anchor) < 0.5
                    && Rect::from_points(&bezier.points).contains(middle)
            }
            _ => false,
        });

        assert!(canvas.graph.node(area).unwrap().container);
        assert!(body.is_some(), "area body");
        assert!(wire.is_some(), "wire inside the area");
        assert!(body.unwrap() < wire.unwrap(), "the area body covers the wire");
    }

    #[test]
    fn an_if_area_gates_the_nodes_dropped_inside_it() {
        let mut canvas = CVanvas::new();
        let area = instantiate(&mut canvas, "If", (-600.0, -340.0));
        let flag = instantiate(&mut canvas, "Boolean", (-1000.0, -320.0));
        let node = instantiate(&mut canvas, "Add", (-560.0, -290.0));

        assert!(canvas.graph.node(area).unwrap().container);
        assert!(canvas.graph.link(flag, 0, area, 0));

        canvas.graph.adopt(node);
        assert_eq!(canvas.graph.node(node).unwrap().parent, Some(area));

        canvas.engine.set_field(flag, "value", "true");
        canvas.play();
        assert!(!canvas.engine.is_skipped(node));
        assert_eq!(canvas.engine.flag(area), Some(true));

        canvas.engine.set_field(flag, "value", "false");
        canvas.play();
        assert!(canvas.engine.is_skipped(node));
        assert_eq!(canvas.engine.flag(area), Some(false));
    }

    fn framed(
        canvas: &mut CVanvas,
        ctx: &egui::Context,
        pos: egui::Pos2,
    ) -> egui::FullOutput {
        let pass = |canvas: &mut CVanvas| {
            let input = egui::RawInput {
                screen_rect: Some(screen()),
                events: vec![egui::Event::PointerMoved(pos)],
                ..Default::default()
            };

            let mut output = ctx.run_pass(input, |ctx| {
                ctx.root_ui(|ui| {
                    egui::Panel::top("strip").show(ui, |ui| {
                        ui.allocate_space(egui::vec2(ui.available_width(), 60.0));
                    });

                    egui::CentralPanel::default().show(ui, |ui| canvas.ui(ui));
                });
            });

            output.textures_delta.clear();
            output
        };

        pass(canvas);
        pass(canvas)
    }

    #[test]
    fn the_cursor_returns_to_the_arrow_off_the_canvas() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let on_canvas = framed(&mut canvas, &ctx, screen().center());
        assert_eq!(on_canvas.platform_output.cursor_icon, egui::CursorIcon::Grab);

        let on_canvas = framed(&mut canvas, &ctx, screen().center() + egui::vec2(60.0, 40.0));
        assert_eq!(on_canvas.platform_output.cursor_icon, egui::CursorIcon::Grab);

        let off_canvas = framed(&mut canvas, &ctx, egui::pos2(screen().center().x, screen().top() + 20.0));
        assert_eq!(off_canvas.platform_output.cursor_icon, egui::CursorIcon::Default);

        let start = screen().center();
        let drag = |canvas: &mut CVanvas, at: egui::Pos2| {
            frame(
                canvas,
                &ctx,
                vec![
                    egui::Event::PointerMoved(at),
                    button(at, egui::PointerButton::Middle, true),
                ],
            )
        };

        frame(&mut canvas, &ctx, vec![egui::Event::PointerMoved(start)]);
        drag(&mut canvas, start);

        let dragging = frame(
            &mut canvas,
            &ctx,
            vec![egui::Event::PointerMoved(egui::pos2(start.x, screen().top() + 20.0))],
        );

        assert_eq!(dragging.platform_output.cursor_icon, egui::CursorIcon::Grabbing);
    }
}
