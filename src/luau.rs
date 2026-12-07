mod api;
pub mod bytes;
mod decode;
mod graph;
mod http;
mod io;
mod list;
mod native;
mod process;
mod regex;
mod script;
mod value;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mlua::{Function, Lua, MultiValue, Table, Value as LuaValue, VmState};
use rust_i18n::t;

use crate::composite::{self, Composite};
use crate::elements::{self, Element};
use crate::graph::{Graph, NodeId};
use crate::nodes::NodeRegistry;

use graph::{evaluation_order, outputs_from};
use script::{Stamp, Script, composite_files, file_stem, script_files};

pub use bytes::Bytes;
pub use value::Value;

pub const SCAN_INTERVAL: Duration = Duration::from_millis(250);
pub const EVAL_INTERVAL: Duration = Duration::from_millis(100);
pub const MESSAGE_TTL: Duration = Duration::from_secs(10);
pub const PROCESS_GRACE: Duration = Duration::from_secs(30);
#[cfg(test)]
const SCRIPT_BUDGET_MS: u64 = 1_000;
#[cfg(not(test))]
const SCRIPT_BUDGET_MS: u64 = 50;
const MAX_MESSAGES: usize = 4;
const MAX_LOGS: usize = 500;
const MAX_READ: u64 = 8 * 1024 * 1024;
const MAX_NESTING: u8 = 8;
const SCOPE_STEP: u64 = 1 << 32;
const REPORT_LINES: usize = 12;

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
    scoped_fields: HashMap<NodeId, BTreeMap<String, String>>,
    durations: HashMap<NodeId, f64>,
    messages: Vec<Message>,
    skipped: HashSet<NodeId>,
    gates: HashMap<NodeId, bool>,
    logs: Rc<RefCell<Vec<Log>>>,
    clock: Arc<AtomicU64>,
    processes: process::Processes,
    drain: Option<Instant>,
    last_scan: Option<Instant>,
    last_eval: Option<Instant>,
    last_ui: Option<Instant>,
    revision: u64,
    last_ui_stamp: Option<u64>,
    ui_calls: u64,
    next_base: u64,
    nesting: u8,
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
            scoped_fields: HashMap::new(),
            durations: HashMap::new(),
            messages: Vec::new(),
            skipped: HashSet::new(),
            gates: HashMap::new(),
            logs: Rc::clone(&logs),
            clock: Arc::clone(&clock),
            processes: process::Processes::new(clock),
            drain: None,
            last_scan: None,
            last_eval: None,
            last_ui: None,
            revision: 0,
            last_ui_stamp: None,
            ui_calls: 0,
            next_base: SCOPE_STEP,
            nesting: 0,
        };

        if let Err(error) = api::install(&engine.lua, &logs, &engine.clock, &engine.processes) {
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

    pub fn root(&self) -> &std::path::Path {
        &self.root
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

    pub fn fields(&self) -> &HashMap<NodeId, BTreeMap<String, String>> {
        &self.fields
    }

    pub fn fields_mut(&mut self) -> &mut HashMap<NodeId, BTreeMap<String, String>> {
        &mut self.fields
    }

    pub fn restore_fields(&mut self, values: HashMap<NodeId, BTreeMap<String, String>>) {
        self.fields = values;
    }

    #[allow(dead_code)]
    pub fn lines(&self, id: NodeId) -> &[(String, Value)] {
        self.lines.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn elements(&self, id: NodeId) -> &[Element] {
        self.elements.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    #[allow(dead_code)]
    pub fn ui_calls(&self) -> u64 {
        self.ui_calls
    }

    pub fn duration(&self, id: NodeId) -> Option<f64> {
        self.durations.get(&id).copied()
    }

    pub fn clear(&mut self) {
        self.reset();
        self.fields.clear();
        self.durations.clear();
        self.clear_logs();
        self.last_scan = None;
    }

    pub fn reset(&mut self) {
        self.outputs.clear();
        self.lines.clear();
        self.elements.clear();
        self.node_state.clear();
        self.durations.clear();
        self.skipped.clear();
        self.gates.clear();
        self.messages.clear();
        self.scoped_fields.clear();
        self.next_base = SCOPE_STEP;
        self.nesting = 0;
        self.last_eval = None;
        self.last_ui = None;
        self.revision = self.revision.wrapping_add(1);
        self.processes.kill_all();
        self.processes.sweep();
        self.drain = None;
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

        for path in composite_files(&self.root) {
            let Some(stamp) = Stamp::read(&path) else {
                continue;
            };

            if self.stamps.get(&path) == Some(&stamp) {
                continue;
            }

            self.stamps.insert(path.clone(), stamp);

            match composite::load(&path) {
                Ok(composite) => {
                    registry.register_or_update(composite::spec(composite));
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
            self.revision = self.revision.wrapping_add(1);
        }

        changed
    }

    pub fn begin_run(&mut self, graph: &Graph) -> Vec<NodeId> {
        self.forget_missing(graph);
        self.lines.clear();
        self.elements.clear();
        self.skipped.clear();
        self.gates.clear();
        self.last_eval = Some(Instant::now());

        evaluation_order(graph)
    }

    pub fn is_skipped(&self, id: NodeId) -> bool {
        self.skipped.contains(&id)
    }

    pub fn finish_run(&mut self) {
        let running = self.processes.running();

        if running == 0 {
            return;
        }

        self.drain = Some(Instant::now() + PROCESS_GRACE);
        self.notice(t!("message.process_waiting", count = running).to_string());
    }

    pub fn is_draining(&self) -> bool {
        self.drain.is_some()
    }

    pub fn kill_processes(&mut self) {
        self.drain = None;
        self.processes.kill_all();
    }

    pub fn poll_processes(&mut self) {
        let Some(until) = self.drain else {
            return;
        };

        let running = self.processes.running();

        if running > 0 && Instant::now() < until {
            return;
        }

        self.drain = None;

        let reports = self.processes.reports();
        let mut failed = 0;

        for report in &reports {
            let code = report.code.unwrap_or(-1);
            let text = match report.code {
                Some(code) => t!(
                    "message.process_done",
                    command = report.command,
                    code = code,
                    ms = format!("{:.1}", report.ms)
                )
                .to_string(),
                None => t!(
                    "message.process_running",
                    command = report.command,
                    ms = format!("{:.1}", report.ms)
                )
                .to_string(),
            };

            if code != 0 {
                failed += 1;
            }

            self.log_line(text, code != 0);
            self.report_stream("stdout", &report.out);
            self.report_stream("stderr", &report.err);
        }

        let text = t!(
            "message.process_summary",
            total = reports.len(),
            failed = failed
        )
        .to_string();
        self.notice(text);
        self.processes.sweep();
    }

    fn report_stream(&mut self, name: &str, text: &str) {
        if text.trim().is_empty() {
            return;
        }

        let lines: Vec<&str> = text.lines().take(REPORT_LINES).collect();
        let skipped = text.lines().count().saturating_sub(lines.len());
        let mut body = lines.join("\n");

        if skipped > 0 {
            body.push_str(&t!("message.process_more", count = skipped).to_string());
        }

        self.log_line(format!("{name}: {body}"), false);
    }

    pub fn flag(&self, id: NodeId) -> Option<bool> {
        self.gates.get(&id).copied()
    }

    fn gate_open(&self, graph: &Graph, node: &crate::graph::Node) -> bool {
        let Some(parent) = node.parent else {
            return true;
        };

        if graph.node(parent).is_none() {
            return true;
        }

        self.gates.get(&parent).copied().unwrap_or(true)
    }

    fn skip_node(&mut self, node: &crate::graph::Node) {
        self.skipped.insert(node.id);
        self.elements.remove(&node.id);
        self.lines.remove(&node.id);
        self.durations.remove(&node.id);

        if node.container {
            self.gates.insert(node.id, false);
        }

        let value = if node.container {
            Value::Bool(false)
        } else {
            Value::Nil
        };

        self.outputs.insert(node.id, vec![value; node.outputs.len()]);
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn evaluate_node(&mut self, graph: &Graph, registry: &NodeRegistry, id: NodeId) {
        let Some(node) = graph.node(id) else {
            return;
        };

        if !self.gate_open(graph, node) {
            self.skip_node(node);
            return;
        }

        self.skipped.remove(&id);

        let started = Instant::now();
        let inputs = self.gather_inputs(graph, node);
        let composite = registry.kind(node.kind).and_then(|kind| kind.composite.clone());

        let outputs = if let Some(composite) = composite {
            self.run_composite(&composite, registry, &inputs)
        } else {
            let (init, evaluate, ui) = self.callbacks(registry, node);

            if node.container {
                self.gates.insert(id, run_of(&inputs));
            }

            let outputs = match evaluate {
                Some(function) => self.call_node(id, function, init, node, &inputs),
                None => inputs.clone(),
            };

            self.call_ui(id, ui, node, &inputs);
            outputs
        };

        self.store(id, node, inputs, outputs);
        self.durations
            .insert(id, started.elapsed().as_secs_f64() * 1000.0);
    }

    fn run_composite(
        &mut self,
        composite: &Composite,
        registry: &NodeRegistry,
        inputs: &[Value],
    ) -> Vec<Value> {
        if self.nesting >= MAX_NESTING {
            self.fail(
                rust_i18n::t!("error.group_depth", name = composite.name.as_str()).to_string(),
            );
            return vec![Value::Nil; composite.outputs.len()];
        }

        let base = self.next_base;
        self.next_base += SCOPE_STEP;

        let scope = match composite::scope(composite, registry, base) {
            Ok(scope) => scope,
            Err(error) => {
                self.fail(error);
                return vec![Value::Nil; composite.outputs.len()];
            }
        };

        self.scoped_fields.extend(scope.fields.iter().map(|(id, values)| (*id, values.clone())));

        for (index, param) in scope.ins.iter().enumerate() {
            let value = inputs.get(index).cloned().unwrap_or(Value::Nil);
            self.outputs.insert(*param, vec![value]);
            self.skipped.remove(param);
        }

        self.nesting += 1;

        for id in evaluation_order(&scope.graph) {
            if scope.ins.contains(&id) {
                continue;
            }

            self.evaluate_node(&scope.graph, registry, id);
        }

        self.nesting -= 1;

        scope
            .outs
            .iter()
            .map(|id| {
                scope
                    .graph
                    .node(*id)
                    .map(|node| self.gather_inputs(&scope.graph, node))
                    .and_then(|values| values.into_iter().next())
                    .unwrap_or(Value::Nil)
            })
            .collect()
    }

    #[cfg(test)]
    pub fn evaluate(&mut self, graph: &Graph, registry: &NodeRegistry, force: bool) {
        if !force && self.last_eval.is_some_and(|at| at.elapsed() < EVAL_INTERVAL) {
            return;
        }

        for id in self.begin_run(graph) {
            self.evaluate_node(graph, registry, id);
        }
    }

    pub fn refresh_ui(&mut self, graph: &Graph, registry: &NodeRegistry, force: bool) {
        if !force && self.last_ui.is_some_and(|at| at.elapsed() < EVAL_INTERVAL) {
            return;
        }

        let stamp = self.ui_stamp(graph);

        if !force && self.last_ui_stamp == Some(stamp) {
            self.last_ui = Some(Instant::now());
            return;
        }

        self.last_ui = Some(Instant::now());
        self.last_ui_stamp = Some(stamp);

        self.forget_missing(graph);
        self.elements.clear();

        for id in evaluation_order(graph) {
            let Some(node) = graph.node(id) else {
                continue;
            };

            if !self.gate_open(graph, node) {
                self.skip_node(node);
                continue;
            }

            self.skipped.remove(&id);

            let inputs = self.gather_inputs(graph, node);
            let (_, _, ui) = self.callbacks(registry, node);
            self.call_ui(id, ui, node, &inputs);
        }
    }

    fn ui_stamp(&self, graph: &Graph) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        self.revision.hash(&mut hasher);

        for node in &graph.nodes {
            node.id.hash(&mut hasher);
            node.kind.hash(&mut hasher);
            node.title.hash(&mut hasher);
            node.inputs.hash(&mut hasher);
            node.outputs.hash(&mut hasher);
            node.container.hash(&mut hasher);
            node.parent.hash(&mut hasher);
        }

        for link in &graph.links {
            (link.from.node, link.from.index).hash(&mut hasher);
            (link.to.node, link.to.index).hash(&mut hasher);
        }

        for (id, map) in &self.fields {
            id.hash(&mut hasher);

            for (key, value) in map {
                key.hash(&mut hasher);
                value.hash(&mut hasher);
            }
        }

        hasher.finish()
    }

    fn callbacks(
        &self,
        registry: &NodeRegistry,
        node: &crate::graph::Node,
    ) -> (Option<Function>, Option<Function>, Option<Function>) {
        match registry
            .kind(node.kind)
            .and_then(|kind| self.scripts.get(&kind.name))
        {
            Some(script) => (
                script.init.clone(),
                script.evaluate.clone(),
                script.ui.clone(),
            ),
            None => (None, None, None),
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
            .map(|(name, value)| (name.name.clone(), value.clone()))
            .collect();

        self.outputs.insert(id, outputs);
        self.lines.insert(id, lines);
        self.revision = self.revision.wrapping_add(1);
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
                    if let Err(error) = table.set(name.name.as_str(), value) {
                        self.fail(format!("input {}: {error}", name.name));
                    }
                }
                Err(error) => self.fail(format!("input {}: {error}", name.name)),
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

        let values = self
            .scoped_fields
            .get(&id)
            .or_else(|| self.fields.get(&id))
            .cloned();

        if let Some(values) = values {
            for (key, value) in &values {
                if let Err(error) = table.set(key.as_str(), value.as_str()) {
                    self.fail(
                        rust_i18n::t!("error.field", key = key.as_str(), error = error).to_string(),
                    );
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

        self.ui_calls = self.ui_calls.wrapping_add(1);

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

    fn log_line(&mut self, text: String, error: bool) {
        let mut logs = self.logs.borrow_mut();
        logs.push(Log { text, error });
        trim_logs(&mut logs);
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
        trim_logs(&mut logs);
    }

    fn prune_messages(&mut self) {
        self.messages.retain(|message| message.at.elapsed() < MESSAGE_TTL);
    }
}

fn trim_logs(logs: &mut Vec<Log>) {
    if logs.len() > MAX_LOGS {
        let overflow = logs.len() - MAX_LOGS;
        logs.drain(0..overflow);
    }
}

fn run_of(inputs: &[Value]) -> bool {
    match inputs.first() {
        Some(Value::Bool(run)) => *run,
        Some(Value::Nil) | None => true,
        Some(_) => false,
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::graph::{Port, PortKind};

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

    #[test]
    fn a_node_file_becomes_a_node_type_and_leaves_with_the_file() {
        let dir = scratch("composites");
        let file = dir.join("doubler.node");

        written(
            &dir,
            "doubler.node",
            "nodera-node|1\nname|Doubler\ncategory|Math\nnode|1|Group Input|0|0|170|0\nnode|2|Group Output|200|0|170|0\nlink|1|0|2|0\nfield|1|name|a\nfield|1|type|number\nfield|2|name|sum\nfield|2|type|number\n",
        );

        let mut engine = LuauEngine::new(&dir);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();

        engine.scan(&mut registry, &mut graph, true);

        let kind = registry.id_of("Doubler").expect("composite kind");
        let spec = registry.kind(kind).expect("kind by id");

        assert_eq!(spec.category, "Math");
        assert_eq!(spec.inputs, vec![Port::typed("a", "number")]);
        assert_eq!(spec.outputs, vec![Port::typed("sum", "number")]);
        assert!(spec.composite.is_some());

        let id = registry
            .instantiate(&mut graph, kind, (0.0, 0.0))
            .expect("node");
        assert_eq!(graph.node(id).expect("node").inputs.len(), 1);

        fs::remove_file(&file).unwrap();
        engine.scan(&mut registry, &mut graph, true);

        assert!(registry.id_of("Doubler").is_none());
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
                if source == &crate::elements::ImageSource::Path("assets/logo.png".to_owned()) && *height == 40.0)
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
    fn a_stopped_engine_still_refreshes_the_node_bodies() {
        let dir = scratch("ui-idle");
        let ui = r#"function(inputs)
        return {
            { type = "text", value = "idle " .. tostring(inputs.value) },
            { type = "file_input", key = "path" },
        }
    end"#;

        let (mut engine, registry, graph, panel) = with_panel(&dir, ui);
        engine.reset();
        assert!(engine.elements(panel).is_empty());

        engine.refresh_ui(&graph, &registry, true);

        assert_eq!(engine.elements(panel).len(), 2);
        assert!(matches!(
            &engine.elements(panel)[1],
            Element::FileInput { key, .. } if key == "path"
        ));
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
    fn scripts_read_and_write_files_including_absolute_paths() {
        let dir = scratch("files");
        let absolute = std::env::temp_dir()
            .join(format!("nodera-luau-{}.txt", std::process::id()))
            .to_string_lossy()
            .replace('\\', "/");

        written(
            &dir,
            "fileapi.luau",
            &format!(
                r#"
return {{
    name = "FileApi",
    category = "Test",
    outputs = {{ "written", "read", "outside" }},
    evaluate = function()
        local ok = nodera.write_file(".build/luau-tests/files/box.txt", "hello")
        local text = nodera.read_file(".build/luau-tests/files/box.txt")
        local wrote = nodera.write_file("{absolute}", "far")
        local outside = nodera.read_file("{absolute}")
        return {{
            written = ok == true,
            read = text,
            outside = wrote == true and outside == "far",
        }}
    end,
}}
"#
            ),
        );

        let mut engine = LuauEngine::new(&dir);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        engine.scan(&mut registry, &mut graph, true);

        let id = registry
            .instantiate(
                &mut graph,
                registry.id_of("FileApi").expect("FileApi"),
                (0.0, 0.0),
            )
            .expect("file api node");

        engine.evaluate(&graph, &registry, true);

        let lines = engine.lines(id);
        assert_eq!(lines[0].1, Value::Bool(true));
        assert_eq!(lines[1].1, Value::Text("hello".to_owned()));
        assert_eq!(lines[2].1, Value::Bool(true));

        let _ = fs::remove_file(dir.join("box.txt"));
        let _ = fs::remove_file(&absolute);
    }

    #[test]
    fn a_script_declares_port_types() {
        let dir = scratch("ports");
        written(
            &dir,
            "typed.luau",
            r#"
return {
    name = "Typed",
    category = "Test",
    help = "принимает a ( number ) , b ( string )",
    inputs = { { "a", "number" }, "b" },
    outputs = { { name = "result", type = "string" } },
    evaluate = function(inputs)
        return { result = tostring(inputs.a) .. tostring(inputs.b) }
    end,
}
"#,
        );

        let mut engine = LuauEngine::new(&dir);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        engine.scan(&mut registry, &mut graph, true);

        let kind = registry.id_of("Typed").expect("Typed");
        let spec = registry.kind(kind).expect("kind");

        assert_eq!(spec.inputs, vec![Port::typed("a", "number"), Port::new("b")]);
        assert_eq!(spec.outputs, vec![Port::typed("result", "string")]);
        assert_eq!(spec.help, "принимает a ( number ) , b ( string )");

        let id = registry
            .instantiate(&mut graph, kind, (0.0, 0.0))
            .expect("typed node");
        let node = graph.node(id).expect("node");

        assert_eq!(node.port_type(PortKind::Input, 0), Some("number"));
        assert_eq!(node.port_label(PortKind::Input, 0), Some("a"));
        assert_eq!(node.port_type(PortKind::Input, 1), None);
        assert_eq!(node.port_type(PortKind::Output, 0), Some("string"));
    }

    #[test]
    fn a_malformed_port_list_is_reported() {
        let dir = scratch("ports-broken");
        written(
            &dir,
            "broken.luau",
            r#"
return {
    name = "Broken",
    inputs = { a = "number" },
    evaluate = function(inputs)
        return {}
    end,
}
"#,
        );

        let mut engine = LuauEngine::new(&dir);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        engine.scan(&mut registry, &mut graph, true);

        assert!(registry.id_of("Broken").is_none());
        assert!(engine.logs().iter().any(|(text, error)| *error
            && text.contains("inputs")
            && text.contains("number")));
    }

    const FLAG: &str = r#"
return {
    name = "Flag",
    category = "Test",
    outputs = { { "value", "bool" } },
    evaluate = function(inputs, state, fields)
        return { value = fields.value == "true" }
    end,
}
"#;

    const ZONE: &str = r#"
return {
    name = "Zone",
    category = "Test",
    container = true,
    inputs = { { "run", "bool" } },
    outputs = { { "run", "bool" } },
}
"#;

    const TICK: &str = r#"
return {
    name = "Tick",
    category = "Test",
    outputs = { { "value", "number" } },
    evaluate = function()
        print("tick")
        return { value = 1 }
    end,
}
"#;

    fn zoned(dir: &Path, run: Option<&str>) -> (LuauEngine, NodeRegistry, Graph, NodeId, NodeId) {
        written(dir, "flag.luau", FLAG);
        written(dir, "zone.luau", ZONE);
        written(dir, "tick.luau", TICK);

        let mut engine = LuauEngine::new(dir);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        engine.scan(&mut registry, &mut graph, true);

        let zone = registry
            .instantiate(&mut graph, registry.id_of("Zone").expect("Zone"), (0.0, 0.0))
            .expect("zone node");
        let tick = registry
            .instantiate(
                &mut graph,
                registry.id_of("Tick").expect("Tick"),
                (200.0, 0.0),
            )
            .expect("tick node");

        graph.node_mut(tick).unwrap().parent = Some(zone);

        if let Some(value) = run {
            let flag = registry
                .instantiate(
                    &mut graph,
                    registry.id_of("Flag").expect("Flag"),
                    (-200.0, 0.0),
                )
                .expect("flag node");

            assert!(graph.link(flag, 0, zone, 0));
            engine.set_field(flag, "value", value);
        }

        engine.evaluate(&graph, &registry, true);
        (engine, registry, graph, zone, tick)
    }

    #[test]
    fn a_container_stays_out_of_the_values_until_it_is_linked() {
        let dir = scratch("zone-plain");
        let (engine, _, _, zone, tick) = zoned(&dir, None);

        assert!(!engine.is_skipped(zone));
        assert!(!engine.is_skipped(tick));
        assert_eq!(engine.lines(tick)[0].1, Value::Number(1.0));
    }

    #[test]
    fn a_closed_container_skips_the_nodes_inside_it() {
        let dir = scratch("zone-closed");
        let (engine, _, _, zone, tick) = zoned(&dir, Some("false"));

        assert!(!engine.is_skipped(zone));
        assert!(engine.is_skipped(tick));
        assert!(engine.lines(tick).is_empty());
        assert!(!engine.logs().iter().any(|(text, _)| text == "tick"));
    }

    #[test]
    fn an_open_container_runs_the_nodes_inside_it() {
        let dir = scratch("zone-open");
        let (engine, _, _, _, tick) = zoned(&dir, Some("true"));

        assert!(!engine.is_skipped(tick));
        assert_eq!(engine.lines(tick)[0].1, Value::Number(1.0));
        assert!(engine.logs().iter().any(|(text, _)| text == "tick"));
    }

    #[test]
    fn a_closed_container_slams_shut_the_containers_inside_it() {
        let dir = scratch("zone-nested");
        written(&dir, "flag.luau", FLAG);
        written(&dir, "zone.luau", ZONE);
        written(&dir, "tick.luau", TICK);

        let mut engine = LuauEngine::new(&dir);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        engine.scan(&mut registry, &mut graph, true);

        let outer = registry
            .instantiate(&mut graph, registry.id_of("Zone").expect("Zone"), (0.0, 0.0))
            .expect("outer");
        let inner = registry
            .instantiate(
                &mut graph,
                registry.id_of("Zone").expect("Zone"),
                (100.0, -400.0),
            )
            .expect("inner");
        let tick = registry
            .instantiate(
                &mut graph,
                registry.id_of("Tick").expect("Tick"),
                (200.0, -400.0),
            )
            .expect("tick");
        let flag = registry
            .instantiate(
                &mut graph,
                registry.id_of("Flag").expect("Flag"),
                (-200.0, 0.0),
            )
            .expect("flag");

        assert!(graph.link(flag, 0, outer, 0));
        engine.set_field(flag, "value", "false");

        graph.node_mut(inner).unwrap().parent = Some(outer);
        graph.node_mut(tick).unwrap().parent = Some(inner);

        engine.evaluate(&graph, &registry, true);

        assert!(!engine.is_skipped(outer));
        assert!(engine.is_skipped(inner));
        assert!(engine.is_skipped(tick));
        assert!(!engine.logs().iter().any(|(text, _)| text == "tick"));
    }

    #[test]
    fn every_script_in_the_nodes_folder_loads() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("nodes");
        let engine = LuauEngine::new(&root);
        let mut failures = Vec::new();

        for path in script_files(&root) {
            if let Err(error) = engine.load_script(&path) {
                failures.push(format!("{}: {error}", path.display()));
            }
        }

        assert!(failures.is_empty(), "{failures:#?}");
    }

    #[cfg(windows)]
    #[test]
    fn a_run_waits_for_its_processes_and_reports_them() {
        let dir = scratch("drain");
        let mut engine = LuauEngine::new(&dir);

        engine
            .lua
            .load("nodera.spawn('cmd', {'/C', 'echo drained'})")
            .exec()
            .expect("spawn");

        engine.finish_run();
        assert!(engine.is_draining());

        for _ in 0..400 {
            engine.poll_processes();

            if !engine.is_draining() {
                break;
            }

            std::thread::sleep(Duration::from_millis(25));
        }

        assert!(!engine.is_draining());

        let logs = engine.logs();
        assert!(
            logs.iter().any(|(text, _)| text.contains("exit 0")),
            "{logs:?}"
        );
        assert!(
            logs.iter().any(|(text, _)| text.contains("drained")),
            "{logs:?}"
        );
    }

    #[test]
    fn every_node_script_in_the_repository_runs() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("nodes");
        let dir = scratch("lines");
        let file = dir.join("lines.txt");
        fs::write(&file, "alpha\nbeta\ngamma\n").expect("file");

        let mut engine = LuauEngine::new(&root);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();

        engine.scan(&mut registry, &mut graph, true);

        let kind = registry.id_of("Read Lines").expect("Read Lines");
        let id = registry
            .instantiate(&mut graph, kind, (0.0, 0.0))
            .expect("node");
        engine.set_field(id, "path", file.to_string_lossy());
        engine.set_field(id, "limit", "2");
        engine.evaluate(&graph, &registry, true);

        let outputs = engine.outputs.get(&id).expect("outputs");
        assert_eq!(outputs[1], Value::Number(2.0));
        assert_eq!(outputs[2], Value::Bool(true));
        assert_eq!(
            outputs[0],
            Value::List(std::sync::Arc::new(vec![
                Value::Text("alpha".to_owned()),
                Value::Text("beta".to_owned()),
            ]))
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_run_process_node_reports_the_code_of_the_program_it_started() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("nodes");
        let mut engine = LuauEngine::new(&root);
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();

        engine.scan(&mut registry, &mut graph, true);

        let kind = registry.id_of("Run Process").expect("Run Process");
        let id = registry
            .instantiate(&mut graph, kind, (0.0, 0.0))
            .expect("node");
        engine.set_field(id, "command", "cmd");
        engine.set_field(id, "args", "/C exit 4");
        engine.evaluate(&graph, &registry, true);

        let outputs = engine.outputs.get(&id).expect("outputs");
        assert_eq!(outputs[0], Value::Number(4.0));
        assert_eq!(outputs[3], Value::Bool(false));
        assert_eq!(outputs[4], Value::Bool(false));
    }

    #[cfg(windows)]
    #[test]
    fn a_stop_kills_the_processes_of_the_run() {
        let dir = scratch("kill");
        let mut engine = LuauEngine::new(&dir);

        engine
            .lua
            .load("nodera.spawn('cmd', {'/C', 'ping -n 30 127.0.0.1 > nul'})")
            .exec()
            .expect("spawn");

        engine.finish_run();
        assert!(engine.is_draining());

        engine.kill_processes();

        assert!(!engine.is_draining());
        assert_eq!(engine.processes.running(), 0);
    }
}
