use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use crate::graph::{Graph, NodeId};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, PartialOrd, Ord)]
pub struct KindId(pub u32);

#[derive(Clone, Debug)]
pub struct NodeKind {
    pub id: KindId,
    pub name: String,
    pub category: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub script: Option<PathBuf>,
}

impl NodeKind {
    pub fn matches(&self, needle: &str) -> bool {
        self.name.to_lowercase().contains(needle) || self.category.to_lowercase().contains(needle)
    }
}

#[derive(Clone, Debug)]
pub struct KindSpec {
    pub name: String,
    pub category: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub script: Option<PathBuf>,
}

impl KindSpec {
    pub fn new(name: &str, category: &str, inputs: &[&str], outputs: &[&str]) -> Self {
        Self {
            name: name.to_owned(),
            category: category.to_owned(),
            inputs: inputs.iter().map(|name| (*name).to_owned()).collect(),
            outputs: outputs.iter().map(|name| (*name).to_owned()).collect(),
            script: None,
        }
    }
}

pub struct NodeRegistry {
    kinds: Vec<NodeKind>,
    next_id: u32,
}

impl Default for NodeRegistry {
    fn default() -> Self {
        Self::with_builtins()
    }
}

impl NodeRegistry {
    pub fn empty() -> Self {
        Self {
            kinds: Vec::new(),
            next_id: 1,
        }
    }

    pub fn with_builtins() -> Self {
        let mut registry = Self::empty();
        registry.register(KindSpec::new("Source", "Input", &[], &["value"]));
        registry.register(KindSpec::new("Number", "Input", &[], &["value"]));
        registry.register(KindSpec::new("String", "Input", &[], &["value"]));
        registry.register(KindSpec::new("Add", "Math", &["a", "b"], &["result"]));
        registry.register(KindSpec::new("Subtract", "Math", &["a", "b"], &["result"]));
        registry.register(KindSpec::new("Multiply", "Math", &["a", "b"], &["result"]));
        registry.register(KindSpec::new("Divide", "Math", &["a", "b"], &["result"]));
        registry.register(KindSpec::new("Clamp", "Math", &["value", "low", "high"], &["result"]));
        registry.register(KindSpec::new("Output", "Output", &["value"], &[]));
        registry.register(KindSpec::new("Print", "Output", &["value"], &[]));
        registry
    }

    pub fn register(&mut self, spec: KindSpec) -> KindId {
        let id = KindId(self.next_id);
        self.next_id += 1;

        self.kinds.push(NodeKind {
            id,
            name: spec.name,
            category: spec.category,
            inputs: spec.inputs,
            outputs: spec.outputs,
            script: spec.script,
        });

        id
    }

    pub fn register_or_update(&mut self, spec: KindSpec) -> KindId {
        if let Some(existing) = self.kinds.iter_mut().find(|kind| kind.name == spec.name) {
            existing.category = spec.category;
            existing.inputs = spec.inputs;
            existing.outputs = spec.outputs;
            existing.script = spec.script;
            return existing.id;
        }

        self.register(spec)
    }

    pub fn remove_scripted(&mut self, path: &Path) -> bool {
        let before = self.kinds.len();
        self.kinds
            .retain(|kind| kind.script.as_deref() != Some(path));
        before != self.kinds.len()
    }

    pub fn sync_instances(&self, graph: &mut Graph) {
        for node in &mut graph.nodes {
            if let Some(kind) = self.kind(node.kind) {
                node.title = kind.name.clone();
                node.inputs = kind.inputs.clone();
                node.outputs = kind.outputs.clone();
            }
        }

        let ports: HashMap<crate::graph::NodeId, (usize, usize)> = graph
            .nodes
            .iter()
            .map(|node| (node.id, (node.inputs.len(), node.outputs.len())))
            .collect();

        graph.links.retain(|link| {
            let from = ports.get(&link.from.node);
            let to = ports.get(&link.to.node);

            from.is_some_and(|(_, outputs)| link.from.index < *outputs)
                && to.is_some_and(|(inputs, _)| link.to.index < *inputs)
        });
    }

    pub fn kind(&self, id: KindId) -> Option<&NodeKind> {
        self.kinds.iter().find(|kind| kind.id == id)
    }

    pub fn id_of(&self, name: &str) -> Option<KindId> {
        self.kinds
            .iter()
            .find(|kind| kind.name == name)
            .map(|kind| kind.id)
    }

    pub fn grouped(&self) -> Vec<(&str, Vec<&NodeKind>)> {
        let mut groups: BTreeMap<&str, Vec<&NodeKind>> = BTreeMap::new();

        for kind in &self.kinds {
            groups.entry(kind.category.as_str()).or_default().push(kind);
        }

        groups.into_iter().collect()
    }

    pub fn matching(&self, needle: &str) -> Vec<&NodeKind> {
        self.kinds
            .iter()
            .filter(|kind| kind.matches(needle))
            .collect()
    }

    pub fn instantiate(
        &self,
        graph: &mut Graph,
        id: KindId,
        position: (f64, f64),
    ) -> Option<NodeId> {
        let kind = self.kind(id)?;
        let inputs: Vec<&str> = kind.inputs.iter().map(String::as_str).collect();
        let outputs: Vec<&str> = kind.outputs.iter().map(String::as_str).collect();

        Some(graph.add_node(
            id,
            kind.name.clone(),
            position,
            crate::graph::Node::default_size(),
            &inputs,
            &outputs,
        ))
    }
}
