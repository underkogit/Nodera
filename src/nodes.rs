use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::composite::Composite;
use crate::graph::{Graph, NodeId, Port};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, PartialOrd, Ord)]
pub struct KindId(pub u32);

#[derive(Clone, Debug)]
pub struct NodeKind {
    pub id: KindId,
    pub name: String,
    pub category: String,
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    pub container: bool,
    pub help: String,
    pub script: Option<PathBuf>,
    pub composite: Option<Rc<Composite>>,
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
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    pub container: bool,
    pub help: String,
    pub script: Option<PathBuf>,
    pub composite: Option<Rc<Composite>>,
}

impl KindSpec {
    pub fn new(name: &str, category: &str, inputs: &[&str], outputs: &[&str]) -> Self {
        Self {
            name: name.to_owned(),
            category: category.to_owned(),
            inputs: inputs.iter().map(|name| Port::new(*name)).collect(),
            outputs: outputs.iter().map(|name| Port::new(*name)).collect(),
            container: false,
            help: String::new(),
            script: None,
            composite: None,
        }
    }

    pub fn typed(
        name: &str,
        category: &str,
        inputs: &[(&str, &str)],
        outputs: &[(&str, &str)],
    ) -> Self {
        Self {
            name: name.to_owned(),
            category: category.to_owned(),
            inputs: inputs
                .iter()
                .map(|(name, ty)| Port::typed(*name, *ty))
                .collect(),
            outputs: outputs
                .iter()
                .map(|(name, ty)| Port::typed(*name, *ty))
                .collect(),
            container: false,
            help: String::new(),
            script: None,
            composite: None,
        }
    }

    pub fn as_container(mut self) -> Self {
        self.container = true;
        self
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
        registry.register(KindSpec::typed("Boolean", "Input", &[], &[("value", "bool")]));
        registry.register(KindSpec::typed(
            "Not",
            "Logic",
            &[("value", "bool")],
            &[("result", "bool")],
        ));
        registry.register(KindSpec::typed(
            "And",
            "Logic",
            &[("a", "bool"), ("b", "bool")],
            &[("result", "bool")],
        ));
        registry.register(KindSpec::typed(
            "Or",
            "Logic",
            &[("a", "bool"), ("b", "bool")],
            &[("result", "bool")],
        ));
        registry.register(KindSpec::typed(
            "Compare",
            "Logic",
            &[("a", "number"), ("b", "number")],
            &[("result", "bool"), ("text", "string")],
        ));
        registry.register(
            KindSpec::typed(
                "If",
                "Logic",
                &[("cond", "bool"), ("yes", "any"), ("no", "any")],
                &[("out", "any")],
            )
            .as_container(),
        );
        registry.register(
            KindSpec::typed("Zone", "Logic", &[("run", "bool")], &[("run", "bool")]).as_container(),
        );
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
            container: spec.container,
            help: spec.help,
            script: spec.script,
            composite: spec.composite,
        });

        id
    }

    pub fn register_or_update(&mut self, spec: KindSpec) -> KindId {
        if let Some(existing) = self.kinds.iter_mut().find(|kind| kind.name == spec.name) {
            existing.category = spec.category;
            existing.inputs = spec.inputs;
            existing.outputs = spec.outputs;
            existing.container = spec.container;
            existing.help = spec.help;
            existing.script = spec.script;
            existing.composite = spec.composite;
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
                node.container = kind.container;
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

        let containers: HashSet<NodeId> = graph
            .nodes
            .iter()
            .filter(|node| node.container)
            .map(|node| node.id)
            .collect();

        for node in &mut graph.nodes {
            let orphan = node
                .parent
                .is_some_and(|parent| parent == node.id || !containers.contains(&parent));

            if orphan {
                node.parent = None;
            }
        }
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
        let size = if kind.container {
            crate::graph::Node::default_container_size()
        } else {
            crate::graph::Node::default_size()
        };

        let node = graph.add_node(
            id,
            kind.name.clone(),
            position,
            size,
            &kind.inputs,
            &kind.outputs,
        );

        if let Some(node) = graph.node_mut(node) {
            node.container = kind.container;
        }

        Some(node)
    }
}
