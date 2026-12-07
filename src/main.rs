mod app;
mod canvas;
mod composite;
mod elements;
mod graph;
mod history;
mod i18n;
mod luau;
mod nodes;
mod project;
mod ui;

rust_i18n::i18n!("locales", fallback = "en");

use app::NoderaApp;

fn main() -> eframe::Result {
    i18n::install();

    eframe::run_native(
        env!("CARGO_PKG_NAME"),
        eframe::NativeOptions {
            clipboard_shortcuts: false,
            viewport: egui::ViewportBuilder::default()
                .with_title(env!("CARGO_PKG_NAME"))
                .with_inner_size([1280.0, 800.0])
                .with_min_inner_size([800.0, 600.0]),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(NoderaApp::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> NoderaApp {
        NoderaApp::headless()
    }

    fn texts(output: &egui::FullOutput) -> Vec<String> {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect()
    }

    fn run(app: &mut NoderaApp, events: Vec<egui::Event>) -> egui::FullOutput {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 700.0),
            )),
            events,
            ..Default::default()
        };

        let mut output = ctx.run_pass(input, |ctx| {
            ctx.root_ui(|ui| {
                egui::CentralPanel::default().show(ui, |ui| app.draw(ui));
            });
        });

        output.textures_delta.clear();

        let mut second = ctx.run_pass(Default::default(), |ctx| {
            ctx.root_ui(|ui| {
                egui::CentralPanel::default().show(ui, |ui| app.draw(ui));
            });
        });

        second.textures_delta.clear();
        output.shapes.extend(second.shapes);
        output
    }

    fn shortcut(key: egui::Key, shift: bool) -> egui::Event {
        let modifiers = if shift {
            egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT)
        } else {
            egui::Modifiers::COMMAND
        };

        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn the_english_catalogue_resolves_every_key() {
        use rust_i18n::t;

        assert_eq!(t!("menu.file"), "File");
        assert_eq!(t!("menu.open"), "Open…");
        assert_eq!(t!("menu.save_as"), "Save As…");
        assert_eq!(t!("menu.undo"), "Undo");
        assert_eq!(t!("keys.save"), "Ctrl+S");
        assert_eq!(t!("transport.play"), "Play");
        assert_eq!(t!("transport.running", done = 3, total = 12), "running 3/12");
        assert_eq!(t!("transport.idle"), "idle");
        assert_eq!(t!("menu.snap_position"), "Snap position");
        assert_eq!(t!("menu.snap_size"), "Snap size");
        assert_eq!(t!("tab.untitled"), "Untitled");
        assert_eq!(t!("tab.new"), "New tab");
        assert_eq!(t!("tab.close"), "Close tab");
        assert_eq!(t!("console.title"), "Console");
        assert_eq!(t!("canvas.add_node"), "Add node");
        assert_eq!(t!("canvas.group", count = 2), "Group 2 node(s) into a node…");
        assert_eq!(t!("palette.no_matches"), "no matches");
        assert_eq!(t!("dialog.node_filter"), "Nodera node");
        assert_eq!(t!("node.group_help", list = "Add"), "Grouped nodes: Add");
        assert_eq!(
            t!("error.group_type", name = "Ghost"),
            "group node: unknown node type Ghost"
        );
        assert_eq!(
            t!("message.node_saved", name = "Doubler", path = "nodes/group/d.node"),
            "node Doubler saved: nodes/group/d.node"
        );
        assert!(t!("error.not_project", at = "a").contains("Nodera"));
        assert_eq!(t!("message.project_opened"), "project opened");
        assert_eq!(&*rust_i18n::locale(), "en");
    }

    #[test]
    fn the_menus_the_transport_and_the_windows_render() {
        let mut app = app();
        let found = texts(&run(&mut app, Vec::new()));

        assert!(found.iter().any(|text| text == "File"), "{found:?}");
        assert!(found.iter().any(|text| text == "View"), "{found:?}");
        assert!(found.iter().any(|text| text == "Untitled"), "{found:?}");
        assert!(found.iter().any(|text| text == "Play"), "{found:?}");
        assert!(found.iter().any(|text| text == "Stop"), "{found:?}");
        assert!(found.iter().any(|text| text == "Console"), "{found:?}");
        assert!(app.console);
    }

    #[test]
    fn every_open_tab_is_drawn_in_the_top_bar() {
        let mut app = app();
        let single = texts(&run(&mut app, Vec::new()));
        assert!(single.iter().any(|text| text == "Untitled"), "{single:?}");
        assert!(!single.iter().any(|text| text == "two"), "{single:?}");

        app.new_tab();
        app.set_project(Some(std::path::PathBuf::from("demo/two.nodera")));

        let found = texts(&run(&mut app, Vec::new()));

        assert!(found.iter().any(|text| text == "Untitled"), "{found:?}");
        assert!(found.iter().any(|text| text == "two"), "{found:?}");
        assert!(found.iter().any(|text| text == "File"), "{found:?}");
        assert!(found.iter().any(|text| text == "View"), "{found:?}");
    }

    #[test]
    fn the_view_menu_lists_both_grid_snaps() {
        let ctx = egui::Context::default();
        let mut app = app();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 700.0));
        app.canvas_mut().state.snap_size = true;

        let pass = |app: &mut NoderaApp, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };

            let mut output = ctx.run_pass(input, |ctx| {
                ctx.root_ui(|ui| {
                    egui::CentralPanel::default().show(ui, |ui| app.draw(ui));
                });
            });

            output.textures_delta.clear();
            output
        };

        let first = pass(&mut app, Vec::new());
        let at = first
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.job.text == "View" => {
                    Some(text.pos + text.galley.rect.size() * 0.5)
                }
                _ => None,
            })
            .expect("View button");

        for pressed in [true, false] {
            pass(
                &mut app,
                vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::default(),
                    },
                ],
            );
        }

        let opened = texts(&pass(&mut app, Vec::new()));

        assert!(opened.iter().any(|text| text == "Snap position"), "{opened:?}");
        assert!(opened.iter().any(|text| text == "Snap size"), "{opened:?}");
        assert!(opened.iter().any(|text| text == "Console"), "{opened:?}");
        assert!(opened.iter().any(|text| text == "✓"), "{opened:?}");
        assert!(!app.canvas().state.snap_position);
        assert!(app.canvas().state.snap_size);
    }

    #[test]
    fn the_view_menu_toggles_the_two_grid_snaps_separately() {
        let mut app = app();

        assert!(!app.canvas().state.snap_position);
        assert!(!app.canvas().state.snap_size);

        app.perform(app::Action::ToggleSnapPosition);
        app.perform(app::Action::ToggleSnapSize);

        assert!(app.canvas().state.snap_position);
        assert!(app.canvas().state.snap_size);

        app.perform(app::Action::ToggleSnapPosition);

        assert!(!app.canvas().state.snap_position);
        assert!(app.canvas().state.snap_size);
    }

    #[test]
    fn a_project_is_saved_and_loaded_through_the_app() {
        let mut app = app();
        let path = std::env::temp_dir().join(format!("nodera-app-{}.nodera", std::process::id()));
        let _ = std::fs::remove_file(&path);

        app.save(Some(path.clone()));
        assert!(path.is_file());
        assert_eq!(app.project(), Some(path.as_path()));

        let nodes = app.canvas().graph.nodes.len();
        app.load(&path);

        assert_eq!(app.canvas().graph.nodes.len(), nodes);
        assert_eq!(app.canvas().graph.links.len(), 2);
        assert_eq!(app.canvas().graph.nodes[0].title, "Source");

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn closing_the_project_empties_the_canvas_and_the_engine() {
        let mut app = app();
        let path = std::env::temp_dir().join(format!("nodera-close-{}.nodera", std::process::id()));
        let _ = std::fs::remove_file(&path);

        app.save(Some(path.clone()));
        app.canvas_mut().play();

        let ids: Vec<crate::graph::NodeId> = app
            .canvas()
            .graph
            .nodes
            .iter()
            .map(|node| node.id)
            .collect();

        app.perform(app::Action::Close);

        assert!(app.project().is_none());
        assert!(app.canvas().graph.nodes.is_empty());
        assert!(app.canvas().graph.links.is_empty());
        assert!(app.canvas().engine.script_count() > 0);
        assert!(!app.canvas().state.is_running());
        assert!(!app.can_undo());
        assert!(ids.iter().all(|id| app.canvas().engine.elements(*id).is_empty()));
        assert!(ids.iter().all(|id| app.canvas().engine.duration(*id).is_none()));
        assert!(
            !app.canvas()
                .engine
                .logs()
                .iter()
                .any(|(text, _)| text.contains("saved"))
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_run_reports_a_duration_for_every_node_and_for_the_whole_pass() {
        let mut app = app();
        app.canvas_mut().play();

        let durations: Vec<Option<f64>> = app
            .canvas()
            .graph
            .nodes
            .iter()
            .map(|node| app.canvas().engine.duration(node.id))
            .collect();

        assert!(durations.iter().all(Option::is_some), "{durations:?}");
        assert!(app.canvas().state.elapsed_ms().is_some());

        let output = run(&mut app, Vec::new());
        let labels = texts(&output);

        assert!(labels.iter().any(|text| text.ends_with(" ms")), "{labels:?}");
    }

    #[test]
    fn undo_and_redo_walk_the_edits() {
        let mut app = app();
        let before = app.canvas().snapshot();
        let kind = app.canvas().registry.id_of("Clamp").expect("Clamp");

        {
            let canvas = app.canvas_mut();

            canvas.registry.instantiate(&mut canvas.graph, kind, (10.0, 10.0));
        }

        app.canvas_mut().commit(&before);

        let grown = app.canvas().graph.nodes.len();
        assert!(app.can_undo());

        app.canvas_mut().undo();
        assert_eq!(app.canvas().graph.nodes.len(), grown - 1);
        assert!(app.can_redo());

        app.canvas_mut().redo();
        assert_eq!(app.canvas().graph.nodes.len(), grown);
    }

    #[test]
    fn the_save_shortcut_is_read_from_the_keyboard() {
        let ctx = egui::Context::default();
        let mut app = app();
        let path = std::env::temp_dir().join(format!("nodera-keys-{}.nodera", std::process::id()));
        let _ = std::fs::remove_file(&path);
        app.set_project(Some(path.clone()));

        let mut opening = ctx.run_pass(Default::default(), |ctx| {
            app.shortcuts(ctx);
        });
        opening.textures_delta.clear();

        let mut input = egui::RawInput::default();
        input.events.push(shortcut(egui::Key::S, false));
        let mut saved = ctx.run_pass(input, |ctx| app.shortcuts(ctx));
        saved.textures_delta.clear();

        assert!(path.is_file(), "{}", path.display());

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn objects_are_copied_and_pasted_inside_the_program_only() {
        let ctx = egui::Context::default();
        let mut app = app();

        let mut warmup = ctx.run_pass(Default::default(), |ctx| app.shortcuts(ctx));
        warmup.textures_delta.clear();

        let press = |app: &mut NoderaApp, key: egui::Key| {
            let mut input = egui::RawInput::default();
            input.events.push(shortcut(key, false));
            let mut output = ctx.run_pass(input, |ctx| app.shortcuts(ctx));
            output.textures_delta.clear();
        };

        press(&mut app, egui::Key::A);
        assert_eq!(app.canvas().state.selection.len(), 3);

        press(&mut app, egui::Key::C);
        assert!(app.canvas().state.clipboard.contains("|Source|"));
        assert_eq!(app.canvas().graph.nodes.len(), 3);

        press(&mut app, egui::Key::X);
        assert!(app.canvas().graph.nodes.is_empty());
        assert!(app.canvas().graph.links.is_empty());
        assert!(app.can_undo());

        press(&mut app, egui::Key::V);
        assert_eq!(app.canvas().graph.nodes.len(), 3);
        assert_eq!(app.canvas().graph.links.len(), 2);
        assert!(app
            .canvas()
            .graph
            .nodes
            .iter()
            .all(|node| node.position.0.is_finite() && node.position.1.is_finite()));

        press(&mut app, egui::Key::Z);
        assert!(app.canvas().graph.nodes.is_empty());

        app.canvas_mut().state.clipboard.clear();
        press(&mut app, egui::Key::V);
        assert!(app.canvas().graph.nodes.is_empty());
    }
}
