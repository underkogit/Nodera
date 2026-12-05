use egui::{Rect, Vec2};

use crate::graph::{NodeId, PortRef};

pub const MIN_ZOOM: f32 = 0.05;
pub const MAX_ZOOM: f32 = 100.0;
pub const GRID_STEP_MM: f64 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Playback {
    #[default]
    Stopped,
    Playing,
    Paused,
}

impl Playback {
    pub fn is_playing(self) -> bool {
        matches!(self, Playback::Playing)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum DragMode {
    #[default]
    None,
    Pan,
    MoveNode {
        node: NodeId,
        grab: (f64, f64),
    },
    NewLink {
        from: PortRef,
        cursor: (f64, f64),
    },
}

pub struct CanvasState {
    pub playback: Playback,
    pub zoom: f32,
    pub offset: Vec2,
    pub rect: Rect,
    pub mouse_world: (f64, f64),
    pub drag: DragMode,
    pub selected: Option<NodeId>,
    pub hovered_port: Option<PortRef>,
    pub hovered_link: Option<usize>,
    pub menu_open: bool,
    pub menu_world: Option<(f64, f64)>,
    pub palette_filter: String,
}

impl Default for CanvasState {
    fn default() -> Self {
        Self {
            playback: Playback::default(),
            zoom: 1.0,
            offset: Vec2::ZERO,
            rect: Rect::NOTHING,
            mouse_world: (f64::NAN, f64::NAN),
            drag: DragMode::None,
            selected: None,
            hovered_port: None,
            hovered_link: None,
            menu_open: false,
            menu_world: None,
            palette_filter: String::new(),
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
}