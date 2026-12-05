use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mlua::{Function, Lua, MultiValue, Table, Value as LuaValue, VmState, Variadic};

use crate::elements::{self, Element};
use crate::graph::{Graph, NodeId};
use crate::nodes::{KindSpec, NodeRegistry};

pub const SCAN_INTERVAL: Duration = Duration::from_millis(250);
pub const EVAL_INTERVAL: Duration = Duration::from_millis(100);
pub const MESSAGE_TTL: Duration = Duration::from_secs(10);
const SCRIPT_BUDGET_MS: u64 = 50;
const MAX_MESSAGES: usize = 4;
const MAX_LOGS: usize = 500;
const MAX_READ: u64 = 8 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Nil,
    Bool(bool),
    Number(f64),
    Text(String),
}

impl Value {
    fn from_lua(value: &LuaValue) -> Self {
        match value {
            LuaValue::Nil => Value::Nil,
            LuaValue::Boolean(value) => Value::Bool(*value),
            LuaValue::Integer(value) => Value::Number(*value as f64),
            LuaValue::Number(value) => Value::Number(*value),
            LuaValue::String(value) => Value::Text(value.to_string_lossy()),
            other => Value::Text(format!("<{}>", other.type_name())),
        }
    }

    fn to_lua(&self, lua: &Lua) -> mlua::Result<LuaValue> {
        Ok(match self {
            Value::Nil => LuaValue::Nil,
            Value::Bool(value) => LuaValue::Boolean(*value),
            Value::Number(value) => LuaValue::Number(*value),
            Value::Text(value) => LuaValue::String(lua.create_string(value)?),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
}

impl Stamp {
    fn read(path: &Path) -> Option<Self> {
        let meta = fs::metadata(path).ok()?;
        Some(Self {
            modified: meta.modified().ok(),
            len: meta.len(),
        })
    }
}

struct Script {
    init: Option<Function>,
    evaluate: Option<Function>,
    ui: Option<Function>,
}

struct Message {
    text: String,
    at: Instant,
    error: bool,
}

struct Log {
    text: String,
    error: bool,
}

pub struct LuauEngine {
    lua: Lua,
    root: PathBuf,
    scripts: BTreeMap<String, Script>,
    stamps: BTreeMap<PathBuf, Stamp>,
    node_state: HashMap<NodeId, LuaValue>,
    outputs: HashMap<NodeId, Vec<Value>>,
    lines: HashMap<NodeId, Vec<(String, Value)>>,
    elements: HashMap<NodeId, Vec<Element>>,
    fields: HashMap<NodeId, BTreeMap<String, String>>,
    messages: Vec<Message>,
    logs: Rc<RefCell<Vec<Log>>>,
    clock: Arc<AtomicU64>,
    last_scan: Option<Instant>,
    last_eval: Option<Instant>,
}

impl LuauEngine {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let lua = Lua::new();
        let clock = Arc::new(AtomicU64::new(0));
        let guard = clock.clone();
        let logs = Rc::new(RefCell::new(Vec::new()));

        lua.set_interrupt(move |_| {
            let until = guard.load(Ordering::Relaxed);
            if until != 0 && now_ms() >= until {
                Err(mlua::Error::RuntimeError(
                    "script exceeded its time budget".to_owned(),
                ))
            } else {
                Ok(VmState::Continue)
            }
        });

        let mut engine = Self {
            lua,
            root: root.into(),
            scripts: BTreeMap::new(),
            stamps: BTreeMap::new(),
            node_state: HashMap::new(),
            outputs: HashMap::new(),
            lines: HashMap::new(),
            elements: HashMap::new(),
            fields: HashMap::new(),
            messages: Vec::new(),
            logs: Rc::clone(&logs),
            clock,
            last_scan: None,
            last_eval: None,
        };

        if let Err(error) = install(&engine.lua, &logs) {
            engine.fail(format!("api: {error}"));
        }

        if let Err(error) = engine.lua.sandbox(true) {
            engine.fail(format!("sandbox: {error}"));
        }

        engine
    }

    pub fn script_count(&self) -> usize {
        self.scripts.len()
    }

    pub fn messages(&self) -> impl Iterator<Item = (&str, bool)> {
        self.messages
            .iter()
            .map(|message| (message.text.as_str(), message.error))
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        self.notice(text.into());
    }

    pub fn report(&mut self, text: impl Into<String>) {
        self.fail(text.into());
    }

    pub fn logs(&self) -> Vec<(String, bool)> {
        self.logs
            .borrow()
            .iter()
            .map(|log| (log.text.clone(), log.error))
            .collect()
    }

    pub fn clear_logs(&self) {
        self.logs.borrow_mut().clear();
    }

    pub fn field(&self, id: NodeId, key: &str) -> Option<&str> {
        self.fields.get(&id)?.get(key).map(String::as_str)
    }

    pub fn set_field(&mut self, id: NodeId, key: &str, value: impl Into<String>) {
        self.fields
            .entry(id)
            .or_default()
            .insert(key.to_owned(), value.into());
    }

    #[allow(dead_code)]
    pub fn lines(&self, id: NodeId) -> &[(String, Value)] {
        self.lines.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn elements(&self, id: NodeId) -> &[Element] {
        self.elements.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn reset(&mut self) {
        self.outputs.clear();
        self.lines.clear();
        self.elements.clear();
        self.node_state.clear();
        self.messages.clear();
        self.last_eval = None;
    }

    pub fn scan(&mut self, registry: &mut NodeRegistry, graph: &mut Graph, force: bool) -> bool {
        if !force && self.last_scan.is_some_and(|at| at.elapsed() < SCAN_INTERVAL) {
            return false;
        }
        self.last_scan = Some(Instant::now());
        self.prune_messages();

        let mut changed = false;
        let mut loaded = 0;

        for path in script_files(&self.root) {
            let Some(stamp) = Stamp::read(&path) else {
                continue;
            };

            if self.stamps.get(&path) == Some(&stamp) {
                continue;
            }

            self.stamps.insert(path.clone(), stamp);

            match self.load_script(&path) {
                Ok((spec, script)) => {
                    let name = spec.name.clone();
                    registry.register_or_update(spec);
                    self.scripts.insert(name, script);
                    changed = true;
                    loaded += 1;
                }
                Err(error) => {
                    self.fail(format!("{error}"));
                }
            }
        }

        let removed: Vec<PathBuf> = self
            .stamps
            .keys()
            .filter(|path| !path.exists())
            .cloned()
            .collect();

        for path in removed {
            self.stamps.remove(&path);
            self.scripts.remove(&file_stem(&path));
            registry.remove_scripted(&path);
            changed = true;
            loaded += 1;
        }

        if changed {
            registry.sync_instances(graph);
            self.forget_missing(graph);
            self.notice(format!("loaded {loaded} script(s)"));
        }

        changed
    }

    pub fn evaluate(&mut self, graph: &Graph, registry: &NodeRegistry, force: bool) {
        if !force && self.last_eval.is_some_and(|at| at.elapsed() < EVAL_INTERVAL) {
            return;
        }
        self.last_eval = Some(Instant::now());

        self.forget_missing(graph);
        self.lines.clear();
        self.elements.clear();

        for id in evaluation_order(graph) {
            let Some(node) = graph.node(id) else {
                continue;
            };

            let inputs = self.gather_inputs(graph, node);
            let (init, evaluate, ui) = match registry
                .kind(node.kind)
                .and_then(|kind| self.scripts.get(&kind.name))
            {
                Some(script) => (
                    script.init.clone(),
                    script.evaluate.clone(),
                    script.ui.clone(),
                ),
                None => (None, None, None),
            };

            let outputs = match evaluate {
                Some(function) => self.call_node(id, function, init, node, &inputs),
                None => inputs.clone(),
            };

            self.call_ui(id, ui, node, &inputs);
            self.store(id, node, inputs, outputs);
        }
    }

    fn store(
        &mut self,
        id: NodeId,
        node: &crate::graph::Node,
        inputs: Vec<Value>,
        outputs: Vec<Value>,
    ) {
        let (names, values) = if node.outputs.is_empty() {
            (&node.inputs, &inputs)
        } else {
            (&node.outputs, &outputs)
        };

        let lines = names
            .iter()
            .zip(values.iter())
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();

        self.outputs.insert(id, outputs);
        self.lines.insert(id, lines);
    }

    fn gather_inputs(&self, graph: &Graph, node: &crate::graph::Node) -> Vec<Value> {
        (0..node.inputs.len())
            .map(|index| {
                graph
                    .links
                    .iter()
                    .find(|link| link.to.node == node.id && link.to.index == index)
                    .and_then(|link| self.outputs.get(&link.from.node)?.get(link.from.index))
                    .cloned()
                    .unwrap_or(Value::Nil)
            })
            .collect()
    }

    fn call_node(
        &mut self,
        id: NodeId,
        function: Function,
        init: Option<Function>,
        node: &crate::graph::Node,
        inputs: &[Value],
    ) -> Vec<Value> {
        let state = match self.node_state.get(&id) {
            Some(state) => state.clone(),
            None => {
                let state = match &init {
                    Some(init) => match self.guarded(init, ()) {
                        Ok(value) => value,
                        Err(error) => {
                            self.fail(format!("init: {error}"));
                            LuaValue::Nil
                        }
                    },
                    None => LuaValue::Nil,
                };

                self.node_state.insert(id, state.clone());
                state
            }
        };

        let Some(table) = self.inputs_table(node, inputs) else {
            return Vec::new();
        };

        let Some(fields) = self.fields_table(id) else {
            return Vec::new();
        };

        match self.guarded_multi(&function, (table, state, fields)) {
            Ok(result) => outputs_from(result, &node.outputs),
            Err(error) => {
                self.fail(format!("{error}"));
                Vec::new()
            }
        }
    }

    fn inputs_table(&mut self, node: &crate::graph::Node, inputs: &[Value]) -> Option<Table> {
        let table = match self.lua.create_table() {
            Ok(table) => table,
            Err(error) => {
                self.fail(format!("table: {error}"));
                return None;
            }
        };

        for (name, value) in node.inputs.iter().zip(inputs.iter()) {
            match value.to_lua(&self.lua) {
                Ok(value) => {
                    if let Err(error) = table.set(name.as_str(), value) {
                        self.fail(format!("input {name}: {error}"));
                    }
                }
                Err(error) => self.fail(format!("input {name}: {error}")),
            }
        }

        Some(table)
    }

    fn fields_table(&mut self, id: NodeId) -> Option<Table> {
        let table = match self.lua.create_table() {
            Ok(table) => table,
            Err(error) => {
                self.fail(format!("fields: {error}"));
                return None;
            }
        };

        let values = self.fields.get(&id).cloned();

        if let Some(values) = values {
            for (key, value) in &values {
                if let Err(error) = table.set(key.as_str(), value.as_str()) {
                    self.fail(format!("поле {key}: {error}"));
                }
            }
        }

        Some(table)
    }

    fn call_ui(
        &mut self,
        id: NodeId,
        ui: Option<Function>,
        node: &crate::graph::Node,
        inputs: &[Value],
    ) {
        let Some(function) = ui else {
            return;
        };

        let Some(table) = self.inputs_table(node, inputs) else {
            return;
        };

        let state = self.node_state.get(&id).cloned().unwrap_or(LuaValue::Nil);
        let Some(fields) = self.fields_table(id) else {
            return;
        };

        match self.guarded_multi(&function, (table, state, fields)) {
            Ok(result) => {
                let elements = result.front().map(elements::list_from_lua).unwrap_or_default();
                self.elements.insert(id, elements);
            }
            Err(error) => self.fail(format!("ui: {error}")),
        }
    }

    fn guarded<R: mlua::FromLuaMulti>(
        &mut self,
        function: &Function,
        args: impl mlua::IntoLuaMulti,
    ) -> mlua::Result<R> {
        self.clock
            .store(now_ms() + SCRIPT_BUDGET_MS, Ordering::Relaxed);
        let result = function.call::<R>(args);
        self.clock.store(0, Ordering::Relaxed);
        result
    }

    fn guarded_multi(
        &mut self,
        function: &Function,
        args: impl mlua::IntoLuaMulti,
    ) -> mlua::Result<MultiValue> {
        self.clock
            .store(now_ms() + SCRIPT_BUDGET_MS, Ordering::Relaxed);
        let result = function.call::<MultiValue>(args);
        self.clock.store(0, Ordering::Relaxed);
        result
    }

    fn load_script(&self, path: &Path) -> Result<(KindSpec, Script), String> {
        let source = fs::read_to_string(path).map_err(|error| format!("{error}"))?;
        let label = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("script")
            .to_owned();

        let table: Table = self
            .lua
            .load(&source)
            .set_name(label)
            .eval()
            .map_err(|error| error.to_string())?;

        let name = field::<String>(&table, "name")?.unwrap_or_else(|| file_stem(path));
        let category = field::<String>(&table, "category")?.unwrap_or_else(|| "Lua".to_owned());
        let inputs = field::<Vec<String>>(&table, "inputs")?.unwrap_or_default();
        let outputs = field::<Vec<String>>(&table, "outputs")?.unwrap_or_default();

        let script = Script {
            init: field::<Function>(&table, "init")?,
            evaluate: field::<Function>(&table, "evaluate")?,
            ui: field::<Function>(&table, "ui")?,
        };

        let spec = KindSpec {
            name,
            category,
            inputs,
            outputs,
            script: Some(path.to_path_buf()),
        };

        Ok((spec, script))
    }

    fn forget_missing(&mut self, graph: &Graph) {
        let live: HashSet<NodeId> = graph.nodes.iter().map(|node| node.id).collect();
        self.outputs.retain(|id, _| live.contains(id));
        self.elements.retain(|id, _| live.contains(id));
        self.lines.retain(|id, _| live.contains(id));
        self.node_state.retain(|id, _| live.contains(id));
        self.fields.retain(|id, _| live.contains(id));
    }

    fn notice(&mut self, text: String) {
        self.push(text, false);
    }

    fn fail(&mut self, text: String) {
        self.push(text, true);
    }

    fn push(&mut self, text: String, error: bool) {
        self.messages.push(Message {
            text: text.clone(),
            at: Instant::now(),
            error,
        });

        if self.messages.len() > MAX_MESSAGES {
            self.messages.remove(0);
        }

        let mut logs = self.logs.borrow_mut();
        logs.push(Log { text, error });

        if logs.len() > MAX_LOGS {
            let overflow = logs.len() - MAX_LOGS;
            logs.drain(0..overflow);
        }
    }

    fn prune_messages(&mut self) {
        self.messages.retain(|message| message.at.elapsed() < MESSAGE_TTL);
    }
}

fn install(lua: &Lua, logs: &Rc<RefCell<Vec<Log>>>) -> mlua::Result<()> {
    let sink = Rc::clone(logs);
    let print = lua.create_function(move |_, args: Variadic<LuaValue>| {
        let text = args.iter().map(value_text).collect::<Vec<_>>().join(" ");
        let mut logs = sink.borrow_mut();
        logs.push(Log { text, error: false });

        if logs.len() > MAX_LOGS {
            let overflow = logs.len() - MAX_LOGS;
            logs.drain(0..overflow);
        }

        Ok(())
    })?;
    lua.globals().set("print", print)?;

    let nodera = lua.create_table()?;
    nodera.set(
        "read_file",
        lua.create_function(|_, path: String| Ok(read_file(&path)))?,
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

fn resolve_path(path: &str) -> Result<PathBuf, String> {
    if path.trim().is_empty() {
        return Err("пустой путь".to_owned());
    }

    let candidate = Path::new(path);

    if candidate.is_absolute() {
        return Err(format!("путь должен быть относительным: {path}"));
    }

    if candidate
        .components()
        .any(|component| component == Component::ParentDir)
    {
        return Err(format!("путь не может содержать '..': {path}"));
    }

    let base = std::env::current_dir().map_err(|error| error.to_string())?;
    Ok(base.join(candidate))
}

fn read_file(path: &str) -> (Option<String>, Option<String>) {
    let full = match resolve_path(path) {
        Ok(full) => full,
        Err(error) => return (None, Some(error)),
    };

    if let Ok(meta) = fs::metadata(&full)
        && meta.len() > MAX_READ
    {
        return (None, Some(format!("{}: файл больше 8 МБ", full.display())));
    }

    match fs::read_to_string(&full) {
        Ok(text) => (Some(text), None),
        Err(error) => (None, Some(format!("{}: {error}", full.display()))),
    }
}

fn write_file(path: &str, text: &str) -> (Option<bool>, Option<String>) {
    let full = match resolve_path(path) {
        Ok(full) => full,
        Err(error) => return (None, Some(error)),
    };

    if let Some(parent) = full.parent()
        && let Err(error) = fs::create_dir_all(parent)
    {
        return (None, Some(format!("{}: {error}", parent.display())));
    }

    match fs::write(&full, text) {
        Ok(()) => (Some(true), None),
        Err(error) => (None, Some(format!("{}: {error}", full.display()))),
    }
}

fn field<T: mlua::FromLua>(table: &Table, key: &str) -> Result<Option<T>, String> {
    table
        .get::<Option<T>>(key)
        .map_err(|error| format!("{key}: {error}"))
}

fn outputs_from(result: MultiValue, names: &[String]) -> Vec<Value> {
    if names.is_empty() {
        return Vec::new();
    }

    if let Some(LuaValue::Table(table)) = result.front()
        && result.len() == 1
    {
        return outputs_from_table(table, names);
    }

    result.iter().take(names.len()).map(Value::from_lua).collect()
}

fn outputs_from_table(table: &Table, names: &[String]) -> Vec<Value> {
    let mut values = vec![Value::Nil; names.len()];
    let mut named = false;

    for (index, name) in names.iter().enumerate() {
        match table.get::<LuaValue>(name.as_str()) {
            Ok(LuaValue::Nil) => {}
            Ok(value) => {
                values[index] = Value::from_lua(&value);
                named = true;
            }
            Err(_) => {}
        }
    }

    if named {
        return values;
    }

    for (index, value) in table
        .clone()
        .sequence_values::<LuaValue>()
        .filter_map(Result::ok)
        .enumerate()
    {
        if index >= values.len() {
            break;
        }
        values[index] = Value::from_lua(&value);
    }

    values
}

fn evaluation_order(graph: &Graph) -> Vec<NodeId> {
    let mut pending: HashMap<NodeId, usize> = graph
        .nodes
        .iter()
        .map(|node| (node.id, 0usize))
        .collect();

    for link in &graph.links {
        if link.from.node != link.to.node
            && let Some(count) = pending.get_mut(&link.to.node)
        {
            *count += 1;
        }
    }

    let mut queue: Vec<NodeId> = graph
        .nodes
        .iter()
        .filter(|node| pending[&node.id] == 0)
        .map(|node| node.id)
        .collect();

    let mut order = Vec::with_capacity(graph.nodes.len());
    let mut seen = HashSet::new();

    while let Some(id) = queue.pop() {
        if !seen.insert(id) {
            continue;
        }
        order.push(id);

        for link in graph.links.iter().filter(|link| link.from.node == id) {
            if let Some(count) = pending.get_mut(&link.to.node) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    queue.push(link.to.node);
                }
            }
        }
    }

    for node in &graph.nodes {
        if seen.insert(node.id) {
            order.push(node.id);
        }
    }

    order
}

fn script_files(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };

    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "luau"))
        .collect();

    files.sort();
    files
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("script")
        .to_owned()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONST: &str = r#"
return {
    name = "Const",
    category = "Test",
    outputs = { "value" },
    evaluate = function()
        return { value = 7 }
    end,
}
"#;

    fn double(times: &str) -> String {
        format!(
            r#"
return {{
    name = "Double",
    category = "Test",
    inputs = {{ "value" }},
    outputs = {{ "result" }},
    evaluate = function(inputs)
        return {{ result = (inputs.value or 0) * {times} }}
    end,
}}
"#
        )
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = PathBuf::from(".build").join("luau-tests").join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn written(dir: &Path, name: &str, source: &str) {
        fs::write(dir.join(name), source).unwrap();
    }

    fn chain(dir: &Path) -> (LuauEngine, NodeRegistry, Graph, NodeId) {
        let mut engine = LuauEngine::new(dir);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        engine.scan(&mut registry, &mut graph, true);

        let source = registry
            .instantiate(&mut graph, registry.id_of("Const").expect("Const"), (0.0, 0.0))
            .expect("source node");
        let sink = registry
            .instantiate(&mut graph, registry.id_of("Double").expect("Double"), (200.0, 0.0))
            .expect("sink node");
        assert!(graph.link(source, 0, sink, 0));

        engine.evaluate(&graph, &registry, true);
        (engine, registry, graph, sink)
    }

    #[test]
    fn a_script_registers_a_kind_and_feeds_the_graph() {
        let dir = scratch("evaluate");
        written(&dir, "const.luau", CONST);
        written(&dir, "double.luau", &double("2"));

        let (engine, _, _, sink) = chain(&dir);
        let lines = engine.lines(sink);

        assert_eq!(engine.script_count(), 2);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].0, "result");
        assert_eq!(lines[0].1, Value::Number(14.0));
    }

