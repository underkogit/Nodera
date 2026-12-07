use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mlua::{Lua, Table, Value as LuaValue, Variadic};

use super::Log;
use super::bytes::Bytes;
use super::decode::decode;
use super::http;
use super::io::{
    list_dir, make_dir, read_bytes, read_file, read_lines, remove_dir, remove_file, resolve_path,
    search, write_file,
};
use super::list;
use super::native;
use super::process::Processes;
use super::regex;
use super::value::Value;

pub(super) fn install(
    lua: &Lua,
    logs: &Rc<RefCell<Vec<Log>>>,
    clock: &Arc<AtomicU64>,
    processes: &Processes,
) -> mlua::Result<()> {
    let budget = Arc::clone(clock);
    let sink = Rc::clone(logs);
    let print = lua.create_function(move |_, args: Variadic<LuaValue>| {
        let text = args.iter().map(value_text).collect::<Vec<_>>().join(" ");
        let mut logs = sink.borrow_mut();
        logs.push(Log { text, error: false });
        super::trim_logs(&mut logs);

        Ok(())
    })?;
    lua.globals().set("print", print)?;

    let nodera = lua.create_table()?;
    nodera.set(
        "read_file",
        lua.create_function(|_, path: String| Ok(read_file(&path)))?,
    )?;
    nodera.set(
        "read_lines",
        lua.create_function(|lua, (path, options): (String, Option<Table>)| {
            let trim = flag(&options, "trim");
            let skip_empty = flag(&options, "skip_empty");
            list_output(lua, read_lines(&path, trim, skip_empty))
        })?,
    )?;
    nodera.set(
        "read_bytes",
        lua.create_function(|lua, path: String| {
            let (bytes, error) = read_bytes(&path);
            let value = match bytes {
                Some(bytes) => LuaValue::UserData(lua.create_userdata(Bytes::new(bytes))?),
                None => LuaValue::Nil,
            };

            Ok((value, error))
        })?,
    )?;
    nodera.set(
        "write_file",
        lua.create_function(|_, (path, text): (String, String)| {
            Ok(write_file(&path, &text))
        })?,
    )?;
    nodera.set(
        "file_exists",
        lua.create_function(|_, path: String| {
            Ok(resolve_path(&path).is_ok_and(|full| full.exists()))
        })?,
    )?;
    nodera.set(
        "list_dir",
        lua.create_function(|lua, path: String| list_output(lua, list_dir(&path)))?,
    )?;
    nodera.set(
        "search",
        lua.create_function(|lua, (root, pattern): (String, String)| {
            list_output(lua, search(&root, &pattern))
        })?,
    )?;
    nodera.set(
        "make_dir",
        lua.create_function(|lua, path: String| flag_output(lua, make_dir(&path)))?,
    )?;
    nodera.set(
        "remove_file",
        lua.create_function(|lua, path: String| flag_output(lua, remove_file(&path)))?,
    )?;
    nodera.set(
        "remove_dir",
        lua.create_function(|lua, path: String| flag_output(lua, remove_dir(&path)))?,
    )?;
    nodera.set(
        "bytes",
        lua.create_function(|lua, value: LuaValue| {
            let data = match &value {
                LuaValue::UserData(data) => data
                    .borrow::<Bytes>()
                    .ok()
                    .map(|bytes| bytes.0.as_ref().clone()),
                LuaValue::String(text) => Some(text.as_bytes().to_vec()),
                LuaValue::Table(table) => Some(table_bytes(table)),
                _ => None,
            };

            Ok(match data {
                Some(data) => (
                    LuaValue::UserData(lua.create_userdata(Bytes::new(data))?),
                    LuaValue::Nil,
                ),
                None => (
                    LuaValue::Nil,
                    LuaValue::String(
                        lua.create_string("expected a table of numbers, a string or bytes")?,
                    ),
                ),
            })
        })?,
    )?;
    nodera.set(
        "decode",
        lua.create_function(|lua, (data, format): (LuaValue, Option<String>)| {
            let bytes = match &data {
                LuaValue::UserData(data) => {
                    data.borrow::<Bytes>().ok().map(|bytes| bytes.0.clone())
                }
                LuaValue::String(text) => Some(std::sync::Arc::new(text.as_bytes().to_vec())),
                _ => None,
            };

            let Some(bytes) = bytes else {
                return Ok((
                    LuaValue::Nil,
                    LuaValue::String(lua.create_string("no bytes")?),
                ));
            };

            let format = format.unwrap_or_else(|| "auto".to_owned());

            Ok(match decode(&bytes, &format) {
                Ok(text) => (LuaValue::String(lua.create_string(text)?), LuaValue::Nil),
                Err(error) => (LuaValue::Nil, LuaValue::String(lua.create_string(error)?)),
            })
        })?,
    )?;
    nodera.set(
        "regex_match",
        lua.create_function(|lua, (pattern, text): (String, String)| {
            match regex::find(&pattern, &text) {
                Ok((found, start)) => {
                    let table = lua.create_table()?;
                    table.set("match", found)?;
                    table.set("start", start)?;
                    Ok((LuaValue::Table(table), LuaValue::Nil))
                }
                Err(error) => Ok((LuaValue::Nil, LuaValue::String(lua.create_string(error)?))),
            }
        })?,
    )?;
    nodera.set(
        "regex_find_all",
        lua.create_function(|lua, (pattern, text): (String, String)| {
            Ok(match regex::find_all(&pattern, &text) {
                Ok(found) => (
                    LuaValue::Table(strings(lua, &found)?),
                    LuaValue::Nil,
                ),
                Err(error) => (LuaValue::Nil, LuaValue::String(lua.create_string(error)?)),
            })
        })?,
    )?;
    nodera.set(
        "regex_replace",
        lua.create_function(|lua, (pattern, text, replacement): (String, String, String)| {
            Ok(match regex::replace(&pattern, &text, &replacement) {
                Ok((result, count)) => (
                    LuaValue::String(lua.create_string(result)?),
                    LuaValue::Integer(count as i64),
                    LuaValue::Nil,
                ),
                Err(error) => (
                    LuaValue::Nil,
                    LuaValue::Integer(0),
                    LuaValue::String(lua.create_string(error)?),
                ),
            })
        })?,
    )?;
    nodera.set(
        "regex_split",
        lua.create_function(|lua, (pattern, text): (String, String)| {
            Ok(match regex::split(&pattern, &text) {
                Ok(parts) => (LuaValue::Table(strings(lua, &parts)?), LuaValue::Nil),
                Err(error) => (LuaValue::Nil, LuaValue::String(lua.create_string(error)?)),
            })
        })?,
    )?;
    nodera.set(
        "to_list",
        lua.create_function(|lua, (value, separator): (LuaValue, Option<String>)| {
            let separator = separator.unwrap_or_else(|| ",".to_owned());
            let items = list_items(lua, value, &separator)?;
            let table = lua.create_table()?;

            for (index, item) in items.iter().enumerate() {
                table.set(index + 1, item.clone())?;
            }

            Ok(LuaValue::Table(table))
        })?,
    )?;
    nodera.set(
        "http",
        lua.create_function(
            move |lua, (method, url, headers, body, timeout): (
                String,
                String,
                Option<Table>,
                Option<String>,
                Option<f64>,
            )| {
                let headers = header_pairs(headers);
                let timeout = timeout.unwrap_or_default().max(0.0) as u64;
                let reply = http::request(&method, &url, &headers, body.as_deref(), timeout);
                budget.store(super::now_ms() + super::SCRIPT_BUDGET_MS, Ordering::Relaxed);
                let table = lua.create_table()?;
                table.set("status", reply.status)?;
                table.set("body", reply.body)?;
                table.set("error", reply.error)?;
                Ok(LuaValue::Table(table))
            },
        )?,
    )?;
    lua.globals().set("nodera", nodera.clone())?;

    list::install(lua, &nodera)?;
    native::install(lua, &nodera, clock)?;
    super::process::install(lua, &nodera, processes)?;

    Ok(())
}

