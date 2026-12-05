mod draw;
mod input;
mod palette;
mod state;
mod textures;
mod transform;
mod widgets;

use state::{CanvasState, Playback};
use textures::Textures;
use transform::CanvasTransform;

use crate::graph::{Graph, NodeId};
use crate::luau::LuauEngine;
use crate::nodes::NodeRegistry;

pub struct CVanvas {
    pub state: CanvasState,
    pub graph: Graph,
    pub registry: NodeRegistry,
    pub engine: LuauEngine,
    pub textures: Textures,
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
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let (response, painter) =
            ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());

        let rect = response.rect;
        self.state.rect = rect;

        self.engine.scan(&mut self.registry, &mut self.graph, false);

        self.sync_bodies();

        let transform = CanvasTransform::new(rect, self.state.zoom, self.state.offset);
        draw::render_background(&painter, &transform);

        let fields = self.field_placements(&transform);
        let overlays: Vec<egui::Rect> = fields.iter().map(|(_, _, rect)| *rect).collect();

        input::handle_interaction(
            &mut self.state,
            &mut self.graph,
            &self.registry,
            ui,
            &response,
            &transform,
            &overlays,
        );

        draw::render_graph(
            &painter,
            &transform,
            &self.state,
            &self.graph,
            &self.engine,
            &mut self.textures,
        );

        let shift_held = ui.input(|i| i.modifiers.shift);
        draw::render_readout(&painter, &self.state, &self.graph, &self.engine, shift_held);

        self.render_fields(ui, &transform, &fields);
        self.controls(ui, rect);
    }

    fn field_placements(
        &self,
        transform: &CanvasTransform,
    ) -> Vec<(NodeId, String, egui::Rect)> {
        let mut placed = Vec::new();

        for node in &self.graph.nodes {
            for item in widgets::layout(node, self.engine.elements(node.id), transform) {
                if let crate::elements::Element::TextInput { key, .. }
                | crate::elements::Element::NumberInput { key, .. } = item.element
                    && !key.is_empty()
                {
                    placed.push((node.id, key.clone(), item.rect));
                }
            }
        }

        placed
    }

    fn render_fields(
        &mut self,
        ui: &mut egui::Ui,
        transform: &CanvasTransform,
        fields: &[(NodeId, String, egui::Rect)],
    ) {
        let scale = transform.scale;
        let clip = ui.clip_rect();
        let edits: Vec<(NodeId, String, egui::Rect)> = fields
            .iter()
            .filter(|(_, _, rect)| rect.intersects(clip))
            .cloned()
            .collect();

        for (id, key, rect) in edits {
            let mut text = self.engine.field(id, &key).unwrap_or("").to_owned();
            let inner = rect.shrink(3.0 * scale);

            let response = ui
                .scope(|ui| {
                    ui.style_mut().text_styles.insert(
                        egui::TextStyle::Body,
                        egui::FontId::proportional(13.0 * scale),
                    );
                    ui.put(
                        inner,
                        egui::TextEdit::singleline(&mut text)
                            .frame(egui::Frame::NONE)
                            .font(egui::TextStyle::Body),
                    )
                })
                .inner;

            if response.changed() {
                self.engine.set_field(id, &key, text);
            }
        }
    }

    fn sync_bodies(&mut self) {
        for node in &mut self.graph.nodes {
            node.body = crate::elements::height(self.engine.elements(node.id));
        }
    }

    pub fn play(&mut self) {
        self.state.playback = Playback::Playing;
        self.engine.evaluate(&self.graph, &self.registry, true);
        self.sync_bodies();
    }

    pub fn pause(&mut self) {
        self.state.playback = Playback::Paused;
    }

    pub fn stop(&mut self) {
        self.state.playback = Playback::Stopped;
        self.engine.reset();
    }

    pub fn save_project(&self, path: &std::path::Path) -> Result<(), String> {
        crate::project::save(&self.graph, &self.registry, path)
    }

    pub fn load_project(&mut self, path: &std::path::Path) -> Result<(), String> {
        let project = crate::project::load(path)?;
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
                &inputs,
                &outputs,
            );
            restored += 1;
        }

        for link in &project.links {
            graph.link(link.from, link.from_index, link.to, link.to_index);
        }

        self.graph = graph;
        self.state.selected = None;
        self.engine.reset();
        self.sync_bodies();
        self.engine.notify(format!("проект: загружено нод {restored}"));

        if !missing.is_empty() {
            self.engine
                .notify(format!("нет типов: {}", missing.join(", ")));
        }

        Ok(())
    }

    pub fn transport(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            if crate::ui::button(ui, "Play", self.state.playback.is_playing()).clicked() {
                self.play();
            }

            if crate::ui::button(ui, "Pause", self.state.playback == Playback::Paused).clicked() {
                self.pause();
            }

            if crate::ui::button(ui, "Stop", self.state.playback == Playback::Stopped).clicked() {
                self.stop();
            }
        });

        ui.add_space(6.0);
    }

    fn controls(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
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

                    let _ = ui.menu_button("+ node", |ui| {
                        picked = palette::render(ui, registry, &mut state.palette_filter);
                    });

                    if let Some(kind) = picked {
                        let transform =
                            CanvasTransform::new(state.rect, state.zoom, state.offset);
                        let world = transform.to_world(state.rect.center());

                        if let Some(id) = registry.instantiate(graph, kind, world) {
                            state.selected = Some(id);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::luau::Value;

    fn screen() -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))
    }

    fn frame(canvas: &mut CVanvas, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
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

    fn click(canvas: &mut CVanvas, ctx: &egui::Context, pos: egui::Pos2, button: egui::PointerButton) {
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

        assert_eq!(canvas.state.playback, Playback::Stopped);
        assert!(canvas.engine.lines(add).is_empty());

        frame(&mut canvas, &ctx, Vec::new());
        assert!(canvas.engine.lines(add).is_empty());

        canvas.play();

        let lines = canvas.engine.lines(add);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].0, "result");
        assert!(matches!(lines[0].1, Value::Number(_)));

        for _ in 0..3 {
            frame(&mut canvas, &ctx, Vec::new());
        }
        assert_eq!(canvas.engine.lines(add).len(), 1);

        canvas.play();
        assert_eq!(canvas.engine.lines(add).len(), 1);

        canvas.pause();
        frame(&mut canvas, &ctx, Vec::new());
        assert_eq!(canvas.engine.lines(add).len(), 1);

        canvas.stop();
        assert_eq!(canvas.state.playback, Playback::Stopped);
        assert!(canvas.engine.lines(add).is_empty());
    }

    #[test]
    fn a_pause_freezes_the_state_and_a_stop_clears_it() {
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

        canvas.play();
        assert_eq!(canvas.engine.lines(counter)[0].1, Value::Number(2.0));

        canvas.pause();
        std::thread::sleep(std::time::Duration::from_millis(150));
        frame(&mut canvas, &ctx, Vec::new());
        assert_eq!(canvas.engine.lines(counter)[0].1, Value::Number(2.0));

        canvas.stop();
        canvas.play();
        assert_eq!(canvas.engine.lines(counter)[0].1, Value::Number(1.0));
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
        let output = frame(&mut canvas, &ctx, Vec::new());

        assert!(!canvas.engine.elements(preview).is_empty());
        assert!(canvas.graph.node(preview).expect("node").height() > before);
        assert_eq!(
            canvas.textures.get(&ctx, "assets/logo.png").expect("texture").1,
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

        let kind = canvas.registry.id_of("Text Input").expect("Text Input script");
        let node = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("text input node");

        canvas.play();
        let transform = CanvasTransform::new(screen(), 1.0, egui::Vec2::ZERO);
        let fields = canvas.field_placements(&transform);

        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].0, node);
        assert_eq!(fields[0].1, "text");
        assert!(fields[0].2.width() > 0.0 && fields[0].2.height() > 0.0);

        canvas.engine.set_field(node, "text", "abc");
        canvas.play();
        assert_eq!(
            canvas.engine.lines(node)[0].1,
            Value::Text("abc".to_owned())
        );
    }

    #[test]
    fn typing_into_a_field_updates_the_node_value() {
        let ctx = egui::Context::default();
        let mut canvas = CVanvas::new();

        let kind = canvas.registry.id_of("Number Input").expect("Number Input");
        let id = canvas
            .registry
            .instantiate(&mut canvas.graph, kind, (0.0, 0.0))
            .expect("number input node");
        canvas.play();

        let transform = CanvasTransform::new(screen(), canvas.state.zoom, canvas.state.offset);
        let point = canvas.field_placements(&transform)[0].2.center();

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

        assert_eq!(canvas.engine.field(id, "value"), Some("42"));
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
    fn a_double_click_finds_the_script_of_a_node() {
        let mut canvas = CVanvas::new();
        let number_kind = canvas.registry.id_of("Number").expect("Number builtin");
        let number = canvas
            .registry
            .instantiate(&mut canvas.graph, number_kind, (0.0, 300.0))
            .expect("number node");

        let node = |title: &str| {
            canvas
                .graph
                .nodes
                .iter()
                .find(|node| node.title == title)
                .unwrap_or_else(|| panic!("{title}"))
        };

        let output = node("Output");
        let path = input::source_path(
            &canvas.graph,
            &canvas.registry,
            (output.position.0 + 10.0, output.position.1 + 40.0),
        )
        .expect("script path");
        assert!(path.ends_with("output.luau"), "{}", path.display());

        assert!(
            input::source_path(
                &canvas.graph,
                &canvas.registry,
                (
                    canvas.graph.node(number).expect("number").position.0 + 10.0,
                    canvas.graph.node(number).expect("number").position.1 + 40.0
                ),
            )
            .is_none()
        );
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
}
