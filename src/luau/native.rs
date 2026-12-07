use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mlua::{Lua, Table, UserData, UserDataFields, UserDataMethods, Value as LuaValue, Variadic};

use super::io::resolve_path;
use super::value::{Value, number_of};

const MAX_ARGS: usize = 8;

pub(super) struct Library {
    inner: libloading::Library,
    path: String,
    clock: Arc<AtomicU64>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Code {
    Void,
    Int,
    Uint,
    Long,
    Pointer,
    Bool,
    Double,
    Float,
    Text,
    Wide,
}

enum Slot {
    Word(u64),
    Double(f64),
    Single(f32),
    Text(usize),
    Wide(usize),
}

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Word,
    Double,
    Single,
}

pub(super) fn install(lua: &Lua, nodera: &Table, clock: &Arc<AtomicU64>) -> mlua::Result<()> {
    let budget = Arc::clone(clock);
    nodera.set(
        "library",
        lua.create_function(move |lua, path: String| {
            let name = library_path(&path);
            let (value, error) = match unsafe { libloading::Library::new(name.as_str()) } {
                Ok(inner) => (
                    LuaValue::UserData(lua.create_userdata(Library {
                        inner,
                        path: name,
                        clock: Arc::clone(&budget),
                    })?),
                    LuaValue::Nil,
                ),
                Err(error) => (LuaValue::Nil, LuaValue::String(lua.create_string(error.to_string())?)),
            };

            budget.store(super::now_ms() + super::SCRIPT_BUDGET_MS, Ordering::Relaxed);
            Ok((value, error))
        })?,
    )?;

    Ok(())
}

fn library_path(path: &str) -> String {
    let trimmed = path.trim();

    if !trimmed.contains(['/', '\\']) {
        return trimmed.to_owned();
    }

    resolve_path(trimmed)
        .map(|full| full.to_string_lossy().into_owned())
        .unwrap_or_else(|_| trimmed.to_owned())
}

impl Library {
    fn symbol(&self, name: &str) -> Option<*const ()> {
        unsafe { self.inner.get::<*const ()>(name).ok().map(|symbol| *symbol) }
    }
}

impl UserData for Library {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("path", |_, this| Ok(this.path.clone()));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("has", |_, this, name: String| {
            Ok(this.symbol(&name).is_some())
        });
        methods.add_method(
            "call",
            |lua, this, (name, signature, args): (String, String, Variadic<LuaValue>)| {
                let error = |text: String| match lua.create_string(text) {
                    Ok(text) => LuaValue::String(text),
                    Err(_) => LuaValue::Nil,
                };

                let Some(pointer) = this.symbol(&name) else {
                    return Ok((
                        LuaValue::Nil,
                        error(format!("{}: no symbol {name}", this.path)),
                    ));
                };

                let (result, codes) = match parse(&signature) {
                    Ok(parsed) => parsed,
                    Err(text) => return Ok((LuaValue::Nil, error(text))),
                };

                if codes.len() != args.len() {
                    return Ok((
                        LuaValue::Nil,
                        error(format!(
                            "{name}: signature expects {} argument(s), got {}",
                            codes.len(),
                            args.len()
                        )),
                    ));
                }

                match unsafe { invoke(lua, pointer, &codes, result, &args) } {
                    Ok(value) => {
                        this.clock.store(
                            super::now_ms() + super::SCRIPT_BUDGET_MS,
                            Ordering::Relaxed,
                        );
                        Ok((value, LuaValue::Nil))
                    }
                    Err(text) => Ok((LuaValue::Nil, error(format!("{name}: {text}")))),
                }
            },
        );
    }
}

fn parse(signature: &str) -> Result<(Code, Vec<Code>), String> {
    let (result, args) = match signature.split_once(':') {
        Some((result, args)) => (result, args),
        None => ("v", signature),
    };

    let result = code(result.trim()).ok_or_else(|| format!("bad return type: {result}"))?;

    let codes: Vec<Code> = args
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .map(|letter| code(&letter.to_string()).ok_or_else(|| format!("bad argument type: {letter}")))
        .collect::<Result<_, _>>()?;

    if codes.contains(&Code::Void) {
        return Err("void is a return type only".to_owned());
    }

    if codes.len() > MAX_ARGS {
        return Err(format!("too many arguments (max {MAX_ARGS})"));
    }

    Ok((result, codes))
}

