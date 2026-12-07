use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

use rust_i18n::t;

use crate::graph::{Graph, NodeId};
use crate::nodes::NodeRegistry;

pub const EXTENSION: &str = "nodera";
pub const HEADER: &str = "nodera|1";
pub const NODE_HEADER: &str = "nodera-node|1";
pub const ATTRS: [&str; 3] = ["name", "category", "help"];

pub type Fields = HashMap<NodeId, BTreeMap<String, String>>;

#[derive(Clone, Debug)]
pub struct SavedNode {
    pub id: NodeId,
    pub kind: String,
    pub position: (f64, f64),
    pub size: (f64, f64),
}

#[derive(Clone, Debug)]
pub struct SavedLink {
    pub from: NodeId,
    pub from_index: usize,
    pub to: NodeId,
    pub to_index: usize,
}

#[derive(Clone, Debug)]
pub struct SavedField {
    pub node: NodeId,
    pub key: String,
    pub value: String,
}

#[derive(Debug)]
pub struct Project {
    pub attrs: Vec<(String, String)>,
    pub nodes: Vec<SavedNode>,
    pub links: Vec<SavedLink>,
    pub fields: Vec<SavedField>,
}

pub fn save(
    graph: &Graph,
    registry: &NodeRegistry,
    fields: &Fields,
    path: &Path,
) -> Result<(), String> {
    let text = to_string(graph, registry, fields)?;
    create_parent(path)?;
    fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn to_string(graph: &Graph, registry: &NodeRegistry, fields: &Fields) -> Result<String, String> {
    write(graph, registry, fields, None, &[])
}

pub fn to_string_with(
    graph: &Graph,
    registry: &NodeRegistry,
    fields: &Fields,
    keep: Option<&[NodeId]>,
    attrs: &[(&str, &str)],
) -> Result<String, String> {
    write(graph, registry, fields, keep, attrs)
}

pub fn copy(
    graph: &Graph,
    registry: &NodeRegistry,
    fields: &Fields,
    selection: &[NodeId],
) -> Option<String> {
    if selection.is_empty() {
        return None;
    }

    let text = write(graph, registry, fields, Some(selection), &[]).ok()?;
    (text.lines().count() > 1).then_some(text)
}

pub fn paste(
    text: &str,
    graph: &mut Graph,
    registry: &NodeRegistry,
    fields: &mut Fields,
    at: (f64, f64),
) -> Result<Vec<NodeId>, String> {
    let project = parse(text, "clipboard")?;

    let min_x = project
        .nodes
        .iter()
        .map(|node| node.position.0)
        .fold(f64::INFINITY, f64::min);
    let min_y = project
        .nodes
        .iter()
        .map(|node| node.position.1)
        .fold(f64::INFINITY, f64::min);

    if !min_x.is_finite() || !min_y.is_finite() {
        return Err(t!("error.clipboard_empty").to_string());
    }

    let shift = (at.0 - min_x, at.1 - min_y);
    let mut placed: HashMap<NodeId, NodeId> = HashMap::new();

    for node in &project.nodes {
        let Some(kind) = registry.id_of(&node.kind) else {
            continue;
        };

        let position = (node.position.0 + shift.0, node.position.1 + shift.1);

        if let Some(id) = registry.instantiate(graph, kind, position)
            && let Some(created) = graph.node_mut(id)
        {
            created.resize(node.size);
            placed.insert(node.id, id);
        }
    }

    if placed.is_empty() {
        return Err(t!("error.clipboard_empty").to_string());
    }

    for link in &project.links {
        let (Some(from), Some(to)) = (placed.get(&link.from), placed.get(&link.to)) else {
            continue;
        };

        graph.link(*from, link.from_index, *to, link.to_index);
    }

    for field in &project.fields {
        let Some(id) = placed.get(&field.node) else {
            continue;
        };

        fields
            .entry(*id)
            .or_default()
            .insert(field.key.clone(), field.value.clone());
    }

    for id in placed.values() {
        graph.adopt(*id);
    }

    Ok(placed.into_values().collect())
}

fn write(
    graph: &Graph,
    registry: &NodeRegistry,
    fields: &Fields,
    keep: Option<&[NodeId]>,
    attrs: &[(&str, &str)],
) -> Result<String, String> {
    let mut known: HashSet<NodeId> = HashSet::new();
    let header = if attrs.is_empty() { HEADER } else { NODE_HEADER };
    let mut out = String::from(header);
    out.push('\n');

    for (key, value) in attrs {
        out.push_str(&format!("{key}|{}\n", escape(value)));
    }

    for node in &graph.nodes {
        if let Some(keep) = keep
            && !keep.contains(&node.id)
        {
            continue;
        }

        let Some(kind) = registry.kind(node.kind) else {
            continue;
        };

        if kind.name.contains('|') {
            return Err(t!("error.type_pipe", name = kind.name.as_str()).to_string());
        }

        known.insert(node.id);
        out.push_str(&format!(
            "node|{}|{}|{}|{}|{}|{}\n",
            node.id.0, kind.name, node.position.0, node.position.1, node.size.0, node.size.1
        ));

        let Some(values) = fields.get(&node.id) else {
            continue;
        };

        for (key, value) in values {
            out.push_str(&format!(
                "field|{}|{}|{}\n",
                node.id.0,
                escape(key),
                escape(value)
            ));
        }
    }

    for link in &graph.links {
        if !known.contains(&link.from.node) || !known.contains(&link.to.node) {
            continue;
        }

        out.push_str(&format!(
            "link|{}|{}|{}|{}\n",
            link.from.node.0, link.from.index, link.to.node.0, link.to.index
        ));
    }

    Ok(out)
}

pub fn load(path: &Path) -> Result<Project, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    parse(&text, &path.display().to_string())
}

