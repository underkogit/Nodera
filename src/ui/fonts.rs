const CANDIDATES: [&str; 3] = [
    "C:/Windows/Fonts/segoeui.ttf",
    "C:/Windows/Fonts/tahoma.ttf",
    "C:/Windows/Fonts/arial.ttf",
];

const NAME: &str = "windows-ui";

pub fn install(ctx: &egui::Context) {
    let Some(data) = CANDIDATES.iter().find_map(|path| std::fs::read(path).ok()) else {
        return;
    };

    ctx.add_font(egui::FontInsert::new(
        NAME,
        egui::FontData::from_owned(data),
        vec![egui::InsertFontFamily {
            family: egui::FontFamily::Proportional,
            priority: egui::FontPriority::Highest,
        }],
    ));
}
