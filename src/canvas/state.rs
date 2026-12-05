use egui::{Rect, Vec2};

use crate::graph::{Handle, NodeId, PortRef};

pub const MIN_ZOOM: f32 = 0.05;
pub const MAX_ZOOM: f32 = 100.0;
pub const GRID_STEP_MM: f64 = crate::graph::Node::GRID_STEP;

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
        }
    }
}

impl CanvasState {
    pub fn zoom_on_position(&mut self, factor: f32, position: Vec2) {
        let old_zoom = self.zoom;
        let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.zoom = new_zoom;
        self.offset = position + (self.offset - position) * (new_zoom / old_zoom);
    }

    pub fn zoom_in(&mut self) {
        self.zoom_on_position(1.15, Vec2::ZERO);
    }

    pub fn zoom_out(&mut self) {
        self.zoom_on_position(0.85, Vec2::ZERO);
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