fn code(letter: &str) -> Option<Code> {
    Some(match letter {
        "v" => Code::Void,
        "i" => Code::Int,
        "u" => Code::Uint,
        "l" => Code::Long,
        "p" => Code::Pointer,
        "b" => Code::Bool,
        "d" => Code::Double,
        "f" => Code::Float,
        "s" => Code::Text,
        "w" => Code::Wide,
        _ => return None,
    })
}

fn words_of(code: Code) -> bool {
    !matches!(code, Code::Double | Code::Float)
}

fn class_of(codes: &[Code]) -> Result<Class, String> {
    let class = match codes.iter().find(|code| !words_of(**code)) {
        Some(Code::Double) => Class::Double,
        Some(_) => Class::Single,
        None => Class::Word,
    };

    let mixed = codes.iter().any(|code| match (class, code) {
        (Class::Word, code) => !words_of(*code),
        (Class::Double, Code::Double) | (Class::Single, Code::Float) => false,
        (_, Code::Text | Code::Wide | Code::Int | Code::Uint | Code::Long | Code::Bool | Code::Pointer) => true,
        _ => true,
    });

    match mixed {
        true => Err("float and integer arguments cannot be mixed".to_owned()),
        false => Ok(class),
    }
}

unsafe fn invoke(
    lua: &Lua,
    pointer: *const (),
    codes: &[Code],
    result: Code,
    args: &[LuaValue],
) -> Result<LuaValue, String> {
    let class = class_of(codes)?;

    let mut texts: Vec<CString> = Vec::new();
    let mut wides: Vec<Vec<u16>> = Vec::new();
    let mut slots: Vec<Slot> = Vec::new();

    for (code, value) in codes.iter().zip(args) {
        slots.push(match code {
            Code::Text => {
                texts.push(text_of(value)?);
                Slot::Text(texts.len() - 1)
            }
            Code::Wide => {
                let mut wide: Vec<u16> = text_of(value)?.to_string_lossy().encode_utf16().collect();
                wide.push(0);
                wides.push(wide);
                Slot::Wide(wides.len() - 1)
            }
            Code::Double | Code::Float => {
                let number = number_of(value)
                    .ok_or_else(|| format!("expected a number, got {}", value.type_name()))?;

                match class {
                    Class::Single => Slot::Single(number as f32),
                    _ => Slot::Double(number),
                }
            }
            code => Slot::Word(word_of(*code, value)?),
        });
    }

    let mut words = [0u64; MAX_ARGS];
    let mut doubles = [0f64; MAX_ARGS];
    let mut singles = [0f32; MAX_ARGS];

    for (index, slot) in slots.iter().enumerate() {
        match slot {
            Slot::Word(word) => words[index] = *word,
            Slot::Double(value) => doubles[index] = *value,
            Slot::Single(value) => singles[index] = *value,
            Slot::Text(at) => words[index] = texts[*at].as_ptr() as u64,
            Slot::Wide(at) => words[index] = wides[*at].as_ptr() as u64,
        }
    }

    let raw = match (result, class) {
        (Code::Double, Class::Double) => Raw::Double(unsafe { call_f64::<f64>(pointer, &doubles) }),
        (Code::Double, Class::Single) => Raw::Double(unsafe { call_f32::<f64>(pointer, &singles) }),
        (Code::Double, Class::Word) => Raw::Double(unsafe { call_u64::<f64>(pointer, &words) }),
        (Code::Float, Class::Double) => Raw::Single(unsafe { call_f64::<f32>(pointer, &doubles) }),
        (Code::Float, Class::Single) => Raw::Single(unsafe { call_f32::<f32>(pointer, &singles) }),
        (Code::Float, Class::Word) => Raw::Single(unsafe { call_u64::<f32>(pointer, &words) }),
        (_, Class::Double) => Raw::Word(unsafe { call_f64::<u64>(pointer, &doubles) }),
        (_, Class::Single) => Raw::Word(unsafe { call_f32::<u64>(pointer, &singles) }),
        (_, Class::Word) => Raw::Word(unsafe { call_u64::<u64>(pointer, &words) }),
    };

    read(lua, result, raw)
}

