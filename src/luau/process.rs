use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mlua::{Lua, Table, UserData, UserDataFields, UserDataMethods, Value as LuaValue};

use super::io::resolve_path;

const MAX_OUTPUT: usize = 1 << 20;
const POLL_STEP: Duration = Duration::from_millis(5);
const MAX_WAIT: u64 = 60_000;

type Sink = Arc<Mutex<String>>;

#[derive(Clone)]
pub(super) struct Processes {
    inner: Rc<RefCell<Registry>>,
    clock: Arc<AtomicU64>,
}

struct Registry {
    next: u64,
    live: BTreeMap<u64, Rc<RefCell<State>>>,
}

struct State {
    child: Child,
    stdin: Option<ChildStdin>,
    out: Sink,
    err: Sink,
    code: Option<i32>,
    command: String,
    started: Instant,
    elapsed: f64,
}

pub(super) struct Report {
    pub command: String,
    pub code: Option<i32>,
    pub ms: f64,
    pub out: String,
    pub err: String,
}

impl Processes {
    pub(super) fn new(clock: Arc<AtomicU64>) -> Self {
        Self {
            inner: Rc::new(RefCell::new(Registry {
                next: 1,
                live: BTreeMap::new(),
            })),
            clock,
        }
    }

    pub(super) fn running(&self) -> usize {
        let registry = self.inner.borrow_mut();
        let mut running = 0;

        for state in registry.live.values() {
            state.borrow_mut().refresh();

            if state.borrow().code.is_none() {
                running += 1;
            }
        }

        running
    }

    pub(super) fn reports(&self) -> Vec<Report> {
        let registry = self.inner.borrow();

        registry
            .live
            .values()
            .map(|state| {
                let mut state = state.borrow_mut();
                state.refresh();

                Report {
                    command: state.command.clone(),
                    code: state.code,
                    ms: state.elapsed,
                    out: state.out.lock().map(|text| text.clone()).unwrap_or_default(),
                    err: state.err.lock().map(|text| text.clone()).unwrap_or_default(),
                }
            })
            .collect()
    }

    pub(super) fn sweep(&self) {
        let mut registry = self.inner.borrow_mut();

        for state in registry.live.values() {
            state.borrow_mut().refresh();
        }

        registry.live.retain(|_, state| state.borrow().code.is_none());
    }

    pub(super) fn kill_all(&self) {
        let mut registry = self.inner.borrow_mut();

        for state in registry.live.values() {
            let _ = state.borrow_mut().child.kill();
        }

        registry.live.clear();
    }
}

impl State {
    fn refresh(&mut self) {
        if self.code.is_some() {
            return;
        }

        if let Ok(Some(status)) = self.child.try_wait() {
            self.code = Some(status.code().unwrap_or(-1));
            self.elapsed = self.started.elapsed().as_secs_f64() * 1000.0;
        }
    }

    fn text(sink: &Sink) -> String {
        sink.lock().map(|text| text.clone()).unwrap_or_default()
    }
}

struct Handle {
    id: u64,
    state: Rc<RefCell<State>>,
    clock: Arc<AtomicU64>,
}

pub(super) fn install(lua: &Lua, nodera: &Table, processes: &Processes) -> mlua::Result<()> {
    let registry = Rc::clone(&processes.inner);
    let clock = Arc::clone(&processes.clock);
    nodera.set(
        "spawn",
        lua.create_function(
            move |lua, (command, args, options): (String, Option<Table>, Option<Table>)| {
                spawn(lua, &registry, &clock, command, args, options)
            },
        )?,
    )?;

    let registry = Rc::clone(&processes.inner);
    let budget = Arc::clone(&processes.clock);
    nodera.set(
        "processes",
        lua.create_function(move |lua, ()| {
            let table = lua.create_table()?;
            let registry = registry.borrow();

            for (index, (id, state)) in registry.live.iter().enumerate() {
                table.set(
                    index + 1,
                    lua.create_userdata(Handle {
                        id: *id,
                        state: Rc::clone(state),
                        clock: Arc::clone(&budget),
                    })?,
                )?;
            }

            budget.store(super::now_ms() + super::SCRIPT_BUDGET_MS, Ordering::Relaxed);
            Ok(table)
        })?,
    )?;

    Ok(())
}

