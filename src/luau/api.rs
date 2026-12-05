use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Lua, Table, Value as LuaValue, Variadic};

use super::Log;
use super::bytes::Bytes;
use super::decode::decode;
use super::io::{read_bytes, read_file, resolve_path, write_file};

pub(super) fn install(lua: &Lua, logs: &Rc<RefCell<Vec<Log>>>) -> mlua::Result<()> {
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
    lua.globals().set("nodera", nodera)?;

    Ok(())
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
        other => format!("<{}>", other.type_name()),
    }
}
