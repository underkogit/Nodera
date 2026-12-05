use egui::epaint::TextShape;
use egui::emath::TSTransform;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Vec2};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const MIN_READABLE_PX: f32 = 4.0;
pub const FULL_OPACITY_PX: f32 = 6.0;

const RASTER_STEPS_PER_OCTAVE: f32 = 4.0;
const RASTER_SETTLE: f32 = 0.01;
const RASTER_FORCE_DRIFT: f32 = 2.0;
const RASTER_FORCED_PER_FRAME: u32 = 3;
const RASTER_BUDGET: Duration = Duration::from_millis(3);

pub struct TextRaster {
    previous: HashMap<u64, f32>,
    current: HashMap<u64, f32>,
    spent: Duration,
    forced: u32,
}

impl TextRaster {
    pub fn new() -> Self {
        Self {
            previous: HashMap::new(),
            current: HashMap::new(),
            spent: Duration::ZERO,
            forced: RASTER_FORCED_PER_FRAME,
        }
    }

    pub fn begin_frame(&mut self) {
        self.previous = std::mem::take(&mut self.current);
        self.spent = Duration::ZERO;
        self.forced = RASTER_FORCED_PER_FRAME;
    }

    fn pick(&mut self, text: &str, world: f32, want: f32) -> f32 {
        let key = key_of(text, world);

        let Some(&have) = self.previous.get(&key) else {
            self.current.insert(key, want);

            return want;
        };

        let drift = (want / have).log2().abs();

        if drift <= RASTER_SETTLE {
            self.current.insert(key, have);

            return have;
        }

        let starved = drift > RASTER_FORCE_DRIFT && self.forced > 0;

        if starved {
            self.forced -= 1;
        }

        let chosen = if starved || self.spent < RASTER_BUDGET {
            want
        } else {
            have
        };

        self.current.insert(key, chosen);

        chosen
    }

    fn note(&mut self, mark: Instant) {
        self.spent += mark.elapsed();
    }

    pub fn reset(&mut self) {
        self.previous.clear();
        self.current.clear();
        self.spent = Duration::ZERO;
        self.forced = RASTER_FORCED_PER_FRAME;
    }
}

fn key_of(text: &str, world: f32) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;

    for byte in world.to_bits().to_le_bytes().into_iter().chain(text.bytes()) {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }

    hash
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub font: FontId,
    pub pixels: f32,
    pub world: f32,
    pub alpha: f32,
}

impl TextStyle {
    pub fn color(&self, color: Color32) -> Color32 {
        color.gamma_multiply(self.alpha)
    }

    pub fn paint(
        &self,
        painter: &Painter,
        raster: &mut TextRaster,
        pos: Pos2,
        anchor: Align2,
        text: impl ToString,
        color: Color32,
    ) -> Rect {
        let text = text.to_string();
        let size = raster.pick(&text, self.world, self.font.size);
        let mark = Instant::now();
        let galley =
            painter.layout_no_wrap(text, FontId::proportional(size), Color32::PLACEHOLDER);
        raster.note(mark);
        let factor = self.pixels / size;
        let rect = anchor.anchor_size(pos, galley.size() * factor);
        let mut shape = TextShape::new(Pos2::ZERO, galley, color)
            .with_override_text_color(self.color(color));

        if (factor - 1.0).abs() > 1e-4 {
            shape.transform(TSTransform {
                scaling: factor,
                translation: rect.min.to_vec2(),
            });
        } else {
            shape.pos = rect.min;
        }

        painter.add(shape);

        rect
    }
}

pub fn text_style(world_size: f64, scale: f32) -> Option<TextStyle> {
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }

    let pixels = world_size as f32 * scale;

    if !pixels.is_finite() || pixels < MIN_READABLE_PX {
        return None;
    }

    let alpha = ((pixels - MIN_READABLE_PX) / (FULL_OPACITY_PX - MIN_READABLE_PX)).clamp(0.0, 1.0);

    Some(TextStyle {
        font: FontId::proportional(raster_pixels(pixels)),
        pixels,
        world: world_size as f32,
        alpha,
    })
}