pub fn parse(text: &str, label: &str) -> Result<Project, String> {
    let mut project = Project {
        attrs: Vec::new(),
        nodes: Vec::new(),
        links: Vec::new(),
        fields: Vec::new(),
    };
    let mut header = false;

    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let at = format!("{label}:{}", number + 1);

        if !header {
            if line != HEADER && line != NODE_HEADER {
                return Err(t!("error.not_project", at = at.as_str()).to_string());
            }
            header = true;
            continue;
        }

        let parts: Vec<&str> = line.split('|').collect();

        match parts.as_slice() {
            [key, value] if ATTRS.contains(key) => project
                .attrs
                .push(((*key).to_owned(), unescape(value))),
            ["node", id, kind, x, y] => project.nodes.push(SavedNode {
                id: NodeId(parse_number(id, &at, "id")?),
                kind: (*kind).to_owned(),
                position: (parse_number(x, &at, "x")?, parse_number(y, &at, "y")?),
                size: crate::graph::Node::default_size(),
            }),
            ["node", id, kind, x, y, width, height] => project.nodes.push(SavedNode {
                id: NodeId(parse_number(id, &at, "id")?),
                kind: (*kind).to_owned(),
                position: (parse_number(x, &at, "x")?, parse_number(y, &at, "y")?),
                size: (
                    parse_number(width, &at, "width")?,
                    parse_number(height, &at, "height")?,
                ),
            }),
            ["link", from, index, to, to_index] => project.links.push(SavedLink {
                from: NodeId(parse_number(from, &at, "from")?),
                from_index: parse_number::<u64>(index, &at, "index")? as usize,
                to: NodeId(parse_number(to, &at, "to")?),
                to_index: parse_number::<u64>(to_index, &at, "index")? as usize,
            }),
            ["field", id, key, value] => project.fields.push(SavedField {
                node: NodeId(parse_number(id, &at, "id")?),
                key: unescape(key),
                value: unescape(value),
            }),
            _ => {
                return Err(t!("error.unexpected_line", at = at.as_str(), line = line).to_string());
            }
        }
    }

    if !header {
        return Err(t!("error.not_project", at = label).to_string());
    }

    Ok(project)
}

