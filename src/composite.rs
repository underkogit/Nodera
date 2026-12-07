use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use rust_i18n::t;

use crate::graph::{Graph, NodeId, Port};
use crate::nodes::{KindSpec, NodeRegistry};
use crate::project::{self, Fields, Project, SavedField, SavedLink, SavedNode};

pub const EXTENSION: &str = "node";
pub const INPUT: &str = "Group Input";
pub const OUTPUT: &str = "Group Output";
const DEFAULT_CATEGORY: &str = "Group";
const PARENT_OF_NODES: &str = "nodes";

#[derive(Clone, Debug)]
pub struct Composite {
    pub path: PathBuf,
    pub name: String,
    pub category: String,
    pub help: String,
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    pub nodes: Vec<SavedNode>,
    pub links: Vec<SavedLink>,
    pub fields: Vec<SavedField>,
    pub ins: Vec<NodeId>,
    pub outs: Vec<NodeId>,
}

pub struct Scope {
    pub graph: Graph,
    pub ins: Vec<NodeId>,
    pub outs: Vec<NodeId>,
    pub fields: HashMap<NodeId, BTreeMap<String, String>>,
}

pub fn spec(composite: Composite) -> KindSpec {
    let help = if composite.help.is_empty() {
        match summary(&composite) {
            list if list.is_empty() => DEFAULT_CATEGORY.to_owned(),
            list => t!("node.group_help", list = list).to_string(),
        }
    } else {
        composite.help.clone()
    };

    KindSpec {
        name: composite.name.clone(),
        category: composite.category.clone(),
        inputs: composite.inputs.clone(),
        outputs: composite.outputs.clone(),
        container: false,
        help,
        script: (!composite.path.as_os_str().is_empty()).then(|| composite.path.clone()),
        composite: Some(Rc::new(composite)),
    }
}

pub fn load(path: &Path) -> Result<Composite, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let project = project::parse(&text, &path.display().to_string())?;
    let mut composite = from_project(project, &name_of(path), &category_of(path));

    composite.path = path.to_path_buf();
    Ok(composite)
}

#[cfg(test)]
pub fn parse(text: &str, label: &str) -> Result<Composite, String> {
    let project = project::parse(text, label)?;
    Ok(from_project(
        project,
        DEFAULT_CATEGORY,
        DEFAULT_CATEGORY,
    ))
}

pub fn to_string(
    graph: &Graph,
    registry: &NodeRegistry,
    fields: &Fields,
    keep: &[NodeId],
    name: &str,
    category: &str,
) -> Result<String, String> {
    project::to_string_with(
        graph,
        registry,
        fields,
        Some(keep),
        &[("name", name), ("category", category)],
    )
}

pub fn save(
    graph: &Graph,
    registry: &NodeRegistry,
    fields: &Fields,
    keep: &[NodeId],
    name: &str,
    category: &str,
    path: &Path,
) -> Result<(), String> {
    let text = to_string(graph, registry, fields, keep, name, category)?;

    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }

    fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn name_of(path: &Path) -> String {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or(DEFAULT_CATEGORY)
        .to_owned()
}

pub fn category_of(path: &Path) -> String {
    let folder = path
        .parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty() && *name != PARENT_OF_NODES);

    match folder {
        Some(folder) => {
            let mut chars = folder.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => DEFAULT_CATEGORY.to_owned(),
            }
        }
        None => DEFAULT_CATEGORY.to_owned(),
    }
}

fn from_project(project: Project, fallback_name: &str, fallback_category: &str) -> Composite {
    let attr = |key: &str| {
        project
            .attrs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.clone())
    };

    let (inputs, outputs, ins, outs) = {
        let ins = parameters(&project.nodes, INPUT);
        let outs = parameters(&project.nodes, OUTPUT);

        (
            ports_of(&ins, &project.fields, "in"),
            ports_of(&outs, &project.fields, "out"),
            ins.iter().map(|node| node.id).collect::<Vec<NodeId>>(),
            outs.iter().map(|node| node.id).collect::<Vec<NodeId>>(),
        )
    };

    Composite {
        path: PathBuf::new(),
        name: attr("name").unwrap_or_else(|| fallback_name.to_owned()),
        category: attr("category").unwrap_or_else(|| fallback_category.to_owned()),
        help: attr("help").unwrap_or_default(),
        inputs,
        outputs,
        nodes: project.nodes,
        links: project.links,
        fields: project.fields,
        ins,
        outs,
    }
}

fn parameters<'a>(nodes: &'a [SavedNode], kind: &str) -> Vec<&'a SavedNode> {
    let mut found: Vec<&SavedNode> = nodes.iter().filter(|node| node.kind == kind).collect();

    found.sort_by(|left, right| {
        right
            .position
            .1
            .total_cmp(&left.position.1)
            .then(left.position.0.total_cmp(&right.position.0))
    });

    found
}