fn flag(options: &Option<Table>, key: &str) -> bool {
    options
        .as_ref()
        .and_then(|options| options.get::<Option<bool>>(key).ok().flatten())
        .unwrap_or(false)
}

fn list_output(lua: &Lua, (names, error): (Option<Vec<String>>, Option<String>)) -> mlua::Result<(LuaValue, LuaValue)> {
    match (names, error) {
        (Some(names), _) => Ok((LuaValue::Table(strings(lua, &names)?), LuaValue::Nil)),
        (None, error) => Ok((LuaValue::Nil, LuaValue::String(lua.create_string(error.unwrap_or_default())?))),
    }
}

fn flag_output(lua: &Lua, (ok, error): (Option<bool>, Option<String>)) -> mlua::Result<(LuaValue, LuaValue)> {
    match (ok, error) {
        (Some(value), _) => Ok((LuaValue::Boolean(value), LuaValue::Nil)),
        (None, error) => Ok((LuaValue::Nil, LuaValue::String(lua.create_string(error.unwrap_or_default())?))),
    }
}

fn strings(lua: &Lua, items: &[String]) -> mlua::Result<Table> {
    let table = lua.create_table()?;

    for (index, item) in items.iter().enumerate() {
        table.set(index + 1, item.as_str())?;
    }

    Ok(table)
}