    fn panel(ui: &str) -> String {
        format!(
            r#"
return {{
    name = "Panel",
    category = "Test",
    inputs = {{ "value" }},
    outputs = {{}},
    ui = {ui},
}}
"#
        )
    }

    fn with_panel(dir: &Path, ui: &str) -> (LuauEngine, NodeRegistry, Graph, NodeId) {
        written(dir, "const.luau", CONST);
        written(dir, "double.luau", &double("2"));
        written(dir, "panel.luau", &panel(ui));

        let (mut engine, registry, mut graph, sink) = chain(dir);
        let panel = registry
            .instantiate(&mut graph, registry.id_of("Panel").expect("Panel"), (400.0, 0.0))
            .expect("panel node");
        assert!(graph.link(sink, 0, panel, 0));

        engine.evaluate(&graph, &registry, true);
        (engine, registry, graph, panel)
    }

    #[test]
    fn a_ui_function_fills_the_node_body_with_elements() {
        let dir = scratch("ui");
        let ui = r#"function(inputs)
        return {
            { type = "text", value = "got " .. tostring(inputs.value) },
            { type = "image", source = "assets/logo.png", height = 40 },
        }
    end"#;

        let (engine, _, _, panel) = with_panel(&dir, ui);
        let elements = engine.elements(panel);

        assert_eq!(elements.len(), 2);
        assert_eq!(
            elements[0],
            Element::Text {
                value: "got 14".to_owned(),
                size: crate::elements::DEFAULT_TEXT_SIZE,
                color: None,
            }
        );
        assert!(
            matches!(&elements[1], Element::Image { source, height, .. }
                if source == "assets/logo.png" && *height == 40.0)
        );
        assert!((crate::elements::height(elements) - 73.55).abs() < 1e-9);
    }

