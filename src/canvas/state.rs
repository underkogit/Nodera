use egui::{Pos2, Rect, Vec2};

use crate::graph::{Handle, NodeId, PortRef};

pub const MIN_ZOOM: f32 = 0.05;
pub const MAX_ZOOM: f32 = 16.0;
pub const ZOOM_STEP: f32 = 1.2;
pub const GRID_STEP_MM: f64 = crate::graph::Node::GRID_STEP;

const SCROLL_SENSITIVITY: f32 = 0.001;
const SCROLL_LIMIT: f32 = 0.25;

pub fn snap(value: f64) -> f64 {
    (value / GRID_STEP_MM).round() * GRID_STEP_MM
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Run {
    pub order: Vec<NodeId>,
    pub cursor: usize,
}

impl Run {
    pub fn new(order: Vec<NodeId>) -> Self {
        Self { order, cursor: 0 }
    }

    pub fn done(&self) -> bool {
        self.cursor >= self.order.len()
    }

    pub fn progress(&self) -> (usize, usize) {
        (self.cursor.min(self.order.len()), self.order.len())
    }

    pub fn advance(&mut self) -> Option<NodeId> {
        let id = self.order.get(self.cursor).copied();
        self.cursor += 1;
        id
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum DragMode {
    #[default]
    None,
    Pan,
    MoveNodes {
        origin: (f64, f64),
        start: Vec<(NodeId, (f64, f64))>,
    },
    ResizeNode {
        id: NodeId,
        handle: Handle,
        origin: (f64, f64),
        start: (f64, f64, f64, f64),
    },
    Select {
        origin: (f64, f64),
        cursor: (f64, f64),
    },
    NewLink {
        from: PortRef,
        cursor: (f64, f64),
    },
}

impl DragMode {
    pub fn is_idle(&self) -> bool {
        matches!(self, DragMode::None)
    }

    pub fn selection_box(&self) -> Option<(f64, f64, f64, f64)> {
        let DragMode::Select { origin, cursor } = self else {
            return None;
        };

        Some((
            origin.0.min(cursor.0),
            origin.1.min(cursor.1),
            origin.0.max(cursor.0),
            origin.1.max(cursor.1),
        ))
    }
}

pub struct CanvasState {
    pub run: Option<Run>,
    pub run_started: Option<std::time::Instant>,
    pub last_ms: Option<f64>,
    pub snap_position: bool,
    pub snap_size: bool,
    pub zoom: f32,
    pub offset: Vec2,
    pub rect: Rect,
    pub mouse_world: (f64, f64),
    pub drag: DragMode,
    pub selection: Vec<NodeId>,
    pub hovered_port: Option<PortRef>,
    pub hovered_handle: Option<(NodeId, Handle)>,
    pub hovered_link: Option<usize>,
    pub menu_open: bool,
    pub menu_world: Option<(f64, f64)>,
    pub palette_filter: String,
    pub pending: Option<String>,
    pub clipboard: String,
    pub paste_at: Option<(f64, f64)>,
    pub paste_step: usize,
}

impl Default for CanvasState {
    fn default() -> Self {
        Self {
            run: None,
            run_started: None,
            last_ms: None,
            snap_position: false,
            snap_size: false,
            zoom: 1.0,
            offset: Vec2::ZERO,
            rect: Rect::NOTHING,
            mouse_world: (f64::NAN, f64::NAN),
            drag: DragMode::None,
            selection: Vec::new(),
            hovered_port: None,
            hovered_handle: None,
            hovered_link: None,
            menu_open: false,
            menu_world: None,
            palette_filter: String::new(),
            pending: None,
            clipboard: String::new(),
            paste_at: None,
            paste_step: 0,
        }
    }
}

impl CanvasState {
    pub fn zoom_on_position(&mut self, factor: f32, anchor: Pos2) {
        let old_zoom = self.zoom;
        let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);

        if !new_zoom.is_finite() || new_zoom == old_zoom {
            return;
        }

        let origin = match (self.rect.is_finite(), anchor.is_finite()) {
            (true, true) => anchor - self.rect.center(),
            _ => Vec2::ZERO,
        };

        self.zoom = new_zoom;
        self.offset = origin + (self.offset - origin) * (new_zoom / old_zoom);
    }

    pub fn zoom_by_scroll(&mut self, scroll: f32, anchor: Pos2) {
        if scroll == 0.0 || !scroll.is_finite() {
            return;
        }

        let factor = (scroll * SCROLL_SENSITIVITY).clamp(-SCROLL_LIMIT, SCROLL_LIMIT).exp();
        self.zoom_on_position(factor, anchor);
    }

    pub fn zoom_in(&mut self) {
        self.zoom_on_position(ZOOM_STEP, self.rect.center());
    }

    pub fn zoom_out(&mut self) {
        self.zoom_on_position(1.0 / ZOOM_STEP, self.rect.center());
    }

    pub fn center_view(&mut self) {
        self.zoom = 1.0;
        self.offset = Vec2::ZERO;
    }

    pub fn world_tolerance(&self, pixels: f64) -> f64 {
        pixels / self.zoom.max(0.0001) as f64
    }

    pub fn is_selected(&self, id: NodeId) -> bool {
        self.selection.contains(&id)
    }

    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    pub fn start_run(&mut self) {
        self.run_started = Some(std::time::Instant::now());
        self.last_ms = None;
    }

    pub fn finish_run(&mut self) {
        if let Some(started) = self.run_started.take() {
            self.last_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
        }

        self.run = None;
    }

    pub fn elapsed_ms(&self) -> Option<f64> {
        match self.run_started {
            Some(started) => Some(started.elapsed().as_secs_f64() * 1000.0),
            None => self.last_ms,
        }
    }

    pub fn selected_ids(&self) -> &[NodeId] {
        &self.selection
    }

    pub fn select_only(&mut self, id: NodeId) {
        self.selection.clear();
        self.selection.push(id);
    }

    pub fn toggle(&mut self, id: NodeId) {
        if let Some(index) = self.selection.iter().position(|current| *current == id) {
            self.selection.remove(index);
        } else {
            self.selection.push(id);
        }
    }

    pub fn has_selection(&self) -> bool {
        !self.selection.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::transform::CanvasTransform;

    fn state() -> CanvasState {
        let mut state = CanvasState::default();
        state.rect = Rect::from_min_size(Pos2::new(20.0, 60.0), Vec2::new(800.0, 600.0));
        state
    }

    fn world_at(state: &CanvasState, pos: Pos2) -> (f64, f64) {
        CanvasTransform::new(state.rect, state.zoom, state.offset).to_world(pos)
    }

    fn assert_anchor(state: &CanvasState, before: (f64, f64), anchor: Pos2) {
        let after = world_at(state, anchor);

        assert!((before.0 - after.0).abs() < 1e-3, "{before:?} {after:?}");
        assert!((before.1 - after.1).abs() < 1e-3, "{before:?} {after:?}");
    }

    #[test]
    fn zooming_keeps_the_point_under_the_cursor() {
        let mut state = state();
        let anchor = Pos2::new(300.0, 250.0);
        let before = world_at(&state, anchor);

        state.zoom_on_position(2.0, anchor);

        assert!(state.zoom > 1.0);
        assert_anchor(&state, before, anchor);
    }

    #[test]
    fn scrolling_keeps_the_point_under_the_cursor() {
        let mut state = state();
        let anchor = Pos2::new(640.0, 120.0);
        let before = world_at(&state, anchor);

        state.zoom_by_scroll(120.0, anchor);

        assert!(state.zoom > 1.0);
        assert_anchor(&state, before, anchor);
    }

    #[test]
    fn zooming_out_and_back_restores_the_view() {
        let mut state = state();
        let anchor = Pos2::new(500.0, 400.0);
        let zoom = state.zoom;
        let offset = state.offset;

        state.zoom_on_position(1.6, anchor);
        state.zoom_on_position(1.0 / 1.6, anchor);

        assert!((state.zoom - zoom).abs() < 1e-4);
        assert!((state.offset - offset).length() < 1e-3);
    }

    #[test]
    fn a_scroll_up_and_down_cancel_out() {
        let mut state = state();
        let anchor = Pos2::new(300.0, 250.0);

        state.zoom_by_scroll(80.0, anchor);
        let up = state.zoom;
        assert!(up > 1.0);

        state.zoom_by_scroll(-80.0, anchor);
        assert!((state.zoom - 1.0).abs() < 1e-4, "{}", state.zoom);
    }

    #[test]
    fn the_zoom_stays_inside_its_limits() {
        let mut state = state();
        let center = state.rect.center();

        for _ in 0..200 {
            state.zoom_by_scroll(200.0, center);
        }

        assert_eq!(state.zoom, MAX_ZOOM);

        for _ in 0..400 {
            state.zoom_by_scroll(-200.0, center);
        }

        assert_eq!(state.zoom, MIN_ZOOM);
    }

    #[test]
    fn a_button_zooms_around_the_canvas_center() {
        let mut state = state();
        let center = state.rect.center();
        let before = world_at(&state, center);

        state.zoom_in();
        state.zoom_in();

        assert!((state.zoom - ZOOM_STEP * ZOOM_STEP).abs() < 1e-5);
        assert_anchor(&state, before, center);
    }

    #[test]
    fn a_view_without_a_rect_never_produces_nonsense() {
        let mut state = CanvasState::default();

        state.zoom_in();
        state.zoom_out();

        assert!(state.zoom.is_finite());
        assert!(state.offset.x.is_finite() && state.offset.y.is_finite());
    }
}
