use std::sync::Arc;

use mlua::{Table, Value as LuaValue};

use crate::luau::Bytes;

pub const GAP: f64 = 4.0;
pub const PAD: f64 = 6.0;
pub const DEFAULT_TEXT_SIZE: f64 = 13.0;
pub const DEFAULT_IMAGE_HEIGHT: f64 = 48.0;
pub const DEFAULT_SPACER: f64 = 8.0;
pub const BAR_HEIGHT: f64 = 10.0;
pub const INPUT_HEIGHT: f64 = 20.0;
pub const UNKNOWN_HEIGHT: f64 = 16.0;
pub const FILE_BUTTON_WIDTH: f64 = 26.0;

const LINE_SPACING: f64 = 1.35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileMode {
    Open,
    Save,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ImageSource {
    Path(String),
    Bytes(Arc<Vec<u8>>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Element {
    Text {
        value: String,
        size: f64,
        color: Option<[u8; 3]>,
    },
    Bar {
        value: f64,
    },
    Separator,
    Spacer {
        height: f64,
    },
    Image {
        source: ImageSource,
        height: f64,
        width: Option<f64>,
    },
    Row {
        children: Vec<Element>,
    },
    Column {
        children: Vec<Element>,
    },
    TextInput {
        key: String,
        value: String,
    },
    NumberInput {
        key: String,
        value: String,
    },
    FileInput {
        key: String,
        value: String,
        mode: FileMode,
    },
    Select {
        key: String,
        value: String,
        options: Vec<String>,
    },
    Toggle {
        key: String,
        value: bool,
    },
    Unknown {
        kind: String,
    },
}

impl Element {
    pub fn height(&self) -> f64 {
        match self {
            Self::Text { size, .. } => size * LINE_SPACING,
            Self::Bar { .. } => BAR_HEIGHT,
            Self::Separator => 1.0,
            Self::Spacer { height } => *height,
            Self::Image { height, .. } => *height,
            Self::Row { children } => children.iter().map(Self::height).fold(0.0, f64::max),
            Self::Column { children } => stack_height(children),
            Self::TextInput { .. }
            | Self::NumberInput { .. }
            | Self::FileInput { .. }
            | Self::Select { .. }
            | Self::Toggle { .. } => INPUT_HEIGHT,
            Self::Unknown { .. } => UNKNOWN_HEIGHT,
        }
    }
}

pub fn height(elements: &[Element]) -> f64 {
    if elements.is_empty() {
        return 0.0;
    }

    PAD * 2.0 + stack_height(elements)
}

fn stack_height(elements: &[Element]) -> f64 {
    let total: f64 = elements.iter().map(Element::height).sum();
    total + GAP * elements.len().saturating_sub(1) as f64
}

pub fn list_from_lua(value: &LuaValue) -> Vec<Element> {
    match value {
        LuaValue::Table(table) if is_element(table) => vec![from_table(table)],
        LuaValue::Table(table) => table
            .clone()
            .sequence_values::<LuaValue>()
            .filter_map(Result::ok)
            .map(|value| from_lua(&value))
            .collect(),
        LuaValue::Nil => Vec::new(),
        other => vec![from_lua(other)],
    }
}

pub fn from_lua(value: &LuaValue) -> Element {
    match value {
        LuaValue::Table(table) => from_table(table),
        other => Element::Text {
            value: lua_text(other),
            size: DEFAULT_TEXT_SIZE,
            color: None,
        },
    }
}

fn from_table(table: &Table) -> Element {
    let kind = table
        .get::<Option<String>>("type")
        .ok()
        .flatten()
        .unwrap_or_default();

    match kind.as_str() {
        "text" => Element::Text {
            value: table
                .get::<Option<LuaValue>>("value")
                .ok()
                .flatten()
                .map(|value| lua_text(&value))
                .unwrap_or_default(),
            size: number(table, "size").unwrap_or(DEFAULT_TEXT_SIZE),
            color: string(table, "color").and_then(|text| parse_color(&text)),
        },
        "bar" => Element::Bar {
            value: number(table, "value").unwrap_or(0.0).clamp(0.0, 1.0),
        },
        "separator" => Element::Separator,
        "spacer" => Element::Spacer {
            height: number(table, "height").unwrap_or(DEFAULT_SPACER),
        },
        "image" => Element::Image {
            source: image_source(table),
            height: number(table, "height").unwrap_or(DEFAULT_IMAGE_HEIGHT),
            width: number(table, "width"),
        },
        "row" => Element::Row {
            children: children(table),
        },
        "column" => Element::Column {
            children: children(table),
        },
        "text_input" => Element::TextInput {
            key: string(table, "key").unwrap_or_default(),
            value: text_of(table, "value"),
        },
        "number_input" => Element::NumberInput {
            key: string(table, "key").unwrap_or_default(),
            value: text_of(table, "value"),
        },
        "file_input" => Element::FileInput {
            key: string(table, "key").unwrap_or_default(),
            value: text_of(table, "value"),
            mode: match string(table, "mode").as_deref() {
                Some("save") => FileMode::Save,
                _ => FileMode::Open,
            },
        },
        "select" => Element::Select {
            key: string(table, "key").unwrap_or_default(),
            value: text_of(table, "value"),
            options: options(table),
        },
        "toggle" => Element::Toggle {
            key: string(table, "key").unwrap_or_default(),
            value: flag(table, "value"),
        },
        other => Element::Unknown {
            kind: other.to_owned(),
        },
    }
}

fn image_source(table: &Table) -> ImageSource {
    let bytes = table
        .get::<Option<LuaValue>>("bytes")
        .ok()
        .flatten()
        .and_then(|value| bytes_of(&value));

    match bytes {
        Some(bytes) => ImageSource::Bytes(bytes),
        None => ImageSource::Path(string(table, "source").unwrap_or_default()),
    }
}

pub fn bytes_of(value: &LuaValue) -> Option<Arc<Vec<u8>>> {
    match value {
        LuaValue::UserData(data) => data
            .borrow::<Bytes>()
            .ok()
            .map(|bytes| Arc::clone(&bytes.0)),
        _ => None,
    }
}

fn options(table: &Table) -> Vec<String> {
    let Some(value) = table.get::<Option<LuaValue>>("options").ok().flatten() else {
        return Vec::new();
    };

    match value {
        LuaValue::Table(table) => table
            .sequence_values::<LuaValue>()
            .filter_map(Result::ok)
            .map(|value| lua_text(&value))
            .collect(),
        LuaValue::String(text) => text
            .to_string_lossy()
            .split(',')
            .map(|item| item.trim().to_owned())
            .filter(|item| !item.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

fn children(table: &Table) -> Vec<Element> {
    table
        .get::<Option<LuaValue>>("children")
        .ok()
        .flatten()
        .map(|value| list_from_lua(&value))
        .unwrap_or_default()
}

fn is_element(table: &Table) -> bool {
    table.contains_key("type").unwrap_or(false)
}

fn number(table: &Table, key: &str) -> Option<f64> {
    table
        .get::<Option<f64>>(key)
        .ok()
        .flatten()
        .filter(|value| value.is_finite())
}

fn string(table: &Table, key: &str) -> Option<String> {
    table.get::<Option<String>>(key).ok().flatten()
}

fn flag(table: &Table, key: &str) -> bool {
    match table.get::<Option<LuaValue>>(key).ok().flatten() {
        Some(LuaValue::Boolean(value)) => value,
        Some(LuaValue::Integer(value)) => value != 0,
        Some(LuaValue::Number(value)) => value != 0.0,
        Some(LuaValue::String(value)) => value.to_string_lossy() == "true",
        _ => false,
    }
}

fn text_of(table: &Table, key: &str) -> String {
    table
        .get::<Option<LuaValue>>(key)
        .ok()
        .flatten()
        .map(|value| lua_text(&value))
        .unwrap_or_default()
}

fn lua_text(value: &LuaValue) -> String {
    match value {
        LuaValue::Nil => String::new(),
        LuaValue::String(text) => text.to_string_lossy(),
        LuaValue::Boolean(value) => value.to_string(),
        LuaValue::Integer(value) => value.to_string(),
        LuaValue::Number(value) => format!("{value}"),
        other => format!("<{}>", other.type_name()),
    }
}

pub fn parse_color(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    let bytes = hex.as_bytes();
    let mut out = [0u8; 3];

    match bytes.len() {
        3 => {
            for (index, byte) in bytes.iter().enumerate() {
                out[index] = digit(*byte)? * 17;
            }
        }
        6 => {
            for index in 0..3 {
                out[index] = digit(bytes[index * 2])? * 16 + digit(bytes[index * 2 + 1])?;
            }
        }
        _ => return None,
    }

    Some(out)
}

fn digit(byte: u8) -> Option<u8> {
    (byte as char).to_digit(16).map(|value| value as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mlua::Lua;

    fn list(source: &str) -> Vec<Element> {
        let lua = Lua::new();
        let value: LuaValue = lua.load(source).eval().expect("elements");
        list_from_lua(&value)
    }

    #[test]
    fn a_text_element_carries_its_size_and_color() {
        let elements = list(r##"{ { type = "text", value = "hi", size = 20, color = "#ff8000" } }"##);

        assert_eq!(
            elements,
            vec![Element::Text {
                value: "hi".to_owned(),
                size: 20.0,
                color: Some([255, 128, 0]),
            }]
        );
    }

    #[test]
    fn a_bare_string_becomes_text() {
        let elements = list(r#"{ "hello", 42 }"#);

        assert_eq!(elements.len(), 2);
        assert!(matches!(&elements[0], Element::Text { value, .. } if value == "hello"));
        assert!(matches!(&elements[1], Element::Text { value, .. } if value == "42"));
    }

    #[test]
    fn an_unknown_type_degrades_to_a_placeholder() {
        let elements = list(r#"{ { type = "hologram" } }"#);

        assert_eq!(
            elements,
            vec![Element::Unknown {
                kind: "hologram".to_owned(),
            }]
        );
        assert_eq!(elements[0].height(), UNKNOWN_HEIGHT);
    }

    #[test]
    fn a_single_element_is_accepted_without_a_list() {
        let elements = list(r#"{ type = "separator" }"#);

        assert_eq!(elements, vec![Element::Separator]);
    }

    #[test]
    fn rows_take_the_tallest_child_and_columns_stack() {
        let elements = list(
            r#"{
                { type = "row", children = {
                    { type = "text", size = 10 },
                    { type = "image", source = "a.png", height = 40 },
                } },
                { type = "column", children = {
                    { type = "bar", value = 0.5 },
                    { type = "spacer", height = 6 },
                } },
            }"#,
        );

        assert_eq!(elements[0].height(), 40.0);
        assert_eq!(elements[1].height(), BAR_HEIGHT + GAP + 6.0);
        assert_eq!(height(&elements), PAD * 2.0 + 40.0 + GAP + elements[1].height());
    }

    #[test]
    fn an_empty_list_has_no_height() {
        assert_eq!(height(&[]), 0.0);
        assert_eq!(list("{}"), Vec::new());
    }

    #[test]
    fn a_bar_clamps_its_value() {
        let elements = list(r#"{ { type = "bar", value = 4 } }"#);

        assert_eq!(elements, vec![Element::Bar { value: 1.0 }]);
    }

    #[test]
    fn an_image_keeps_its_declared_size() {
        let elements = list(r#"{ { type = "image", source = "assets/a.png", height = 64, width = 32 } }"#);

        assert_eq!(
            elements,
            vec![Element::Image {
                source: ImageSource::Path("assets/a.png".to_owned()),
                height: 64.0,
                width: Some(32.0),
            }]
        );
    }

    #[test]
    fn an_image_can_be_built_from_raw_bytes() {
        let lua = Lua::new();
        let bytes = lua
            .create_any_userdata(Bytes::new(vec![1, 2, 3]))
            .expect("userdata");
        let table = lua.create_table().expect("table");
        table.set("type", "image").expect("type");
        table.set("height", 40).expect("height");
        table.set("bytes", bytes).expect("bytes");

        let elements = from_lua(&LuaValue::Table(table));

        match elements {
            Element::Image {
                source: ImageSource::Bytes(data),
                height,
                ..
            } => {
                assert_eq!(data.as_slice(), &[1, 2, 3]);
                assert_eq!(height, 40.0);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn input_elements_keep_their_key_and_value() {
        let elements = list(
            r##"{ { type = "text_input", key = "path", value = "a/b.txt" },
                  { type = "number_input", key = "n", value = 12 } }"##,
        );

        assert_eq!(
            elements[0],
            Element::TextInput {
                key: "path".to_owned(),
                value: "a/b.txt".to_owned()
            }
        );
        assert_eq!(
            elements[1],
            Element::NumberInput {
                key: "n".to_owned(),
                value: "12".to_owned()
            }
        );
        assert_eq!(elements[0].height(), INPUT_HEIGHT);
        assert_eq!(elements[1].height(), INPUT_HEIGHT);
    }

    #[test]
    fn a_file_input_keeps_its_mode() {
        let elements = list(
            r#"{ { type = "file_input", key = "path", value = "a.txt", mode = "save" },
                 { type = "file_input", key = "other" } }"#,
        );

        assert_eq!(
            elements[0],
            Element::FileInput {
                key: "path".to_owned(),
                value: "a.txt".to_owned(),
                mode: FileMode::Save,
            }
        );
        assert!(matches!(
            &elements[1],
            Element::FileInput {
                mode: FileMode::Open,
                ..
            }
        ));
    }

    #[test]
    fn a_select_keeps_its_options_and_choice() {
        let elements = list(
            r#"{ { type = "select", key = "format", value = "UTF-8", options = { "UTF-8", "CP866" } },
                 { type = "select", key = "mode", options = "open, save" } }"#,
        );

        assert_eq!(
            elements[0],
            Element::Select {
                key: "format".to_owned(),
                value: "UTF-8".to_owned(),
                options: vec!["UTF-8".to_owned(), "CP866".to_owned()],
            }
        );
        assert_eq!(
            elements[1],
            Element::Select {
                key: "mode".to_owned(),
                value: String::new(),
                options: vec!["open".to_owned(), "save".to_owned()],
            }
        );
        assert_eq!(elements[0].height(), INPUT_HEIGHT);
    }

    #[test]
    fn a_toggle_keeps_its_key_and_state() {
        let elements = list(
            r#"{ { type = "toggle", key = "value", value = true },
                 { type = "toggle", key = "word", value = "true" },
                 { type = "toggle", key = "off" } }"#,
        );

        assert_eq!(
            elements[0],
            Element::Toggle {
                key: "value".to_owned(),
                value: true,
            }
        );
        assert_eq!(
            elements[1],
            Element::Toggle {
                key: "word".to_owned(),
                value: true,
            }
        );
        assert_eq!(
            elements[2],
            Element::Toggle {
                key: "off".to_owned(),
                value: false,
            }
        );
        assert_eq!(elements[0].height(), INPUT_HEIGHT);
    }

    #[test]
    fn colors_are_parsed_from_hex() {
        assert_eq!(parse_color("#fff"), Some([255, 255, 255]));
        assert_eq!(parse_color("#1d1f23"), Some([29, 31, 35]));
        assert_eq!(parse_color("red"), None);
        assert_eq!(parse_color("#12345"), None);
    }
}
