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

use crate::graph::Graph;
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

        let reloaded = self.engine.scan(&mut self.registry, &mut self.graph, false);
        if self.state.playback.is_playing() {
            ui.ctx().request_repaint_after(crate::luau::EVAL_INTERVAL);
            self.engine.evaluate(&self.graph, &self.registry, reloaded);
        }

        self.sync_bodies();

        let transform = CanvasTransform::new(rect, self.state.zoom, self.state.offset);
        draw::render_background(&painter, &transform);

        input::handle_interaction(
            &mut self.state,
            &mut self.graph,
            &self.registry,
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
        );

        let shift_held = ui.input(|i| i.modifiers.shift);
        draw::render_readout(&painter, &self.state, &self.graph, &self.engine, shift_held);

        self.controls(ui, rect);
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

    pub fn transport(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            if crate::ui::button(ui, "Play", self.state.playback == Playback::Playing).clicked() {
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
    fn the_default_graph_is_evaluated_only_while_playing() {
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
