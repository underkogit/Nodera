//! Тема интерфейса (обвязка вокруг холста): панели, меню, вкладки, кнопки, окна.
//! Токены повторяют значения из `style/style.css`; сам холст использует свою
//! палитру из `canvas/theme.rs` и на эти цвета не смотрит.
use egui::{Color32, CornerRadius, Stroke};

/// Фон всего окна. Самый тёмный слой, из-под панелей и щелей между ними.
pub const BG: Color32 = Color32::from_rgb(18, 18, 18); // xterm 232

/// Основной фон панелей: верхняя полоса, меню, консоль, окна.
pub const PANEL: Color32 = Color32::from_rgb(18, 18, 18); // xterm 233
/// Фон элементов на панели — на ступень светлее панели: обычная (не нажатая) кнопка,
/// поле ввода, невыделенная строка списка.
pub const PANEL_LIGHT: Color32 = Color32::from_rgb(28, 28, 28); // xterm 234
/// Утопленный фон: поля ввода текста, область логов, внутренность скролла.
/// Темнее панели, чтобы содержимое читалось как «вдавленное».
pub const SUNKEN: Color32 = Color32::from_rgb(8, 8, 8); // xterm 232
/// Фон активной вкладки. Между `BG` и `PANEL_LIGHT` — вкладка «приподнята» над полосой.
pub const TAB_BG: Color32 = Color32::from_rgb(18, 18, 18); // xterm 233
/// Фон под курсором мыши для кнопок, строк и вкладок.
pub const HOVER: Color32 = Color32::from_rgb(28, 28, 28); // xterm 234
/// Самый светлый нейтральный фон — для наведения на кликабельные элементы
/// и для всплывающих подсказок, которые должны отделяться от панели.
pub const RAISED: Color32 = Color32::from_rgb(38, 38, 38); // xterm 235

/// Основной цвет текста: заголовки, подписи, значения по умолчанию.
pub const TEXT: Color32 = Color32::from_rgb(238, 238, 238); // xterm 255
/// Приглушённый текст: подписи второго плана, единицы измерения, счётчики.
pub const MUTED: Color32 = Color32::from_rgb(138, 138, 138); // xterm 245
/// Промежуточный текст — между `TEXT` и `MUTED`: пояснения, которые ещё нужно читать.
pub const DIM: Color32 = Color32::from_rgb(158, 158, 158); // xterm 247
/// Подпись невыделенной вкладки: вкладка есть, но она не в фокусе.
pub const TAB_IDLE: Color32 = Color32::from_rgb(118, 118, 118); // xterm 243
/// Подпись вкладки под курсором — светлее невыделенной, но темнее активной.
pub const TAB_HOVER: Color32 = Color32::from_rgb(198, 198, 198); // xterm 251
/// Подпись активной вкладки: максимальная читаемость, вкладка в фокусе.
pub const TAB_ACTIVE: Color32 = Color32::from_rgb(228, 228, 228); // xterm 254

/// Тонкая полупрозрачная линия-разделитель (белая, alpha = 0x17 ≈ 9%).
/// Для едва заметных границ там, где обычная рамка была бы слишком грубой.
pub const LINE: Color32 = Color32::from_rgba_premultiplied(23, 23, 23, 23); // xterm 234

/// Обычная видимая рамка: контур кнопок, полей, границы окон.
pub const BORDER: Color32 = Color32::from_rgb(48, 48, 48); // xterm 236
/// Рамка под курсором — светлее обычной, чтобы граница «ожила» при наведении.
pub const BORDER_HOVER: Color32 = Color32::from_rgb(68, 68, 68); // xterm 238

/// Акцент — светлая заливка главной кнопки (Play) и выделенных элементов.
/// В тёмной теме работает как «инверсный» цвет: светлый фон, тёмный текст.
pub const ACCENT: Color32 = Color32::from_rgb(228, 228, 228); // xterm 254
/// Акцент под курсором: чисто белый, кнопка вспыхивает при наведении.
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(255, 255, 255); // xterm 231
/// Акцент в момент нажатия: чуть темнее обычного — отклик на клик.
pub const ACCENT_PRESSED: Color32 = Color32::from_rgb(198, 198, 198); // xterm 251
/// Текст и иконки на акцентной заливке. Почти чёрный — контраст к светлому фону.
pub const ON_ACCENT: Color32 = Color32::from_rgb(18, 18, 18); // xterm 233

/// Фон выделенного мышью текста (синевато-серый, не яркий, чтобы не резать глаза).
pub const SELECTION: Color32 = Color32::from_rgb(58, 58, 58); // xterm 237

