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
use crate::graph::{Graph, NodeId};
use crate::history::History;
use crate::luau::LuauEngine;
use crate::nodes::NodeRegistry;
use crate::project::Project;
use crate::ui::dialog;

const BROWSE_MIN: f32 = 9.0;
const BROWSE_MAX: f32 = 42.0;
const RUN_SLICE: Duration = Duration::from_millis(12);

#[derive(Clone)]
pub struct Field {
    pub node: NodeId,
    pub key: String,
    pub rect: Rect,
    pub mode: Option<FileMode>,
    pub default: String,
    pub options: Vec<String>,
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

        if self.state.is_running() {
            self.step_run();
            ui.ctx().request_repaint();
        } else {
            self.engine.refresh_ui(&self.graph, &self.registry, false);
        }

        self.textures.poll(ui.ctx());
        self.sync_bodies();
        self.text_raster.begin_frame();

        let transform = CanvasTransform::new(rect, self.state.zoom, self.state.offset);
        draw::render_background(&painter, &transform);

        let fields = self.field_placements(&transform);
        let overlays: Vec<Rect> = fields.iter().map(|field| field.rect).collect();

        input::handle_interaction(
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
        self.controls(ui, rect);
    }

    fn field_placements(&self, transform: &CanvasTransform) -> Vec<Field> {
        let mut placed = Vec::new();

        for node in &self.graph.nodes {
            for item in widgets::layout(node, self.engine.elements(node.id), transform) {
                let (key, default, options, mode) = match item.element {
                    crate::elements::Element::TextInput { key, value } => {
                        (key, value, Vec::new(), None)
                    }
                    crate::elements::Element::NumberInput { key, value } => {
                        (key, value, Vec::new(), None)
                    }
                    crate::elements::Element::FileInput { key, value, mode } => {
                        (key, value, Vec::new(), Some(*mode))
                    }
                    crate::elements::Element::Select {
                        key,
                        value,
                        options,
                    } => (key, value, options.clone(), None),
                    _ => continue,
                };

                if key.is_empty() {
                    continue;
                }

                placed.push(Field {
                    node: node.id,
                    key: key.clone(),
                    rect: item.rect,
                    mode,
                    default: default.clone(),
                    options,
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
            if !field.options.is_empty() {
                self.select_field(ui, transform, &field);
                continue;
            }

            self.input_field(ui, transform, &field);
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
        let mut text = self
            .engine
            .field(field.node, &field.key)
            .unwrap_or("")
            .to_owned();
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
            self.engine.set_field(field.node, &field.key, text);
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
    }

    pub fn close(&mut self) {
        self.graph = Graph::new();
        self.history = History::new();
        self.engine.clear();
        self.textures.clear();
        self.text_raster.reset();

        let snap_position = self.state.snap_position;
        let snap_size = self.state.snap_size;
        self.state = CanvasState::default();
        self.state.snap_position = snap_position;
        self.state.snap_size = snap_size;
    }

    fn step_run(&mut self) {
        let started = Instant::now();

        loop {
            if self.state.run.as_ref().is_some_and(Run::done) {
                self.state.finish_run();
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
            let inputs: Vec<&str> = spec.inputs.iter().map(String::as_str).collect();
            let outputs: Vec<&str> = spec.outputs.iter().map(String::as_str).collect();
            graph.restore_node(
                node.id,
                kind,
                spec.name.clone(),
                node.position,
                node.size,
                &inputs,
                &outputs,
            );
            restored += 1;
        }

        for link in &project.links {
            graph.link(link.from, link.from_index, link.to, link.to_index);
        }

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
        let number_kind = canvas.registry.id_of("Number").expect("Number builtin");
        let number = canvas
            .registry
            .instantiate(&mut canvas.graph, number_kind, (0.0, 300.0))
            .expect("number node");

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
            input::source_path(&canvas.graph, &canvas.registry, probe(&canvas, "Number")).is_none()
        );
        assert!(canvas.graph.node(number).is_some());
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
}