enum Raw {
    Word(u64),
    Double(f64),
    Single(f32),
}

macro_rules! call {
    ($pointer:expr, $ret:ty, $arg:ty, $values:expr) => {{
        let function: unsafe extern "system" fn($arg, $arg, $arg, $arg, $arg, $arg, $arg, $arg) -> $ret =
            unsafe { std::mem::transmute($pointer) };
        let values: [$arg; MAX_ARGS] = $values;
        unsafe {
            function(
                values[0], values[1], values[2], values[3], values[4], values[5], values[6], values[7],
            )
        }
    }};
}

unsafe fn call_u64<R>(pointer: *const (), values: &[u64; MAX_ARGS]) -> R {
    call!(pointer, R, u64, *values)
}

unsafe fn call_f64<R>(pointer: *const (), values: &[f64; MAX_ARGS]) -> R {
    call!(pointer, R, f64, *values)
}

unsafe fn call_f32<R>(pointer: *const (), values: &[f32; MAX_ARGS]) -> R {
    call!(pointer, R, f32, *values)
}

fn read(lua: &Lua, result: Code, raw: Raw) -> Result<LuaValue, String> {
    Ok(match (result, raw) {
        (Code::Void, _) => LuaValue::Nil,
        (Code::Double, Raw::Double(value)) => LuaValue::Number(value),
        (Code::Float, Raw::Single(value)) => LuaValue::Number(value as f64),
        (Code::Int, Raw::Word(word)) => LuaValue::Integer(word as u32 as i32 as i64),
        (Code::Uint, Raw::Word(word)) => LuaValue::Integer(word as u32 as i64),
        (Code::Long, Raw::Word(word)) => LuaValue::Integer(word as i64),
        (Code::Pointer, Raw::Word(word)) => LuaValue::Integer(word as i64),
        (Code::Bool, Raw::Word(word)) => LuaValue::Boolean(word != 0),
        (Code::Text, Raw::Word(word)) => match word {
            0 => LuaValue::Nil,
            word => LuaValue::String(read_text(lua, word as *const c_char)?),
        },
        (Code::Wide, Raw::Word(word)) => match word {
            0 => LuaValue::Nil,
            word => LuaValue::String(read_wide(lua, word as *const u16)?),
        },
        (_, Raw::Word(word)) => LuaValue::Integer(word as i64),
        (_, Raw::Double(value)) => LuaValue::Number(value),
        (_, Raw::Single(value)) => LuaValue::Number(value as f64),
    })
}

fn read_text(lua: &Lua, pointer: *const c_char) -> Result<mlua::LuaString, String> {
    let text = unsafe { CStr::from_ptr(pointer) }.to_string_lossy().into_owned();
    lua.create_string(text).map_err(|error| error.to_string())
}

fn read_wide(lua: &Lua, pointer: *const u16) -> Result<mlua::LuaString, String> {
    let mut length = 0;

    while unsafe { *pointer.add(length) } != 0 {
        length += 1;

        if length > 1 << 20 {
            break;
        }
    }

    let slice = unsafe { std::slice::from_raw_parts(pointer, length) };
    lua.create_string(String::from_utf16_lossy(slice))
        .map_err(|error| error.to_string())
}

fn text_of(value: &LuaValue) -> Result<CString, String> {
    let text = match value {
        LuaValue::String(text) => text.to_string_lossy(),
        other => Value::from_lua(other).text(),
    };

    CString::new(text).map_err(|_| "text contains a zero byte".to_owned())
}

fn word_of(code: Code, value: &LuaValue) -> Result<u64, String> {
    let number = number_of(value)
        .ok_or_else(|| format!("expected a number, got {}", value.type_name()))?
        as i64;

    Ok(match code {
        Code::Int => number as i32 as u32 as u64,
        Code::Uint => number as u32 as u64,
        Code::Bool => u64::from(number != 0),
        _ => number as u64,
    })
}

