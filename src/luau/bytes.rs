use std::sync::Arc;

use mlua::{MetaMethod, UserData, UserDataMethods, Value as LuaValue};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bytes(pub Arc<Vec<u8>>);

impl Bytes {
    pub fn new(data: Vec<u8>) -> Self {
        Self(Arc::new(data))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl UserData for Bytes {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Len, |_, this, ()| Ok(this.len()));
        methods.add_meta_method(MetaMethod::Index, |_, this, key: LuaValue| {
            Ok(index_of(this, &key))
        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("<bytes:{}>", this.len()))
        });
    }
}

fn index_of(bytes: &Bytes, key: &LuaValue) -> LuaValue {
    let index = match key {
        LuaValue::Integer(index) => *index,
        LuaValue::Number(index) => *index as i64,
        LuaValue::String(name) => {
            return size_of(bytes, &name.to_string_lossy())
                .map_or(LuaValue::Nil, |size| LuaValue::Integer(size as i64));
        }
        _ => return LuaValue::Nil,
    };

    byte_at(bytes, index).map_or(LuaValue::Nil, |byte| LuaValue::Integer(byte as i64))
}

fn size_of(bytes: &Bytes, name: &str) -> Option<usize> {
    matches!(name, "size" | "count" | "len" | "length").then(|| bytes.len())
}

fn byte_at(bytes: &Bytes, index: i64) -> Option<u8> {
    if index < 1 {
        return None;
    }

    bytes.0.get(index as usize - 1).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mlua::Lua;

    #[test]
    fn a_byte_array_indexes_from_one() {
        let bytes = Bytes::new(vec![7, 8, 9]);

        assert_eq!(bytes.len(), 3);
        assert_eq!(byte_at(&bytes, 1), Some(7));
        assert_eq!(byte_at(&bytes, 3), Some(9));
        assert_eq!(byte_at(&bytes, 0), None);
        assert_eq!(byte_at(&bytes, 4), None);
        assert_eq!(size_of(&bytes, "size"), Some(3));
        assert_eq!(size_of(&bytes, "count"), Some(3));
        assert_eq!(size_of(&bytes, "nope"), None);
        assert_eq!(bytes.0.as_slice(), &[7, 8, 9]);
    }

    #[test]
    fn the_lua_view_exposes_bytes_and_a_size() {
        let lua = Lua::new();
        let value = lua
            .create_userdata(Bytes::new(vec![4, 5, 6]))
            .expect("userdata");
        lua.globals().set("data", value).expect("global");

        let first: i64 = lua.load("data[1]").eval().expect("first");
        let size: i64 = lua.load("data.size").eval().expect("size");
        let counted: i64 = lua.load("#data").eval().expect("length");
        let missing: LuaValue = lua.load("data[9]").eval().expect("missing");
        let text: String = lua.load("tostring(data)").eval().expect("text");

        assert_eq!(first, 4);
        assert_eq!(size, 3);
        assert_eq!(counted, 3);
        assert!(matches!(missing, LuaValue::Nil));
        assert_eq!(text, "<bytes:3>");
    }
}
