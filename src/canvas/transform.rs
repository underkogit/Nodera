pub const MIN_TEXT_PX: f32 = 6.0;
pub const MAX_TEXT_PX: f32 = 64.0;
const SIZE_STEP: f32 = 0.5;

pub fn font_px(size: f64, scale: f32) -> Option<f32> {
    let pixels = size as f32 * scale;

    if !pixels.is_finite() || pixels < MIN_TEXT_PX {
        return None;
    }

    Some((pixels.min(MAX_TEXT_PX) / SIZE_STEP).round() * SIZE_STEP)
}

pub struct CanvasTransform {
    pub scale: f32,
    pub offset: egui::Vec2,
    pub rect: egui::Rect,
}

impl CanvasTransform {
    pub fn new(rect: egui::Rect, zoom: f32, pan: egui::Vec2) -> Self {
        Self {
            scale: zoom,
            offset: egui::Vec2 {
                x: rect.width() / 2.0 + pan.x,
                y: rect.height() / 2.0 + pan.y,
            },
            rect,
        }
    }

    pub fn to_screen(&self, x: f64, y: f64) -> egui::Pos2 {
        egui::pos2(
            self.rect.min.x + x as f32 * self.scale + self.offset.x,
            self.rect.min.y - y as f32 * self.scale + self.offset.y,
        )
    }

    pub fn to_world(&self, pos: egui::Pos2) -> (f64, f64) {
        (
            ((pos.x - self.rect.min.x - self.offset.x) / self.scale) as f64,
            (-(pos.y - self.rect.min.y - self.offset.y) / self.scale) as f64,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_shrinks_with_the_zoom() {
        let far = font_px(13.0, 0.5).unwrap();
        let near = font_px(13.0, 2.0).unwrap();

        assert!(far < near, "{far} {near}");
        assert_eq!(near, 26.0);
    }

    #[test]
    fn text_below_the_readable_size_is_hidden() {
        assert_eq!(font_px(13.0, 0.2), None);
    }

    #[test]
    fn text_size_is_stepped_so_the_glyph_atlas_stays_small() {
        assert_eq!(font_px(13.0, 1.0), font_px(13.0, 1.01));
        assert_ne!(font_px(13.0, 1.0), font_px(13.0, 1.2));

        for step in 0..200 {
            let scale = 1.0 + step as f32 * 0.01;
            let pixels = font_px(13.0, scale).unwrap();

            assert_eq!((pixels * 2.0).round(), pixels * 2.0);
        }
    }

    #[test]
    fn text_never_exceeds_the_limit() {
        assert_eq!(font_px(13.0, 100.0), Some(MAX_TEXT_PX));
    }
}