    #[test]
    fn a_failing_ui_reports_a_message_and_leaves_the_body_empty() {
        let dir = scratch("ui-broken");
        let ui = r#"function()
        error("boom")
    end"#;

        let (engine, _, _, panel) = with_panel(&dir, ui);

        assert!(engine.elements(panel).is_empty());
        assert!(
            engine
                .messages()
                .any(|(text, error)| error && text.starts_with("ui:"))
        );
    }

    #[test]
    fn an_edited_script_is_picked_up_without_a_restart() {
        let dir = scratch("reload");
        written(&dir, "const.luau", CONST);
        written(&dir, "double.luau", &double("2"));

        let (mut engine, mut registry, mut graph, sink) = chain(&dir);
        assert_eq!(engine.lines(sink)[0].1, Value::Number(14.0));

        written(&dir, "double.luau", &double("300"));
        assert!(engine.scan(&mut registry, &mut graph, true));
        engine.evaluate(&graph, &registry, true);

        assert_eq!(engine.lines(sink)[0].1, Value::Number(2100.0));
    }

    #[test]
    fn a_broken_script_reports_a_message_and_registers_nothing() {
        let dir = scratch("broken");
        written(&dir, "broken.luau", "return { name = ");

        let mut engine = LuauEngine::new(&dir);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        engine.scan(&mut registry, &mut graph, true);

        assert!(registry.id_of("broken").is_none());
        assert_eq!(engine.script_count(), 0);
        assert!(engine.messages().next().is_some());
    }