fn spawn(
    lua: &Lua,
    registry: &Rc<RefCell<Registry>>,
    clock: &Arc<AtomicU64>,
    command: String,
    args: Option<Table>,
    options: Option<Table>,
) -> mlua::Result<(LuaValue, LuaValue)> {
    let error = |text: String| match lua.create_string(text) {
        Ok(text) => LuaValue::String(text),
        Err(_) => LuaValue::Nil,
    };
    let arguments: Vec<String> = args
        .map(|args| {
            args.sequence_values::<LuaValue>()
                .filter_map(Result::ok)
                .map(|value| super::value::Value::from_lua(&value).text())
                .collect()
        })
        .unwrap_or_default();
    let shell = flag(&options, "shell");
    let program = match shell {
        true => "cmd".to_owned(),
        false if command.contains(['/', '\\']) => resolve_path(&command)
            .map(|full| full.to_string_lossy().into_owned())
            .unwrap_or_else(|_| command.clone()),
        false => command.clone(),
    };

    let mut child = Command::new(&program);

    if shell {
        child.arg("/C").arg(line(&command, &arguments));
    } else {
        child.args(&arguments);
    }

    if let Some(options) = &options {
        if let Ok(Some(cwd)) = options.get::<Option<String>>("cwd")
            && let Ok(full) = resolve_path(&cwd)
        {
            child.current_dir(full);
        }

        if let Ok(Some(env)) = options.get::<Option<Table>>("env") {
            for (key, value) in env.pairs::<String, LuaValue>().flatten() {
                child.env(key, super::value::Value::from_lua(&value).text());
            }
        }
    }

    child.stdin(Stdio::piped());
    child.stdout(Stdio::piped());
    child.stderr(Stdio::piped());

    let mut child = match child.spawn() {
        Ok(child) => child,
        Err(failure) => return Ok((LuaValue::Nil, error(format!("{program}: {failure}")))),
    };

    let out: Sink = Arc::new(Mutex::new(String::new()));
    let err: Sink = Arc::new(Mutex::new(String::new()));

    if let Some(stream) = child.stdout.take() {
        reader(stream, Arc::clone(&out));
    }

    if let Some(stream) = child.stderr.take() {
        reader(stream, Arc::clone(&err));
    }

    if let Some(text) = options
        .as_ref()
        .and_then(|options| options.get::<Option<String>>("stdin").ok().flatten())
        && let Some(mut pipe) = child.stdin.take()
    {
        let _ = pipe.write_all(text.as_bytes());
        let _ = pipe.flush();
    }

    let state = Rc::new(RefCell::new(State {
        child,
        stdin: None,
        out,
        err,
        code: None,
        command: line(&program, &arguments),
        started: Instant::now(),
        elapsed: 0.0,
    }));
    let id = {
        let mut registry = registry.borrow_mut();
        let id = registry.next;
        registry.next += 1;
        registry.live.insert(id, Rc::clone(&state));
        id
    };
    let handle = Handle {
        id,
        state,
        clock: Arc::clone(clock),
    };

    if flag(&options, "wait") {
        handle_wait(&handle.state, number(&options, "timeout").unwrap_or(MAX_WAIT));
        clock.store(super::now_ms() + super::SCRIPT_BUDGET_MS, Ordering::Relaxed);
    }

    Ok((
        LuaValue::UserData(lua.create_userdata(handle)?),
        LuaValue::Nil,
    ))
}

fn handle_wait(state: &Rc<RefCell<State>>, timeout: u64) -> bool {
    let until = Instant::now() + Duration::from_millis(timeout.min(MAX_WAIT));

    loop {
        {
            let mut state = state.borrow_mut();
            state.refresh();

            if state.code.is_some() {
                return true;
            }
        }

        if Instant::now() >= until {
            return false;
        }

        std::thread::sleep(POLL_STEP);
    }
}

fn reader(mut stream: impl Read + Send + 'static, sink: Sink) {
    std::thread::spawn(move || {
        let mut buffer = [0u8; 8192];

        while let Ok(read) = stream.read(&mut buffer) {
            if read == 0 {
                break;
            }

            if let Ok(mut text) = sink.lock() {
                if text.len() < MAX_OUTPUT {
                    text.push_str(&String::from_utf8_lossy(&buffer[..read]));
                }
            }
        }
    });
}