fn raster_pixels(pixels: f32) -> f32 {
    let steps = (pixels.log2() * RASTER_STEPS_PER_OCTAVE).round();

    (steps / RASTER_STEPS_PER_OCTAVE).exp2().max(1.0)
}

pub struct CanvasTransform {
    pub scale: f32,
    pub offset: Vec2,
    pub rect: Rect,
}

impl CanvasTransform {
    pub fn new(rect: Rect, scale: f32, pan: Vec2) -> Self {
        Self {
            scale,
            offset: Vec2 {
                x: rect.width() / 2.0 + pan.x,
                y: rect.height() / 2.0 + pan.y,
            },
            rect,
        }
    }

    pub fn to_screen(&self, x: f64, y: f64) -> Pos2 {
        Pos2::new(
            self.rect.min.x + x as f32 * self.scale + self.offset.x,
            self.rect.min.y - y as f32 * self.scale + self.offset.y,
        )
    }

    pub fn to_world(&self, pos: Pos2) -> (f64, f64) {
        (
            ((pos.x - self.rect.min.x - self.offset.x) / self.scale) as f64,
            (-(pos.y - self.rect.min.y - self.offset.y) / self.scale) as f64,
        )
    }

    pub fn bounds_rect(&self, bounds: (f64, f64, f64, f64)) -> Rect {
        let (min_x, min_y, max_x, max_y) = bounds;

        Rect::from_two_pos(self.to_screen(min_x, max_y), self.to_screen(max_x, min_y))
    }

    pub fn length(&self, world: f64) -> f32 {
        world as f32 * self.scale
    }

