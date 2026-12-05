use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Lua, Value as LuaValue, Variadic};

use super::Log;
use super::bytes::Bytes;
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
    lua.globals().set("nodera", nodera)?;

    Ok(())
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
