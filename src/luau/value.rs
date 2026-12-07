use std::sync::Arc;

use mlua::{Lua, Table, Value as LuaValue};

use super::Bytes;

const MAX_DEPTH: u8 = 6;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Nil,
    Bool(bool),
    Number(f64),
    Text(String),
    Bytes(Arc<Vec<u8>>),
    List(Arc<Vec<Value>>),
}

impl Value {
    pub(super) fn from_lua(value: &LuaValue) -> Self {
        Self::from_lua_at(value, 0)
    }

    fn from_lua_at(value: &LuaValue, depth: u8) -> Self {
        match value {
            LuaValue::Nil => Value::Nil,
            LuaValue::Boolean(value) => Value::Bool(*value),
            LuaValue::Integer(value) => Value::Number(*value as f64),
            LuaValue::Number(value) => Value::Number(*value),
            LuaValue::String(value) => Value::Text(value.to_string_lossy()),
            LuaValue::UserData(data) => match data.borrow::<Bytes>() {
                Ok(bytes) => Value::Bytes(Arc::clone(&bytes.0)),
                Err(_) => Value::Text(format!("<{}>", value.type_name())),
            },
            LuaValue::Table(table) => match list_of(table, depth) {
                Some(items) => Value::List(Arc::new(items)),
                None => Value::Text(format!("<{}>", value.type_name())),
            },
            other => Value::Text(format!("<{}>", other.type_name())),
        }
    }

    pub(super) fn to_lua(&self, lua: &Lua) -> mlua::Result<LuaValue> {
        Ok(match self {
            Value::Nil => LuaValue::Nil,
            Value::Bool(value) => LuaValue::Boolean(*value),
            Value::Number(value) => LuaValue::Number(*value),
            Value::Text(value) => LuaValue::String(lua.create_string(value)?),
            Value::Bytes(value) => {
                LuaValue::UserData(lua.create_userdata(Bytes(Arc::clone(value)))?)
            }
            Value::List(items) => {
                let table = lua.create_table()?;

                for (index, item) in items.iter().enumerate() {
                    table.set(index + 1, item.to_lua(lua)?)?;
                }

                LuaValue::Table(table)
            }
        })
    }

    pub fn text(&self) -> String {
        match self {
            Value::Nil => String::new(),
            Value::Bool(value) => value.to_string(),
            Value::Number(value) => value.to_string(),
            Value::Text(value) => value.clone(),
            Value::Bytes(value) => format!("{} bytes", value.len()),
            Value::List(items) => items
                .iter()
                .map(item_text)
                .collect::<Vec<_>>()
                .join(", "),
        }
    }
}

pub(super) fn number_of(value: &LuaValue) -> Option<f64> {
    match value {
        LuaValue::Integer(value) => Some(*value as f64),
        LuaValue::Number(value) => Some(*value),
        _ => None,
    }
}

fn item_text(value: &Value) -> String {    match value {
        Value::List(_) => value.text(),
        Value::Bytes(data) => format!("{} bytes", data.len()),
        Value::Text(text) => text.clone(),
        Value::Nil => String::new(),
        other => other.text(),
    }
}

fn list_of(table: &Table, depth: u8) -> Option<Vec<Value>> {
    if depth >= MAX_DEPTH {
        return None;
    }

    let mut items = Vec::new();

    for pair in table.clone().pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair.ok()?;

        match key {
            LuaValue::Integer(index) if index >= 1 => {
                if index as usize != items.len() + 1 {
                    return None;
                }

                items.push(Value::from_lua_at(&value, depth + 1));
            }
            LuaValue::Number(index) if index >= 1.0 && index.fract() == 0.0 => {
                if index as usize != items.len() + 1 {
                    return None;
                }

                items.push(Value::from_lua_at(&value, depth + 1));
            }
            _ => return None,
        }
    }

    Some(items)
}