fn list_items(lua: &Lua, value: LuaValue, separator: &str) -> mlua::Result<Vec<LuaValue>> {
    match value {
        LuaValue::Table(table) => Ok(table
            .sequence_values::<LuaValue>()
            .filter_map(Result::ok)
            .collect()),
        LuaValue::Nil => Ok(Vec::new()),
        LuaValue::String(text) => split_plain(lua, &text.to_string_lossy(), separator),
        other => Ok(vec![other]),
    }
}

fn split_plain(lua: &Lua, text: &str, separator: &str) -> mlua::Result<Vec<LuaValue>> {
    if separator.is_empty() {
        return Ok(vec![LuaValue::String(lua.create_string(text)?)]);
    }

    text.split(separator)
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| scalar(lua, part))
        .collect()
}

fn scalar(lua: &Lua, part: &str) -> mlua::Result<LuaValue> {
    match part {
        "true" => return Ok(LuaValue::Boolean(true)),
        "false" => return Ok(LuaValue::Boolean(false)),
        _ => {}
    }

    if let Ok(number) = part.parse::<i64>() {
        return Ok(LuaValue::Integer(number));
    }

    if let Ok(number) = part.parse::<f64>()
        && number.is_finite()
    {
        return Ok(LuaValue::Number(number));
    }

    Ok(LuaValue::String(lua.create_string(part)?))
}

fn header_pairs(headers: Option<Table>) -> Vec<(String, String)> {
    let Some(headers) = headers else {
        return Vec::new();
    };

    headers
        .clone()
        .pairs::<String, String>()
        .filter_map(Result::ok)
        .collect()
}

fn table_bytes(table: &Table) -> Vec<u8> {
    table
        .clone()
        .sequence_values::<f64>()
        .filter_map(Result::ok)
        .map(|value| value.clamp(0.0, 255.0) as u8)
        .collect()
}

fn value_text(value: &LuaValue) -> String {
    match value {
        LuaValue::Nil => "nil".to_owned(),
        LuaValue::Boolean(value) => value.to_string(),
        LuaValue::Integer(value) => value.to_string(),
        LuaValue::Number(value) => value.to_string(),
        LuaValue::String(value) => value.to_string_lossy(),
        LuaValue::Table(_) => Value::from_lua(value).text(),
        other => format!("<{}>", other.type_name()),
    }
}