    pub fn text(&self, world_size: f64) -> Option<TextStyle> {
        text_style(world_size, self.scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixels(scale: f32) -> f32 {
        text_style(13.0, scale).expect("readable").pixels
    }

    #[test]
    fn text_grows_with_the_zoom() {
        assert!(pixels(0.5) < pixels(1.0));
        assert!(pixels(1.0) < pixels(2.0));
    }

    #[test]
    fn text_size_is_exactly_the_world_size_times_the_zoom() {
        for step in 0..2000 {
            let scale = 0.4 + step as f32 * 0.008;
            let exact = 13.0 * scale;

            assert!((pixels(scale) - exact).abs() < 1e-3, "{scale}: {exact} {}", pixels(scale));
        }
    }

    #[test]
    fn text_keeps_growing_well_above_four_hundred_percent() {
        let mut previous = pixels(1.0);

        for step in 1..=300 {
            let scale = 1.0 + step as f32 * 0.05;
            let current = pixels(scale);

            assert!(current >= previous, "{scale}: {previous} {current}");
            previous = current;
        }

        assert!(pixels(4.0) > pixels(3.0));
        assert!(pixels(8.0) > pixels(4.0));
        assert!(pixels(16.0) > pixels(8.0));
    }

    #[test]
    fn the_glyph_raster_never_drifts_far_from_the_zoom() {
        for step in 0..4000 {
            let scale = 0.05 + step as f32 * 0.004;
            let Some(style) = text_style(13.0, scale) else {
                continue;
            };
            let drift = style.font.size / style.pixels;

            assert!(drift > 0.9 && drift < 1.1, "{scale}: {drift}");
        }
    }

    #[test]
    fn the_raster_reuses_one_size_across_a_zoom_step() {
        let style = text_style(13.0, 1.0).expect("readable");
        let near = text_style(13.0, 1.08).expect("readable");

        assert_eq!(style.font.size, near.font.size);
        assert!(near.pixels > style.pixels);
    }

    #[test]
    fn text_below_the_readable_size_is_hidden() {
        assert!(text_style(13.0, 0.28).is_none());
        assert!(text_style(13.0, 0.0).is_none());
        assert!(text_style(13.0, -1.0).is_none());
        assert!(text_style(13.0, f32::NAN).is_none());
    }

    #[test]
    fn tiny_text_fades_in_instead_of_popping() {
        let faint = text_style(13.0, 0.42).expect("faint");
        let solid = text_style(13.0, 0.5).expect("solid");

        assert!(faint.alpha > 0.0 && faint.alpha < 1.0, "{}", faint.alpha);
        assert_eq!(solid.alpha, 1.0);
    }

    #[test]
    fn the_alpha_scales_the_color() {
        let faint = text_style(13.0, 0.42).expect("faint");
        let faded = faint.color(Color32::WHITE);

        assert!(faded.a() < 255);
        assert_eq!(text_style(13.0, 2.0).expect("solid").color(Color32::WHITE), Color32::WHITE);
    }

    #[test]
    fn the_raster_settles_on_the_new_size_when_the_budget_allows() {
        let mut raster = TextRaster::new();

        raster.begin_frame();
        assert_eq!(raster.pick("node", 13.0, 13.0), 13.0);

        raster.begin_frame();
        assert_eq!(raster.pick("node", 13.0, 16.0), 16.0);
    }

    #[test]
    fn an_exhausted_budget_keeps_the_old_raster() {
        let mut raster = TextRaster::new();

        raster.begin_frame();
        assert_eq!(raster.pick("node", 13.0, 13.0), 13.0);

        raster.begin_frame();
        raster.spent = RASTER_BUDGET;

        assert_eq!(raster.pick("node", 13.0, 16.0), 13.0);
    }

    #[test]
    fn a_large_drift_refreshes_even_when_the_budget_is_spent() {
        let mut raster = TextRaster::new();

        raster.begin_frame();
        assert_eq!(raster.pick("node", 13.0, 13.0), 13.0);

        raster.begin_frame();
        raster.spent = RASTER_BUDGET;

        assert_eq!(raster.pick("node", 13.0, 13.0 * 8.0), 13.0 * 8.0);
    }

    #[test]
    fn the_raster_keeps_sizes_of_equal_texts_apart() {
        let mut raster = TextRaster::new();

        raster.begin_frame();
        assert_eq!(raster.pick("value", 11.0, 11.0), 11.0);
        assert_eq!(raster.pick("value", 13.0, 13.0), 13.0);

        raster.begin_frame();
        assert_eq!(raster.pick("value", 11.0, 11.0), 11.0);
        assert_eq!(raster.pick("value", 13.0, 13.0), 13.0);
    }

    #[test]
    fn the_reset_forgets_every_raster() {
        let mut raster = TextRaster::new();

        raster.begin_frame();
        raster.pick("node", 13.0, 13.0);
        raster.reset();
        raster.begin_frame();

        assert_eq!(raster.pick("node", 13.0, 19.0), 19.0);
    }

    #[test]
    fn painted_text_keeps_the_world_size_times_the_zoom() {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let mut sizes = Vec::new();

        for zoom in [0.5f32, 1.0, 1.5, 2.0, 4.0, 8.0] {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut painted = 0.0;
            let mut raster = TextRaster::new();

            let mut output = ctx.run_pass(input, |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                let style = text_style(13.0, zoom).expect("readable");
                raster.begin_frame();

                painted = style
                    .paint(&painter, &mut raster, Pos2::ZERO, Align2::LEFT_TOP, "nodera", Color32::WHITE)
                    .width();
            });

            output.textures_delta.clear();
            sizes.push(painted as f64 / 13.0);
        }

        let reference = sizes[0] / 0.5;

        for (size, zoom) in sizes.iter().zip([0.5f64, 1.0, 1.5, 2.0, 4.0, 8.0]) {
            assert!(
                (size / zoom - reference).abs() < 0.03 * reference,
                "{zoom}: painted ratio {size} vs {reference}"
            );
        }
    }

    #[test]
    fn text_scales_smoothly_frame_by_frame() {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let mut raster = TextRaster::new();
        let mut previous = 0.0;

        for step in 0..120 {
            let zoom = 1.0 + step as f32 * 0.005;
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut painted = 0.0;

            let mut output = ctx.run_pass(input, |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                let style = text_style(13.0, zoom).expect("readable");
                raster.begin_frame();

                painted = style
                    .paint(
                        &painter,
                        &mut raster,
                        Pos2::ZERO,
                        Align2::LEFT_TOP,
                        "output value: 12.34",
                        Color32::WHITE,
                    )
                    .width();
            });
            output.textures_delta.clear();

            if previous > 0.0 {
                let ratio = painted / previous;
                assert!((ratio - 1.0).abs() < 0.02, "{zoom}: {previous} {painted}");
            }

            previous = painted;
        }
    }

