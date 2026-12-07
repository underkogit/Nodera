use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use mlua::{Function, Table};

use super::LuauEngine;
use crate::graph::Port;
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
        let inputs = ports(&table, "inputs")?;
        let outputs = ports(&table, "outputs")?;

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
            container: field::<bool>(&table, "container")?.unwrap_or(false),
            help: field::<String>(&table, "help")?.unwrap_or_default(),
            script: Some(path.to_path_buf()),
            composite: None,
        };

        Ok((spec, script))
    }
}

pub(super) fn field<T: mlua::FromLua>(table: &Table, key: &str) -> Result<Option<T>, String> {
    table
        .get::<Option<T>>(key)
        .map_err(|error| format!("{key}: {error}"))
}

fn ports(table: &Table, key: &str) -> Result<Vec<Port>, String> {
    let Some(list) = field::<Table>(table, key)? else {
        return Ok(Vec::new());
    };

    let mut ports = Vec::new();

    for entry in list.sequence_values::<mlua::Value>() {
        match entry.map_err(|error| format!("{key}: {error}"))? {
            mlua::Value::String(name) => ports.push(Port::new(name.to_string_lossy())),
            mlua::Value::Table(port) => {
                let positional = |index: usize| port.get::<Option<String>>(index).ok().flatten();

                ports.push(Port::typed(
                    field::<String>(&port, "name")?
                        .or_else(|| positional(1))
                        .unwrap_or_default(),
                    field::<String>(&port, "type")?
                        .or_else(|| positional(2))
                        .unwrap_or_default(),
                ));
            }
            _ => {}
        }
    }

    if ports.is_empty() && !list.is_empty() {
        return Err(format!(
            "{key}: expected a list like {{ \"a\", \"b\" }} or {{ {{ \"a\", \"number\" }} }}"
        ));
    }

    Ok(ports)
}

const MAX_DEPTH: u8 = 8;

pub(super) fn script_files(root: &Path) -> Vec<PathBuf> {
    files_with(root, "luau")
}

pub(super) fn composite_files(root: &Path) -> Vec<PathBuf> {
    files_with(root, crate::composite::EXTENSION)
}

fn files_with(root: &Path, extension: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect(root, 0, extension, &mut files);
    files.sort();
    files
}

fn collect(dir: &Path, depth: u8, extension: &str, files: &mut Vec<PathBuf>) {
    if depth > MAX_DEPTH {
        return;
    }

    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            collect(&path, depth + 1, extension, files);
        } else if path.extension().is_some_and(|found| found == extension) {
            files.push(absolute(path));
        }
    }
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
