use std::sync::Arc;

use mlua::{Lua, Value as LuaValue};

use super::Bytes;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Nil,
    Bool(bool),
    Number(f64),
    Text(String),
    Bytes(Arc<Vec<u8>>),
}

impl Value {
    pub(super) fn from_lua(value: &LuaValue) -> Self {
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
        })
    }
}