/// Базовый радиус скругления кнопок, меню, полей и окон — 8 px.
pub const RADIUS: u8 = 0;
/// Радиус скругления вкладок — 7 px, чуть меньше базового, чтобы плотнее сидели в ряд.
pub const TAB_RADIUS: u8 = 0;
/// Скругление вкладки: верхние углы скруглены, нижние прямые —
/// вкладка «растёт» из нижней полосы и не отрывается от неё.
pub const TAB_CORNERS: CornerRadius = CornerRadius {
    nw: TAB_RADIUS,
    ne: TAB_RADIUS,
    sw: 0,
    se: 0,
};

/// Собирает `Visuals` из токенов выше: тёмная основа egui,
/// затем заливки, рамки и цвета текста для каждого состояния виджета.
pub fn visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::dark();

    // Фон панелей и окон.
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    // Рамка окна — 1 px обычной границей.
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    // Скругление окон — 10 px, чуть больше радиуса кнопок: окна крупнее, им идёт мягче.
    visuals.window_corner_radius = CornerRadius::same(10);
    // Скругление всплывающих меню.
    visuals.menu_corner_radius = CornerRadius::same(RADIUS);
    // Самый тёмный фон — под полями ввода и скроллами.
    visuals.extreme_bg_color = SUNKEN;
    visuals.text_edit_bg_color = Some(SUNKEN);
    // Фон чередующихся строк и слабых подложек.
    visuals.faint_bg_color = PANEL_LIGHT;
    // Текст перекрыт нашим цветом — виджеты не берут свой от egui.
    visuals.override_text_color = Some(TEXT);
    // Ссылки того же цвета, что и текст: подчёркивание и так их выделяет.
    visuals.hyperlink_color = TEXT;
    // Заливка и обводка выделенного текста.
    visuals.selection.bg_fill = SELECTION;
    visuals.selection.stroke = Stroke::new(1.0, TEXT);
    // Не подсвечивать верхнее окно жирнее остальных.
    visuals.window_highlight_topmost = false;

    let corner = CornerRadius::same(RADIUS);

    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = corner;
    }

    // Состояние покоя у некликабельных элементов: подложки, разделители, заголовки.
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);

    // Обычное состояние кликабельного элемента — пока на него не навели курсор.
    visuals.widgets.inactive.bg_fill = PANEL_LIGHT;
    visuals.widgets.inactive.weak_bg_fill = PANEL_LIGHT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);

    // Курсор над элементом: фон светлее, рамка ярче, текст белый.
    visuals.widgets.hovered.bg_fill = RAISED;
    visuals.widgets.hovered.weak_bg_fill = RAISED;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_HOVER);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);

    // Элемент нажат: фон приглушается обратно — эффект вдавливания.
    visuals.widgets.active.bg_fill = HOVER;
    visuals.widgets.active.weak_bg_fill = HOVER;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, BORDER_HOVER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);

    // Развёрнутый элемент (открытое меню) выглядит как элемент под курсором.
    visuals.widgets.open = visuals.widgets.hovered;

    visuals
}

/// Полный стиль приложения: `Visuals` плюс отступы и размеры, общие для всего
/// интерфейса. Применяется один раз при старте через `set_theme` + `all_styles_mut`.
pub fn style() -> egui::Style {
    let mut style = egui::Style::default();

    style.visuals = visuals();
    // Зазор между соседними элементами по горизонтали и вертикали — 6 px.
    style.spacing.item_spacing = egui::vec2(6.0, 6.0);
    // Внутренние поля кнопки вокруг текста: 12 px по бокам, 5 px сверху и снизу.
    style.spacing.button_padding = egui::vec2(12.0, 5.0);
    // Минимальная высота кликабельной области — 26 px, чтобы попадать мышью.
    style.spacing.interact_size.y = 26.0;
    // Ширина полосы прокрутки — 8 px.
    style.spacing.scroll.bar_width = 8.0;

    style
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_is_dark_and_covers_every_widget_state() {
        let visuals = visuals();

        assert!(visuals.dark_mode);
        assert_eq!(visuals.panel_fill, PANEL);
        assert_eq!(visuals.override_text_color, Some(TEXT));
        assert_eq!(visuals.widgets.inactive.bg_fill, PANEL_LIGHT);
        assert_eq!(visuals.widgets.hovered.bg_fill, RAISED);
        assert_eq!(visuals.widgets.active.bg_fill, HOVER);
        assert_eq!(
            visuals.widgets.hovered.corner_radius,
            CornerRadius::same(RADIUS)
        );
        assert_ne!(
            visuals.widgets.hovered.bg_fill,
            visuals.widgets.inactive.bg_fill
        );
        assert!(visuals.window_fill.r() < 0x20 && visuals.window_fill.g() < 0x20);
    }

    #[test]
    fn the_window_background_is_darker_than_the_panels() {
        assert!(BG.r() < PANEL.r());
        assert!(PANEL.r() < PANEL_LIGHT.r());
        assert!(PANEL_LIGHT.r() < TAB_ACTIVE.r());
    }
}
