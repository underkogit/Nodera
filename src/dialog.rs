use std::fs;
use std::path::{Path, PathBuf};

use crate::project::EXTENSION;

pub const PROJECT_DIR: &str = "projects";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Open,
    Save,
}

pub enum Outcome {
    Pending,
    Accepted { purpose: Purpose, path: PathBuf },
    Cancelled,
}

pub struct Dialog {
    purpose: Purpose,
    path: String,
    error: Option<String>,
    files: Vec<String>,
    visible: bool,
}

impl Dialog {
    pub fn open() -> Self {
        Self::new(Purpose::Open)
    }

    pub fn save() -> Self {
        Self::new(Purpose::Save)
    }

    fn new(purpose: Purpose) -> Self {
        Self {
            purpose,
            path: default_path().display().to_string(),
            error: None,
            files: list_projects(),
            visible: true,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Outcome {
        if !self.visible {
            return Outcome::Cancelled;
        }

        let title = match self.purpose {
            Purpose::Open => "Открыть проект",
            Purpose::Save => "Сохранить проект",
        };
        let action = match self.purpose {
            Purpose::Open => "Открыть",
            Purpose::Save => "Сохранить",
        };

        let mut visible = self.visible;
        let mut confirmed = false;
        let mut cancelled = false;
        let mut picked: Option<String> = None;

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .open(&mut visible)
            .show(ctx, |ui| {
                ui.label("Путь к файлу:");
                let edit =
                    egui::TextEdit::singleline(&mut self.path).desired_width(420.0).hint_text(
                        format!("{PROJECT_DIR}/project.{EXTENSION}"),
                    );
                let response = ui.add(edit);

                if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    confirmed = true;
                }

                if !self.files.is_empty() {
                    ui.separator();
                    ui.label("Файлы проектов:");

                    for file in self.files.clone() {
                        if ui
                            .selectable_label(self.path == file, file.clone())
                            .clicked()
                        {
                            picked = Some(file);
                        }
                    }
                }

                if let Some(error) = &self.error {
                    ui.colored_label(egui::Color32::from_rgb(235, 140, 120), error);
                }

                ui.separator();
                ui.horizontal(|ui| {
                    if crate::ui::button(ui, action, false).clicked() {
                        confirmed = true;
                    }

                    if crate::ui::button(ui, "Отмена", false).clicked() {
                        cancelled = true;
                    }
                });
            });

        if cancelled {
            visible = false;
        }

        self.visible = visible;

        if let Some(file) = picked {
            self.path = file;
            self.error = None;
        }

        if !visible {
            return Outcome::Cancelled;
        }

        if !confirmed {
            return Outcome::Pending;
        }

        match self.accept() {
            Ok(path) => Outcome::Accepted {
                purpose: self.purpose,
                path,
            },
            Err(error) => {
                self.error = Some(error);
                Outcome::Pending
            }
        }
    }

    fn accept(&self) -> Result<PathBuf, String> {
        let raw = self.path.trim();
        if raw.is_empty() {
            return Err("путь пуст".to_owned());
        }

        let mut path = PathBuf::from(raw);
        if path.extension().is_none_or(|extension| extension != EXTENSION) {
            path.set_extension(EXTENSION);
        }

        match self.purpose {
            Purpose::Open if !path.is_file() => Err(format!("файл не найден: {}", path.display())),
            _ => Ok(path),
        }
    }
}

pub fn default_path() -> PathBuf {
    Path::new(PROJECT_DIR).join(format!("project.{EXTENSION}"))
}

fn list_projects() -> Vec<String> {
    let Ok(entries) = fs::read_dir(PROJECT_DIR) else {
        return Vec::new();
    };

    let mut files: Vec<String> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == EXTENSION))
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .collect();

    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dialog_normalizes_the_path_and_checks_it() {
        let mut save = Dialog::save();
        save.path = "projects/demo".to_owned();
        assert_eq!(
            save.accept().expect("save path"),
            PathBuf::from(format!("projects/demo.{EXTENSION}"))
        );

        save.path = "  ".to_owned();
        assert!(save.accept().is_err());

        let mut open = Dialog::open();
        open.path = format!("projects/missing.{EXTENSION}");
        let error = open.accept().expect_err("нет файла");
        assert!(error.contains("не найден"), "{error}");

        open.path = format!("projects/real.{EXTENSION}");
        fs::create_dir_all(PROJECT_DIR).expect("каталог");
        fs::write(&open.path, "nodera|1\n").expect("файл");
        assert_eq!(open.accept().expect("файл есть"), PathBuf::from(open.path.clone()));

        let _ = fs::remove_file(&open.path);
    }
}
