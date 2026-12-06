use std::path::{Path, PathBuf};

use rust_i18n::t;

use crate::composite::EXTENSION as NODE_EXTENSION;
use crate::project::EXTENSION;

pub const PROJECT_DIR: &str = "projects";
pub const NODE_DIR: &str = "nodes/group";

pub fn project_directory() -> PathBuf {
    directory(PROJECT_DIR)
}

pub fn node_directory() -> PathBuf {
    directory(NODE_DIR)
}

fn directory(relative: &str) -> PathBuf {
    let relative = Path::new(relative);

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

    Some(with_extension(picked, EXTENSION))
}

pub fn pick_node_target() -> Option<PathBuf> {
    let picked = rfd::FileDialog::new()
        .set_title(t!("dialog.save_node").to_string())
        .add_filter(t!("dialog.node_filter").to_string(), &[NODE_EXTENSION])
        .set_directory(node_directory())
        .set_file_name(format!("my_node.{NODE_EXTENSION}"))
        .save_file()?;

    Some(with_extension(picked, NODE_EXTENSION))
}

pub fn pick_source() -> Option<PathBuf> {
    rfd::FileDialog::new().pick_file()
}

pub fn pick_target() -> Option<PathBuf> {
    rfd::FileDialog::new().save_file()
}

pub fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    let mut path = path;

    if path.extension().is_none_or(|found| found != extension) {
        path.set_extension(extension);
    }

    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_target_always_carries_the_extension() {
        assert!(with_extension(PathBuf::from("a/b"), EXTENSION)
            .to_string_lossy()
            .ends_with("b.nodera"));
        assert!(with_extension(PathBuf::from("a/b.txt"), EXTENSION)
            .to_string_lossy()
            .ends_with("b.nodera"));
        assert!(with_extension(PathBuf::from("a/b.nodera"), EXTENSION)
            .to_string_lossy()
            .ends_with("b.nodera"));
        assert!(with_extension(PathBuf::from("a/b.nodera"), NODE_EXTENSION)
            .to_string_lossy()
            .ends_with("b.node"));
    }

    #[test]
    fn the_dialog_starts_in_an_absolute_directory() {
        let directory = project_directory();

        assert!(directory.is_absolute(), "{}", directory.display());
        assert!(directory.ends_with(PROJECT_DIR), "{}", directory.display());

        let nodes = node_directory();

        assert!(nodes.is_absolute(), "{}", nodes.display());
    }
}
