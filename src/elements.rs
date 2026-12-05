use mlua::{Table, Value as LuaValue};

pub const GAP: f64 = 4.0;
pub const PAD: f64 = 6.0;
pub const DEFAULT_TEXT_SIZE: f64 = 13.0;
pub const DEFAULT_IMAGE_HEIGHT: f64 = 48.0;
pub const DEFAULT_SPACER: f64 = 8.0;
pub const BAR_HEIGHT: f64 = 10.0;
pub const INPUT_HEIGHT: f64 = 20.0;
pub const UNKNOWN_HEIGHT: f64 = 16.0;

const LINE_SPACING: f64 = 1.35;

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
        source: String,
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
            Self::TextInput { .. } | Self::NumberInput { .. } => INPUT_HEIGHT,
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
            source: string(table, "source").unwrap_or_default(),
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
        other => Element::Unknown {
            kind: other.to_owned(),
        },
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
                source: "assets/a.png".to_owned(),
                height: 64.0,
                width: Some(32.0),
            }]
        );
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
    fn colors_are_parsed_from_hex() {
        assert_eq!(parse_color("#fff"), Some([255, 255, 255]));
        assert_eq!(parse_color("#1d1f23"), Some([29, 31, 35]));
        assert_eq!(parse_color("red"), None);
        assert_eq!(parse_color("#12345"), None);
    }
}
