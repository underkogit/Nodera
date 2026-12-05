use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use mlua::{Function, Table};

use super::LuauEngine;
use crate::nodes::KindSpec;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
}

impl Stamp {
    pub(super) fn read(path: &Path) -> Option<Self> {
        let meta = fs::metadata(path).ok()?;
        Some(Self {
            modified: meta.modified().ok(),
            len: meta.len(),
        })
    }
}

pub(super) struct Script {
    pub(super) init: Option<Function>,
    pub(super) evaluate: Option<Function>,
    pub(super) ui: Option<Function>,
}

impl LuauEngine {
    pub(super) fn load_script(&self, path: &Path) -> Result<(KindSpec, Script), String> {
        let source = fs::read_to_string(path).map_err(|error| format!("{error}"))?;
        let label = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("script")
            .to_owned();

        let table: Table = self
            .lua
            .load(&source)
            .set_name(label)
            .eval()
            .map_err(|error| error.to_string())?;

        let name = field::<String>(&table, "name")?.unwrap_or_else(|| file_stem(path));
        let category = field::<String>(&table, "category")?.unwrap_or_else(|| "Lua".to_owned());
        let inputs = field::<Vec<String>>(&table, "inputs")?.unwrap_or_default();
        let outputs = field::<Vec<String>>(&table, "outputs")?.unwrap_or_default();

        let script = Script {
            init: field::<Function>(&table, "init")?,
            evaluate: field::<Function>(&table, "evaluate")?,
            ui: field::<Function>(&table, "ui")?,
        };

        let spec = KindSpec {
            name,
            category,
            inputs,
            outputs,
            script: Some(path.to_path_buf()),
        };

        Ok((spec, script))
    }
}

pub(super) fn field<T: mlua::FromLua>(table: &Table, key: &str) -> Result<Option<T>, String> {
    table
        .get::<Option<T>>(key)
        .map_err(|error| format!("{key}: {error}"))
}

pub(super) fn script_files(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };

    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "luau"))
        .map(absolute)
        .collect();

    files.sort();
    files
}

fn absolute(path: PathBuf) -> PathBuf {
    if path.is_absolute() {
        return path;
    }

    std::env::current_dir()
        .map(|cwd| cwd.join(&path))
        .unwrap_or(path)
}

pub(super) fn file_stem(path: &Path) -> String {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("script")
        .to_owned()
}
