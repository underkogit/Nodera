use std::path::{Path, PathBuf};

use rust_i18n::t;

use crate::project::EXTENSION;

pub const PROJECT_DIR: &str = "projects";

pub fn project_directory() -> PathBuf {
    let relative = Path::new(PROJECT_DIR);

    match std::fs::canonicalize(relative) {
        Ok(path) => path,
        Err(_) => std::env::current_dir()
            .map(|current| current.join(relative))
            .unwrap_or_else(|_| relative.to_path_buf()),
    }
}

pub fn pick_project() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(t!("dialog.open_project").to_string())
        .add_filter(t!("dialog.project_filter").to_string(), &[EXTENSION])
        .set_directory(project_directory())
        .pick_file()
}

pub fn pick_project_target() -> Option<PathBuf> {
    let picked = rfd::FileDialog::new()
        .set_title(t!("dialog.save_project").to_string())
        .add_filter(t!("dialog.project_filter").to_string(), &[EXTENSION])
        .set_directory(project_directory())
        .set_file_name(format!("project.{EXTENSION}"))
        .save_file()?;

    Some(with_extension(picked))
}

pub fn pick_source() -> Option<PathBuf> {
    rfd::FileDialog::new().pick_file()
}

pub fn pick_target() -> Option<PathBuf> {
    rfd::FileDialog::new().save_file()
}

pub fn with_extension(path: PathBuf) -> PathBuf {
    let mut path = path;

    if path.extension().is_none_or(|extension| extension != EXTENSION) {
        path.set_extension(EXTENSION);
    }

    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_target_always_carries_the_extension() {
        assert!(with_extension(PathBuf::from("a/b"))
            .to_string_lossy()
            .ends_with("b.nodera"));
        assert!(with_extension(PathBuf::from("a/b.txt"))
            .to_string_lossy()
            .ends_with("b.nodera"));
        assert!(with_extension(PathBuf::from("a/b.nodera"))
            .to_string_lossy()
            .ends_with("b.nodera"));
    }

    #[test]
    fn the_dialog_starts_in_an_absolute_directory() {
        let directory = project_directory();

        assert!(directory.is_absolute(), "{}", directory.display());
        assert!(directory.ends_with(PROJECT_DIR), "{}", directory.display());
    }
}