    #[test]
    fn a_kind_without_script_passes_its_input_through() {
        let dir = scratch("passthrough");
        let mut engine = LuauEngine::new(&dir);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        engine.scan(&mut registry, &mut graph, true);

        let source = registry
            .instantiate(&mut graph, registry.id_of("Source").expect("Source"), (0.0, 0.0))
            .expect("source node");
        let add = registry
            .instantiate(&mut graph, registry.id_of("Add").expect("Add"), (200.0, 0.0))
            .expect("add node");
        graph.link(source, 0, add, 0);

        engine.evaluate(&graph, &registry, true);

        assert!(engine.lines(source).is_empty());
        assert_eq!(engine.lines(add).len(), 1);
    }

    #[test]
    fn fields_reach_evaluate_and_ui() {
        let dir = scratch("fields");
        written(
            &dir,
            "typed.luau",
            r#"
return {
    name = "Typed",
    category = "Test",
    inputs = {},
    outputs = { "value" },
    evaluate = function(inputs, state, fields)
        return { value = tonumber(fields.n) or 0 }
    end,
    ui = function(inputs, state, fields)
        return { { type = "number_input", key = "n", value = fields.n or "0" } }
    end,
}
"#,
        );

        let mut engine = LuauEngine::new(&dir);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        engine.scan(&mut registry, &mut graph, true);

        let id = registry
            .instantiate(&mut graph, registry.id_of("Typed").expect("Typed"), (0.0, 0.0))
            .expect("typed node");

        engine.evaluate(&graph, &registry, true);
        assert_eq!(engine.lines(id)[0].1, Value::Number(0.0));
        assert!(
            matches!(&engine.elements(id)[0], Element::NumberInput { value, .. } if value == "0")
        );

        engine.set_field(id, "n", "21");
        engine.evaluate(&graph, &registry, true);

        assert_eq!(engine.lines(id)[0].1, Value::Number(21.0));
        assert!(
            matches!(&engine.elements(id)[0], Element::NumberInput { value, .. } if value == "21")
        );
        assert_eq!(engine.field(id, "n"), Some("21"));
    }

