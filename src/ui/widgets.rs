use egui::{
    Align2, Color32, FontId, FontSelection, Response, RichText, Sense, Stroke, StrokeKind, Vec2,
    WidgetText,
};

const BUTTON_SIZE: Vec2 = Vec2::new(64.0, 32.0);
const MENU_WIDTH: f32 = 240.0;
const MENU_ROW: f32 = 28.0;
const MARKER_WIDTH: f32 = 14.0;
const CHECK: &str = "✓";
const CORNER_RADIUS: u8 = 0;
const TEXT_SIZE: f32 = 14.0;

const BUTTON_BG: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1f);
const BUTTON_BG_HOVER: Color32 = Color32::from_rgb(0x27, 0x27, 0x2c);
const BUTTON_BG_PRESSED: Color32 = Color32::from_rgb(0x22, 0x22, 0x27);
const BUTTON_BG_ACTIVE: Color32 = Color32::from_rgb(0x27, 0x27, 0x2c);

const BUTTON_STROKE: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x40);
const BUTTON_TEXT: Color32 = Color32::from_rgb(0xf4, 0xf4, 0xf5);
const SHORTCUT_TEXT: Color32 = Color32::from_rgb(0xa1, 0xa1, 0xaa);

const TEXT_MARGIN: Vec2 = Vec2::new(10.0, 6.0);
const DOT_SIZE: f32 = 8.0;

pub fn button(ui: &mut egui::Ui, label: &str) -> Response {
    let text = WidgetText::from(RichText::new(label).size(TEXT_SIZE).color(BUTTON_TEXT));
    let galley = text.into_galley(ui, None, f32::INFINITY, FontSelection::Default);

    let desired = Vec2::new(
        BUTTON_SIZE.x.max(galley.size().x + TEXT_MARGIN.x * 2.0),
        BUTTON_SIZE.y.max(galley.size().y + TEXT_MARGIN.y * 2.0),
    );

    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    let fill = if response.is_pointer_button_down_on() {
        BUTTON_BG_PRESSED
    } else if response.hovered() {
        BUTTON_BG_HOVER
    } else {
        BUTTON_BG
    };

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CORNER_RADIUS, fill);
    painter.rect_stroke(
        rect,
        CORNER_RADIUS,
        Stroke::new(1.0, BUTTON_STROKE),
        StrokeKind::Inside,
    );
    painter.galley(
        rect.min + (rect.size() - galley.size()) * 0.5,
        galley,
        BUTTON_TEXT,
    );

    response
}

pub fn status(ui: &mut egui::Ui, label: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(DOT_SIZE), Sense::hover());

    ui.painter()
        .circle_filled(rect.center(), DOT_SIZE * 0.5, color);

    ui.add_space(TEXT_MARGIN.x * 0.5);
    ui.label(RichText::new(label).size(TEXT_SIZE).color(SHORTCUT_TEXT));
}

pub fn action(ui: &mut egui::Ui, label: &str, shortcut: &str, active: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(MENU_WIDTH, MENU_ROW), Sense::click());

    let painter = ui.painter_at(rect);

    let fill = if active {
        BUTTON_BG_ACTIVE
    } else if response.hovered() {
        BUTTON_BG_HOVER
    } else {
        Color32::TRANSPARENT
    };

    painter.rect_filled(rect, CORNER_RADIUS, fill);

    let marker = rect.min.x + TEXT_MARGIN.x;

    if active {
        painter.text(
            egui::pos2(marker, rect.center().y),
            Align2::LEFT_CENTER,
            CHECK,
            FontId::proportional(TEXT_SIZE),
            BUTTON_TEXT,
        );
    }

    let label_galley = galley(ui, label, BUTTON_TEXT);
    painter.galley(
        egui::pos2(
            marker + MARKER_WIDTH,
            rect.center().y - label_galley.size().y * 0.5,
        ),
        label_galley,
        BUTTON_TEXT,
    );

    if !shortcut.is_empty() {
        let hint = galley(ui, shortcut, SHORTCUT_TEXT);
        painter.galley(
            egui::pos2(
                rect.max.x - TEXT_MARGIN.x - hint.size().x,
                rect.center().y - hint.size().y * 0.5,
            ),
            hint,
            SHORTCUT_TEXT,
        );
    }

    response.clicked()
}

fn galley(ui: &egui::Ui, text: &str, color: Color32) -> std::sync::Arc<egui::Galley> {
    WidgetText::from(RichText::new(text).size(TEXT_SIZE).color(color)).into_galley(
        ui,
        None,
        f32::INFINITY,
        FontSelection::Default,
    )
}

pub fn menu_button<R>(
    ui: &mut egui::Ui,
    label: &str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Response {
    let rest = ui.style().visuals.widgets.clone();

    let button = egui::Button::new(WidgetText::from(
        RichText::new(label).size(TEXT_SIZE).color(BUTTON_TEXT),
    ))
    .fill(BUTTON_BG)
    .stroke(Stroke::new(1.0, BUTTON_STROKE))
    .corner_radius(CORNER_RADIUS)
    .min_size(BUTTON_SIZE);

    ui.scope(|ui| {
        let widgets = &mut ui.style_mut().visuals.widgets;
        widgets.hovered = widgets.inactive.clone();
        widgets.active = widgets.inactive.clone();

        egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
            ui.style_mut().visuals.widgets = rest.clone();
            add_contents(ui)
        })
    })
    .inner
    .0
}