fn ports_of(nodes: &[&SavedNode], fields: &[SavedField], default: &str) -> Vec<Port> {
    let mut ports: Vec<Port> = Vec::new();

    for (index, node) in nodes.iter().enumerate() {
        let named = value(fields, node.id, "name")
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| default.to_owned());
        let name = match ports.iter().any(|port| port.name == named) {
            true => format!("{named}{}", index + 1),
            false => named,
        };

        ports.push(Port::typed(
            name,
            value(fields, node.id, "type").unwrap_or_default(),
        ));
    }

    ports
}

fn value(fields: &[SavedField], node: NodeId, key: &str) -> Option<String> {
    fields
        .iter()
        .find(|field| field.node == node && field.key == key)
        .map(|field| field.value.clone())
}

fn summary(composite: &Composite) -> String {
    let names: Vec<String> = composite
        .nodes
        .iter()
        .filter(|node| node.kind != INPUT && node.kind != OUTPUT)
        .map(|node| node.kind.clone())
        .collect();

    if names.is_empty() {
        return String::new();
    }

    names.join(", ")
}

pub fn scope(comp: &Composite, registry: &NodeRegistry, base: u64) -> Result<Scope, String> {
    let shift = |id: NodeId| NodeId(id.0 + base);
    let mut graph = Graph::new();

    for node in &comp.nodes {
        let Some(kind) = registry.id_of(&node.kind) else {
            return Err(t!("error.group_type", name = node.kind.as_str()).to_string());
        };

        let spec = registry.kind(kind).expect("kind by id");
        let id = graph.restore_node(
            shift(node.id),
            kind,
            spec.name.clone(),
            node.position,
            node.size,
            &spec.inputs,
            &spec.outputs,
        );

        if let Some(created) = graph.node_mut(id) {
            created.container = spec.container;
        }
    }

    for link in &comp.links {
        graph.link(
            shift(link.from),
            link.from_index,
            shift(link.to),
            link.to_index,
        );
    }

    graph.adopt_all();

    let ins: Vec<NodeId> = comp.ins.iter().map(|id| shift(*id)).collect();
    let outs: Vec<NodeId> = comp.outs.iter().map(|id| shift(*id)).collect();

    for (index, id) in ins.iter().enumerate() {
        if let Some(node) = graph.node_mut(*id) {
            node.outputs = vec![comp.inputs[index].clone()];
        }
    }

    for (index, id) in outs.iter().enumerate() {
        if let Some(node) = graph.node_mut(*id) {
            node.inputs = vec![comp.outputs[index].clone()];
        }
    }

    let fields = comp.fields.iter().fold(HashMap::new(), |mut map, field| {
        let id = shift(field.node);

        if graph.node(id).is_some() {
            map.entry(id)
                .or_insert_with(BTreeMap::new)
                .insert(field.key.clone(), field.value.clone());
        }

        map
    });

    Ok(Scope {
        graph,
        ins,
        outs,
        fields,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOUBLER: &str = "\
nodera-node|1
name|Doubler
category|Math
node|1|Group Input|0|0|170|0
node|2|Add|200|0|170|0
node|3|Group Input|0|-120|170|0
node|4|Group Output|400|0|170|0
link|1|0|2|0
link|3|0|2|1
link|2|0|4|0
field|1|name|a
field|1|type|number
field|3|name|b
field|3|type|number
field|4|name|sum
field|4|type|number
";

    fn registry() -> NodeRegistry {
        let mut registry = NodeRegistry::with_builtins();
        registry.register(KindSpec::new(INPUT, "Group", &[], &["value"]));
        registry.register(KindSpec::new(OUTPUT, "Group", &["value"], &[]));
        registry
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = PathBuf::from(".build")
            .join("composite-tests")
            .join(std::process::id().to_string());
        let _ = fs::create_dir_all(&dir);
        dir.join(name)
    }

    #[test]
    fn a_node_file_reads_its_parameters_in_reading_order() {
        let composite = parse(DOUBLER, "test").expect("parse");

        assert_eq!(composite.name, "Doubler");
        assert_eq!(composite.category, "Math");
        assert_eq!(composite.inputs.len(), 2);
        assert_eq!(composite.inputs[0], Port::typed("a", "number"));
        assert_eq!(composite.inputs[1], Port::typed("b", "number"));
        assert_eq!(composite.outputs, vec![Port::typed("sum", "number")]);
        assert_eq!(composite.ins, vec![NodeId(1), NodeId(3)]);
        assert_eq!(composite.outs, vec![NodeId(4)]);
    }

    #[test]
    fn parameter_names_fall_back_and_never_repeat() {
        let text = "\
nodera-node|1
node|1|Group Input|0|0|170|0
node|2|Group Input|0|-120|170|0
node|3|Group Input|0|-240|170|0
field|3|name|in
";
        let composite = parse(text, "test").expect("parse");

        assert_eq!(composite.inputs[0], Port::typed("in", ""));
        assert_eq!(composite.inputs[1], Port::typed("in2", ""));
        assert_eq!(composite.inputs[2], Port::typed("in3", ""));
    }

    #[test]
    fn a_grouped_selection_is_written_and_read_back() {
        let registry = registry();
        let mut graph = Graph::new();
        let mut fields = Fields::new();

        let source = registry.id_of("Source").unwrap();
        let input = registry.id_of(INPUT).unwrap();
        let output = registry.id_of(OUTPUT).unwrap();

        let source = registry.instantiate(&mut graph, source, (0.0, 0.0)).unwrap();
        let input = registry.instantiate(&mut graph, input, (-200.0, 0.0)).unwrap();
        let output = registry.instantiate(&mut graph, output, (200.0, 0.0)).unwrap();

        graph.link(source, 0, output, 0);

        fields
            .entry(input)
            .or_default()
            .insert("name".to_owned(), "seed".to_owned());
        fields
            .entry(output)
            .or_default()
            .insert("type".to_owned(), "number".to_owned());

        let path = scratch("grouped.node");
        save(
            &graph,
            &registry,
            &fields,
            &[source, input, output],
            "grouped",
            "Group",
            &path,
        )
        .expect("save");

        let composite = load(&path).expect("load");

        assert_eq!(composite.name, "grouped");
        assert_eq!(composite.category, "Group");
        assert_eq!(composite.inputs, vec![Port::typed("seed", "")]);
        assert_eq!(composite.outputs, vec![Port::typed("out", "number")]);
        assert_eq!(composite.nodes.len(), 3);
        assert_eq!(composite.links.len(), 1);

        let spec = spec(composite);
        assert_eq!(spec.inputs, vec![Port::typed("seed", "")]);
        assert!(spec.composite.is_some());
        assert_eq!(spec.script.as_deref(), Some(path.as_path()));

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_scope_shifts_every_inner_id_and_keeps_the_defaults() {
        let registry = registry();
        let composite = parse(
            "nodera-node|1\nnode|1|Group Input|0|0|170|0\nnode|7|Group Output|300|0|170|0\nlink|1|0|7|0\nfield|1|name|seed\nfield|7|type|number\n",
            "test",
        )
        .expect("parse");

        let scope = scope(&composite, &registry, 1 << 32).expect("scope");
        let base = 1u64 << 32;

        assert!(scope.graph.node(NodeId(base + 1)).is_some());
        assert!(scope.graph.node(NodeId(base + 7)).is_some());
        assert!(scope.graph.node(NodeId(1)).is_none());
        assert_eq!(scope.graph.links.len(), 1);
        assert_eq!(scope.ins, vec![NodeId(base + 1)]);
        assert_eq!(scope.outs, vec![NodeId(base + 7)]);
        assert_eq!(
            scope.graph.node(NodeId(base + 1)).unwrap().outputs,
            vec![Port::typed("seed", "")]
        );
        assert_eq!(scope.fields[&NodeId(base + 7)]["type"], "number");
    }

    #[test]
    fn an_unknown_inner_type_stops_the_scope() {
        let registry = registry();
        let composite = parse(
            "nodera-node|1\nnode|1|Ghost|0|0|170|0\nnode|2|Group Output|300|0|170|0\n",
            "test",
        )
        .expect("parse");

        let error = match scope(&composite, &registry, 1 << 32) {
            Ok(_) => panic!("an unknown inner type must not build a scope"),
            Err(error) => error,
        };

        assert!(error.contains("Ghost"), "{error}");
    }

    #[test]
    fn a_file_name_outside_the_nodes_folder_decides_the_category() {
        assert_eq!(name_of(Path::new("nodes/group/my_add.node")), "my_add");
        assert_eq!(category_of(Path::new("nodes/group/my_add.node")), "Group");
        assert_eq!(category_of(Path::new("nodes/math/add.node")), "Math");
        assert_eq!(category_of(Path::new("nodes/add.node")), "Group");
        assert_eq!(name_of(Path::new("")), "Group");
    }

    #[test]
    fn a_composite_without_attributes_falls_back_to_the_file_name() {
        let composite = from_project(
            project::parse("nodera-node|1\nnode|1|Group Input|0|0|170|0\n", "test").expect("parse"),
            &name_of(Path::new("nodes/group/plain.node")),
            &category_of(Path::new("nodes/group/plain.node")),
        );

        assert_eq!(composite.name, "plain");
        assert_eq!(composite.category, "Group");
        assert_eq!(spec(composite).help, "Group");
    }

    #[test]
    fn an_empty_group_has_no_ports() {
        let composite = parse("nodera-node|1\n", "test").expect("parse");

        assert!(composite.inputs.is_empty());
        assert!(composite.outputs.is_empty());
        assert_eq!(composite.nodes.len(), 0);
        assert!(scope(&composite, &registry(), 0).expect("scope").ins.is_empty());
    }
}