    #[test]
    fn print_and_engine_notes_land_in_the_console_log() {
        let dir = scratch("logs");
        written(
            &dir,
            "shout.luau",
            r#"
return {
    name = "Shout",
    category = "Test",
    outputs = { "value" },
    evaluate = function()
        print("print: hi", 42)
        return { value = 1 }
    end,
}
"#,
        );

        let mut engine = LuauEngine::new(&dir);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        engine.scan(&mut registry, &mut graph, true);

        registry
            .instantiate(&mut graph, registry.id_of("Shout").expect("Shout"), (0.0, 0.0))
            .expect("shout node");

        engine.evaluate(&graph, &registry, true);

        let logs = engine.logs();
        assert!(logs.iter().any(|(text, _)| text == "print: hi 42"));
        assert!(logs.iter().any(|(text, _)| text.starts_with("loaded")));

        engine.clear_logs();
        assert!(engine.logs().is_empty());
    }

    #[test]
    fn scripts_can_read_and_write_files_but_not_escape_the_project() {
        let dir = scratch("files");
        written(
            &dir,
            "fileapi.luau",
            r#"
return {
    name = "FileApi",
    category = "Test",
    outputs = { "written", "read", "escaped" },
    evaluate = function()
        local ok = nodera.write_file(".build/luau-tests/files/box.txt", "hello")
        local text = nodera.read_file(".build/luau-tests/files/box.txt")
        local outside, err = nodera.read_file("../outside.txt")
        return {
            written = ok == true,
            read = text,
            escaped = outside == nil and err ~= nil,
        }
    end,
}
"#,
        );

        let mut engine = LuauEngine::new(&dir);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        engine.scan(&mut registry, &mut graph, true);

        let id = registry
            .instantiate(&mut graph, registry.id_of("FileApi").expect("FileApi"), (0.0, 0.0))
            .expect("file api node");

        engine.evaluate(&graph, &registry, true);

        let lines = engine.lines(id);
        assert_eq!(lines[0].1, Value::Bool(true));
        assert_eq!(lines[1].1, Value::Text("hello".to_owned()));
        assert_eq!(lines[2].1, Value::Bool(true));

        let _ = fs::remove_file(dir.join("box.txt"));
    }
}