fn line(program: &str, arguments: &[String]) -> String {
    std::iter::once(program)
        .chain(arguments.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ")
}

fn flag(options: &Option<Table>, key: &str) -> bool {
    options
        .as_ref()
        .and_then(|options| options.get::<Option<bool>>(key).ok().flatten())
        .unwrap_or(false)
}

fn number(options: &Option<Table>, key: &str) -> Option<u64> {
    options
        .as_ref()
        .and_then(|options| options.get::<Option<f64>>(key).ok().flatten())
        .map(|value| value.max(0.0) as u64)
}

impl UserData for Handle {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("id", |_, this| Ok(this.id));
        fields.add_field_method_get("pid", |_, this| Ok(this.state.borrow().child.id()));
        fields.add_field_method_get("command", |_, this| {
            Ok(this.state.borrow().command.clone())
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("running", |_, this, ()| {
            let mut state = this.state.borrow_mut();
            state.refresh();
            Ok(state.code.is_none())
        });
        methods.add_method("code", |_, this, ()| {
            let mut state = this.state.borrow_mut();
            state.refresh();
            Ok(state.code)
        });
        methods.add_method("ok", |_, this, ()| {
            let mut state = this.state.borrow_mut();
            state.refresh();
            Ok(state.code == Some(0))
        });
        methods.add_method("stdout", |_, this, ()| {
            Ok(State::text(&this.state.borrow().out))
        });
        methods.add_method("stderr", |_, this, ()| {
            Ok(State::text(&this.state.borrow().err))
        });
        methods.add_method("wait", |_, this, timeout: Option<u64>| {
            let done = handle_wait(&this.state, timeout.unwrap_or(MAX_WAIT));
            let state = this.state.borrow();
            this.clock
                .store(super::now_ms() + super::SCRIPT_BUDGET_MS, Ordering::Relaxed);

            Ok((done, state.code, state.elapsed))
        });
        methods.add_method("write", |_, this, text: String| {
            let mut state = this.state.borrow_mut();

            match state.stdin.as_mut() {
                Some(pipe) => {
                    let written = pipe.write_all(text.as_bytes()).is_ok() && pipe.flush().is_ok();
                    Ok((written, LuaValue::Nil))
                }
                None => Ok((false, LuaValue::Nil)),
            }
        });
        methods.add_method("close_stdin", |_, this, ()| {
            this.state.borrow_mut().stdin = None;
            Ok(())
        });
        methods.add_method("kill", |_, this, ()| {
            let mut state = this.state.borrow_mut();

            match state.code.is_some() {
                true => Ok(false),
                false => Ok(state.child.kill().is_ok()),
            }
        });
        methods.add_method("status", |lua, this, ()| {
            let mut state = this.state.borrow_mut();
            state.refresh();
            let table = lua.create_table()?;
            table.set("id", this.id)?;
            table.set("pid", state.child.id())?;
            table.set("running", state.code.is_none())?;
            table.set("code", state.code)?;
            table.set("ms", state.elapsed)?;
            table.set("command", state.command.as_str())?;
            table.set("stdout", State::text(&state.out))?;
            table.set("stderr", State::text(&state.err))?;
            Ok(table)
        });
    }
}

#[cfg(test)]
mod tests {
    #![cfg(windows)]

    use super::*;

    fn engine() -> (Lua, Processes) {
        let lua = Lua::new();
        let nodera = lua.create_table().expect("table");
        let processes = Processes::new(Arc::new(AtomicU64::new(0)));
        install(&lua, &nodera, &processes).expect("install");
        lua.globals().set("nodera", nodera).expect("globals");
        (lua, processes)
    }

    #[test]
    fn a_process_runs_and_reports_its_output() {
        let (lua, processes) = engine();
        let text: String = lua
            .load(
                "local p = nodera.spawn('cmd', {'/C', 'echo hello'}, { wait = true, timeout = 20000 })\n\
                 return tostring(p:ok()) .. '|' .. p:stdout()",
            )
            .eval()
            .expect("eval");

        assert!(text.starts_with("true|"), "{text}");
        assert!(text.contains("hello"), "{text}");
        assert_eq!(processes.running(), 0);
    }

    #[test]
    fn a_failing_process_reports_its_code() {
        let (lua, _) = engine();
        let code: i64 = lua
            .load("local p = nodera.spawn('cmd', {'/C', 'exit 3'}, { wait = true, timeout = 20000 }) return p:code()")
            .eval()
            .expect("eval");

        assert_eq!(code, 3);
    }

    #[test]
    fn text_travels_into_standard_input() {
        let (lua, _) = engine();
        let text: String = lua
            .load(
                "local p = nodera.spawn('cmd', {'/C', 'findstr x'}, { stdin = 'axb', wait = true, timeout = 20000 })\n\
                 return p:stdout()",
            )
            .eval()
            .expect("eval");

        assert!(text.contains("axb"), "{text}");
    }

    #[test]
    fn a_missing_program_reports_an_error() {
        let (lua, _) = engine();
        let error: String = lua
            .load("local p, err = nodera.spawn('nodera-not-a-program-here') return err")
            .eval()
            .expect("eval");

        assert!(error.contains("nodera-not-a-program-here"), "{error}");
    }

    #[test]
    fn a_running_process_is_tracked_until_it_ends() {
        let (lua, processes) = engine();
        let started: bool = lua
            .load("local p = nodera.spawn('cmd', {'/C', 'ping -n 3 127.0.0.1 > nul'}) return p:running()")
            .eval()
            .expect("eval");

        assert!(started);
        assert_eq!(processes.running(), 1);

        let reports = processes.reports();
        assert_eq!(reports.len(), 1);
        assert!(reports[0].command.contains("cmd"));
        assert!(reports[0].code.is_none());

        processes.kill_all();
        assert_eq!(processes.running(), 0);
    }

    #[test]
    fn a_shell_command_runs_through_cmd() {
        let (lua, _) = engine();
        let text: String = lua
            .load("local p = nodera.spawn('echo shell', nil, { shell = true, wait = true, timeout = 20000 }) return p:stdout()")
            .eval()
            .expect("eval");

        assert!(text.contains("shell"), "{text}");
    }
}
