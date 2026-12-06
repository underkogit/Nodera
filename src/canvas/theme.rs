use egui::Color32;

pub const GRID: Color32 = Color32::from_rgb(40, 40, 50);
pub const AXIS_X: Color32 = Color32::from_rgb(180, 60, 60);
pub const AXIS_Y: Color32 = Color32::from_rgb(60, 180, 60);

pub const NODE_FILL: Color32 = Color32::from_rgb(30, 30, 34);
pub const NODE_HEADER: Color32 = Color32::from_rgb(38, 38, 44);
pub const NODE_STROKE: Color32 = Color32::from_rgb(70, 70, 80);
pub const NODE_SELECTED: Color32 = Color32::from_rgb(120, 170, 255);
pub const NODE_HIGHLIGHT: Color32 = Color32::from_rgb(110, 112, 126);
pub const NODE_HEADER_BOOST: f32 = 1.3;
pub const NODE_RADIUS: f32 = 4.0;
pub const NODE_STROKE_WIDTH: f32 = 1.0;
pub const SELECTED_STROKE_WIDTH: f32 = 2.0;

pub const LINK: Color32 = Color32::from_rgb(140, 140, 160);
pub const LINK_ACTIVE: Color32 = Color32::from_rgb(120, 170, 255);
pub const LINK_STROKE_WIDTH: f32 = 1.8;
pub const LINK_ACTIVE_STROKE_WIDTH: f32 = 2.5;

pub const PORT_INPUT: Color32 = Color32::from_rgb(120, 200, 160);
pub const PORT_OUTPUT: Color32 = Color32::from_rgb(230, 170, 90);
pub const PORT_LABEL_OFFSET: f64 = 6.0;
pub const PORT_TYPE_GAP: f64 = 3.0;
pub const TEXT_TYPE: Color32 = Color32::from_rgb(120, 145, 185);

pub const TEXT: Color32 = Color32::from_rgb(215, 215, 220);
pub const TEXT_DIM: Color32 = Color32::from_rgb(150, 150, 160);
pub const BODY_FILL: Color32 = Color32::from_rgb(26, 26, 30);
pub const TRACK: Color32 = Color32::from_rgb(48, 48, 56);
pub const TRACK_HOVER: Color32 = Color32::from_rgb(62, 62, 72);
pub const SWITCH_ON: Color32 = Color32::from_rgb(56, 98, 152);
pub const SWITCH_KNOB: Color32 = Color32::from_rgb(238, 238, 244);
pub const CONTAINER_FILL: Color32 = Color32::from_rgba_premultiplied(17, 17, 21, 130);
pub const CONTAINER_OFF_FILL: Color32 = Color32::from_rgba_premultiplied(9, 9, 12, 155);
pub const ZONE_ON: Color32 = Color32::from_rgb(120, 200, 160);
pub const ZONE_OFF: Color32 = Color32::from_rgb(190, 118, 108);
pub const CONTAINER_HEADER: Color32 = Color32::from_rgba_premultiplied(48, 50, 63, 235);
pub const CONTAINER_STROKE: Color32 = Color32::from_rgba_premultiplied(83, 85, 100, 220);
pub const CONTAINER_GRIP: Color32 = Color32::from_rgba_premultiplied(19, 24, 31, 40);
pub const SKIPPED: Color32 = Color32::from_rgba_premultiplied(7, 7, 9, 140);
pub const BAR: Color32 = Color32::from_rgb(120, 170, 255);

pub const HELP_SIZE: f64 = 14.0;
pub const HELP_GAP: f64 = 4.0;
pub const HELP: Color32 = Color32::from_rgb(150, 150, 160);
pub const HELP_HOVER: Color32 = Color32::from_rgb(215, 215, 220);

pub const TITLE_SIZE: f64 = 13.0;
pub const DURATION_SIZE: f64 = 11.0;
pub const LABEL_SIZE: f64 = 11.0;
pub const FIELD_SIZE: f64 = 13.0;
pub const UNKNOWN_SIZE: f64 = 11.0;
pub const PLACEHOLDER_SIZE: f64 = 10.0;

pub const TITLE_INSET: f64 = 8.0;
pub const FIELD_INSET: f64 = 3.0;
pub const BODY_RADIUS: f32 = 3.0;
pub const ELEMENT_RADIUS: f32 = 2.0;

pub const HANDLE_SIDE: f32 = 5.0;
pub const HANDLE_CORNER_SIDE: f32 = 6.0;
pub const HANDLE_ACTIVE_SIDE: f32 = 9.0;
pub const HANDLE_RADIUS: f32 = 1.5;

pub const SELECT_BOX_FILL: Color32 = Color32::from_rgba_premultiplied(40, 60, 90, 60);
pub const SELECT_BOX_STROKE: Color32 = Color32::from_rgb(120, 170, 255);

pub const READOUT: Color32 = Color32::LIGHT_GRAY;
pub const READOUT_OFF: Color32 = Color32::DARK_GRAY;
pub const READOUT_SIZE: f32 = 13.0;
pub const READOUT_INSET: f32 = 10.0;
pub const READOUT_BOTTOM: f32 = 20.0;
pub const MESSAGE: Color32 = Color32::from_rgb(120, 190, 235);
pub const ERROR: Color32 = Color32::from_rgb(235, 140, 120);
pub const MESSAGE_SIZE: f32 = 12.0;
pub const MESSAGE_ROW: f32 = 15.0;
pub const MESSAGE_BOTTOM: f32 = 28.0;

pub const GRID_MIN_PX: f32 = 4.0;
pub const GRID_MAX_LINES: i64 = 4000;