fn parse_number<T: std::str::FromStr>(text: &str, at: &str, what: &str) -> Result<T, String> {
    text.parse::<T>().map_err(|_| {
        t!(
            "error.bad_number",
            at = at,
            field = what,
            value = text
        )
        .to_string()
    })
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());

    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\p"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }

    out
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();

    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }

        match chars.next() {
            Some('p') => out.push('|'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }

    out
}

fn create_parent(path: &Path) -> Result<(), String> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };

    if parent.as_os_str().is_empty() {
        return Ok(());
    }

    fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::PortKind;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("nodera-project-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        dir.join(name)
    }

    fn demo() -> (Graph, NodeRegistry) {
        let mut registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        registry.register(crate::nodes::KindSpec::new("Ghost", "Test", &["a"], &["b"]));

        let source = registry.id_of("Source").unwrap();
        let add = registry.id_of("Add").unwrap();

        let source = registry
            .instantiate(&mut graph, source, (-260.0, 40.0))
            .unwrap();
        let add = registry.instantiate(&mut graph, add, (-30.0, 0.0)).unwrap();
        graph.link(source, 0, add, 0);

        (graph, registry)
    }

    #[test]
    fn a_project_round_trips_nodes_and_links() {
        let (graph, registry) = demo();
        let path = scratch("roundtrip.nodera");

        save(&graph, &registry, &Fields::new(), &path).expect("save");
        let project = load(&path).expect("load");

        assert_eq!(project.nodes.len(), 2);
        assert_eq!(project.nodes[0].kind, "Source");
        assert_eq!(project.nodes[0].position, (-260.0, 40.0));
        assert_eq!(project.links.len(), 1);
        assert_eq!(project.links[0].from, project.nodes[0].id);
        assert_eq!(project.links[0].to, project.nodes[1].id);
        assert_eq!(project.links[0].from_index, 0);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn text_round_trips_without_a_file() {
        let (graph, registry) = demo();
        let text = to_string(&graph, &registry, &Fields::new()).expect("text");
        let project = parse(&text, "memory").expect("parse");

        assert_eq!(project.nodes.len(), 2);
        assert_eq!(project.links.len(), 1);
        assert_eq!(text, to_string(&graph, &registry, &Fields::new()).expect("text again"));
    }

    #[test]
    fn a_link_to_an_unknown_type_is_dropped_on_save() {
        let registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        let known = registry.id_of("Source").unwrap();

        let ghost = graph.restore_node(
            crate::graph::NodeId(9),
            crate::nodes::KindId(999),
            "Ghost",
            (0.0, 0.0),
            crate::graph::Node::default_size(),
            &[],
            &[],
        );
        let source = registry
            .instantiate(&mut graph, known, (100.0, 0.0))
            .unwrap();
        graph.connect(
            crate::graph::PortRef {
                node: source,
                kind: PortKind::Output,
                index: 0,
            },
            crate::graph::PortRef {
                node: ghost,
                kind: PortKind::Input,
                index: 0,
            },
        );

        let path = scratch("ghost.nodera");
        save(&graph, &registry, &Fields::new(), &path).expect("save");
        let project = load(&path).expect("load");

        assert_eq!(project.nodes.len(), 1);
        assert_eq!(project.nodes[0].kind, "Source");
        assert!(project.links.is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_resized_node_round_trips_and_a_legacy_line_still_loads() {
        let (mut graph, registry) = demo();
        let id = graph.nodes[0].id;
        graph.node_mut(id).unwrap().resize((260.0, 200.0));

        let text = to_string(&graph, &registry, &Fields::new()).expect("text");
        let project = parse(&text, "memory").expect("parse");

        assert_eq!(project.nodes[0].size, (260.0, 200.0));

        let legacy = parse("nodera|1\nnode|3|Source|10|20\n", "legacy").expect("legacy");

        assert_eq!(legacy.nodes[0].position, (10.0, 20.0));
        assert_eq!(legacy.nodes[0].size, crate::graph::Node::default_size());
    }

    #[test]
    fn field_values_round_trip_with_pipes_and_backslashes() {
        let (graph, registry) = demo();
        let mut fields = Fields::new();
        let id = graph.nodes[0].id;
        fields
            .entry(id)
            .or_default()
            .insert("a|b".to_owned(), "one|two\\three".to_owned());
        fields
            .entry(id)
            .or_default()
            .insert("text".to_owned(), "line\nbreak".to_owned());

        let text = to_string(&graph, &registry, &fields).expect("text");
        let project = parse(&text, "memory").expect("parse");

        assert_eq!(project.fields.len(), 2);
        let restored: Fields = project
            .fields
            .iter()
            .fold(Fields::new(), |mut map, field| {
                map.entry(field.node)
                    .or_default()
                    .insert(field.key.clone(), field.value.clone());
                map
            });

        assert_eq!(restored[&id]["a|b"], "one|two\\three");
        assert_eq!(restored[&id]["text"], "line\nbreak");
        assert_eq!(text, to_string(&graph, &registry, &fields).expect("again"));
    }

    #[test]
    fn a_foreign_or_broken_file_is_rejected() {
        let path = scratch("broken.nodera");
        fs::write(&path, "node|1|Source|0|0\n").unwrap();
        assert!(load(&path).is_err());

        fs::write(&path, "nodera|1\nnode|1|Source|abc|0\n").unwrap();
        let error = load(&path).unwrap_err();
        assert!(error.contains('x'), "{error}");

        fs::write(&path, "nodera|1\nwhatever|1|2\n").unwrap();
        let error = load(&path).unwrap_err();
        assert!(error.contains("unexpected"), "{error}");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_selection_is_copied_and_pasted_with_its_fields() {
        let (graph, registry) = demo();
        let mut graph = graph;
        let mut fields = Fields::new();
        let source = graph.nodes[0].id;
        let add = graph.nodes[1].id;
        fields
            .entry(source)
            .or_default()
            .insert("value".to_owned(), "7".to_owned());

        assert!(copy(&graph, &registry, &fields, &[]).is_none());

        let copied = copy(&graph, &registry, &fields, &[source]).expect("copy");
        assert!(copied.contains("|Source|"), "{copied}");
        assert!(!copied.contains("|Add|"), "{copied}");

        let before = graph.nodes.len();
        let pasted = paste(&copied, &mut graph, &registry, &mut fields, (500.0, 100.0))
            .expect("paste single");

        assert_eq!(graph.nodes.len(), before + 1);
        let new_source = pasted[0];
        assert_ne!(new_source, source);
        assert_eq!(graph.node(new_source).expect("node").position, (500.0, 100.0));
        assert_eq!(fields[&new_source]["value"], "7");

        let copied = copy(&graph, &registry, &fields, &[source, add]).expect("copy both");
        let before_links = graph.links.len();
        let pasted = paste(&copied, &mut graph, &registry, &mut fields, (0.0, 600.0))
            .expect("paste both");

        assert_eq!(pasted.len(), 2);
        assert_eq!(graph.links.len(), before_links + 1);
        let added = graph
            .links
            .iter()
            .find(|link| {
                pasted.contains(&link.from.node)
                    && pasted.contains(&link.to.node)
                    && link.from.node != link.to.node
            })
            .expect("pasted link");
        assert_ne!(added.from.node, add);
    }

    #[test]
    fn a_broken_clipboard_pastes_nothing() {
        let (graph, registry) = demo();
        let mut graph = graph;
        let mut fields = Fields::new();

        let error = paste("garbage", &mut graph, &registry, &mut fields, (0.0, 0.0))
            .expect_err("garbage");
        assert!(!error.is_empty());

        let before = graph.nodes.len();
        paste("nodera|1\n", &mut graph, &registry, &mut fields, (0.0, 0.0))
            .expect_err("empty");
        assert_eq!(graph.nodes.len(), before);
    }
}