    #[test]
    #[ignore = "benchmark, run with --ignored --nocapture"]
    fn zoom_text_cost() {
        fn sweep(scaled: bool) -> (f64, f64, usize) {
            let ctx = egui::Context::default();
            let labels: Vec<String> = (0..120).map(|i| format!("node {i} v 12.34")).collect();
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
            let middle = 120.0 * 26.0 / 2.0;
            let frames = 60;
            let mut raster = TextRaster::new();
            let mut worst: f64 = 0.0;
            let mut painted = 0;
            let began = std::time::Instant::now();

            for frame in 0..frames {
                let scale = 0.4 * 2f32.powf(4.0 * frame as f32 / frames as f32);
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let mut spent = 0.0;

                let mut output = ctx.run_pass(input, |ctx| {
                    let painter = ctx.layer_painter(egui::LayerId::background());
                    raster.begin_frame();
                    let mark = std::time::Instant::now();
                    painted = 0;

                    for (i, label) in labels.iter().enumerate() {
                        let y = (i as f32 * 26.0 - middle) * scale + 300.0;

                        if y < -40.0 || y > 640.0 {
                            continue;
                        }

                        let Some(style) = text_style(crate::canvas::theme::TITLE_SIZE, scale) else {
                            continue;
                        };

                        painted += 1;

                        if scaled {
                            style.paint(
                                &painter,
                                &mut raster,
                                Pos2::new(8.0, y),
                                Align2::LEFT_TOP,
                                label,
                                Color32::WHITE,
                            );
                        } else {
                            painter.text(
                                Pos2::new(8.0, y),
                                Align2::LEFT_TOP,
                                label,
                                FontId::proportional(style.pixels),
                                Color32::WHITE,
                            );
                        }
                    }

                    spent = mark.elapsed().as_secs_f64() * 1000.0;
                });
                output.textures_delta.clear();

                worst = worst.max(spent);
            }

            (began.elapsed().as_secs_f64() * 1000.0 / frames as f64, worst, painted)
        }

        let (raw, raw_worst, _) = sweep(false);
        let (scaled, scaled_worst, painted) = sweep(true);

        println!(
            "zoom_text_cost: 120 labels spread over 4 octaves, {painted} on screen at the end: exact size every frame {raw:.2} ms avg / {raw_worst:.2} ms worst, raster + mesh scale {scaled:.2} ms avg / {scaled_worst:.2} ms worst"
        );
    }

    #[test]
    fn the_canvas_maps_world_to_screen_and_back() {
        let rect = Rect::from_min_size(Pos2::new(12.0, 34.0), Vec2::new(800.0, 600.0));
        let transform = CanvasTransform::new(rect, 2.0, Vec2::new(30.0, -20.0));
        let point = transform.to_screen(15.0, -25.0);
        let (x, y) = transform.to_world(point);

        assert!((x - 15.0).abs() < 1e-3, "{x}");
        assert!((y + 25.0).abs() < 1e-3, "{y}");
    }

    #[test]
    fn bounds_keep_the_y_axis_pointing_up() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let transform = CanvasTransform::new(rect, 1.0, Vec2::ZERO);
        let node = transform.bounds_rect((-40.0, -10.0, 40.0, 90.0));

        assert!(node.min.y < node.max.y);
        assert_eq!(node.height(), 100.0);
        assert_eq!(node.width(), 80.0);
    }

    #[test]
    fn a_length_scales_with_the_zoom() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let transform = CanvasTransform::new(rect, 2.5, Vec2::ZERO);

        assert_eq!(transform.length(4.0), 10.0);
    }
}