#[cfg(test)]
mod tests {
    #![cfg(windows)]

    use super::*;

    fn engine() -> Lua {
        let lua = Lua::new();
        let nodera = lua.create_table().expect("table");
        let clock = Arc::new(AtomicU64::new(0));
        install(&lua, &nodera, &clock).expect("install");
        lua.globals().set("nodera", nodera).expect("globals");
        lua
    }

    #[test]
    fn a_signature_splits_into_a_return_and_arguments() {
        let (result, codes) = parse("i:ii").expect("parsed");
        assert_eq!(result, Code::Int);
        assert_eq!(codes, vec![Code::Int, Code::Int]);

        let (result, codes) = parse("ii").expect("parsed");
        assert_eq!(result, Code::Void);
        assert_eq!(codes.len(), 2);

        let (result, codes) = parse("s:").expect("parsed");
        assert_eq!(result, Code::Text);
        assert!(codes.is_empty());

        assert!(parse("x:i").is_err());
        assert!(parse("i:x").is_err());
        assert!(parse("i:iiiiiiiii").is_err());
    }

    #[test]
    fn a_library_loads_and_calls_its_functions() {
        let lua = engine();
        let loaded: bool = lua
            .load("local lib, err = nodera.library('kernel32.dll') return lib ~= nil, err")
            .eval()
            .expect("eval");

        assert!(loaded, "kernel32 did not load");

        let value: i64 = lua
            .load("local lib = nodera.library('kernel32.dll') return lib:call('GetTickCount', 'u:')")
            .eval()
            .expect("call");

        assert!(value > 0);
    }

    #[test]
    fn a_missing_library_and_symbol_report_an_error() {
        let lua = engine();
        let missing: bool = lua
            .load("local lib, err = nodera.library('nodera-not-a-library.dll') return lib == nil and err ~= nil")
            .eval()
            .expect("eval");

        assert!(missing);

        let unknown: bool = lua
            .load("local lib = nodera.library('kernel32.dll') return lib:has('NoSuchFunctionNodera')")
            .eval()
            .expect("eval");

        assert!(!unknown);

        let error: String = lua
            .load("local lib = nodera.library('kernel32.dll') local _, err = lib:call('NoSuchFunctionNodera', 'i:') return err")
            .eval()
            .expect("eval");

        assert!(error.contains("no symbol"), "{error}");
    }

    #[test]
    fn text_arguments_travel_as_c_strings() {
        let lua = engine();
        let length: i64 = lua
            .load("local lib = nodera.library('kernel32.dll') return lib:call('lstrlenA', 'i:s', 'hello')")
            .eval()
            .expect("call");

        assert_eq!(length, 5);

        let wide: i64 = lua
            .load("local lib = nodera.library('kernel32.dll') return lib:call('lstrlenW', 'i:w', 'hello')")
            .eval()
            .expect("call");

        assert_eq!(wide, 5);
    }

    #[test]
    fn a_single_round_trips_through_the_crt() {
        let lua = engine();
        let value: f32 = lua
            .load("local lib = nodera.library('msvcrt.dll') return lib:call('sqrtf', 'f:f', 25.0)")
            .eval()
            .expect("call");

        assert_eq!(value, 5.0);
    }

    #[test]
    fn a_double_round_trips_through_the_crt() {
        let lua = engine();
        let value: f64 = lua
            .load("local lib = nodera.library('msvcrt.dll') return lib:call('sqrt', 'd:d', 16.0)")
            .eval()
            .expect("call");

        assert_eq!(value, 4.0);
    }

    #[test]
    fn a_wrong_argument_count_is_refused() {
        let lua = engine();
        let error: String = lua
            .load("local lib = nodera.library('kernel32.dll') local _, err = lib:call('GetTickCount', 'u:', 1) return err")
            .eval()
            .expect("eval");

        assert!(error.contains("argument"), "{error}");
    }
}
