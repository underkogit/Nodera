use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::graph::{Graph, NodeId};
use crate::nodes::NodeRegistry;

pub const EXTENSION: &str = "nodera";
const HEADER: &str = "nodera|1";

#[derive(Debug)]
pub struct SavedNode {
    pub id: NodeId,
    pub kind: String,
    pub position: (f64, f64),
}

#[derive(Debug)]
pub struct SavedLink {
    pub from: NodeId,
    pub from_index: usize,
    pub to: NodeId,
    pub to_index: usize,
}

#[derive(Debug)]
pub struct Project {
    pub nodes: Vec<SavedNode>,
    pub links: Vec<SavedLink>,
}

pub fn save(graph: &Graph, registry: &NodeRegistry, path: &Path) -> Result<(), String> {
    let mut known: HashSet<NodeId> = HashSet::new();
    let mut out = String::from(HEADER);
    out.push('\n');

    for node in &graph.nodes {
        let Some(kind) = registry.kind(node.kind) else {
            continue;
        };

        if kind.name.contains('|') {
            return Err(format!("название типа не может содержать '|': {}", kind.name));
        }

        known.insert(node.id);
        out.push_str(&format!(
            "node|{}|{}|{}|{}\n",
            node.id.0, kind.name, node.position.0, node.position.1
        ));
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

    create_parent(path)?;
    fs::write(path, out).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn load(path: &Path) -> Result<Project, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let label = path.display().to_string();
    let mut project = Project {
        nodes: Vec::new(),
        links: Vec::new(),
    };
    let mut header = false;

    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let at = format!("{label}:{}", number + 1);

        if !header {
            if line != HEADER {
                return Err(format!("{at}: это не файл проекта Nodera"));
            }
            header = true;
            continue;
        }

        let parts: Vec<&str> = line.split('|').collect();

        match parts.as_slice() {
            ["node", id, kind, x, y] => project.nodes.push(SavedNode {
                id: NodeId(parse(id, &at, "id")?),
                kind: (*kind).to_owned(),
                position: (parse(x, &at, "x")?, parse(y, &at, "y")?),
            }),
            ["link", from, index, to, to_index] => project.links.push(SavedLink {
                from: NodeId(parse(from, &at, "from")?),
                from_index: parse::<u64>(index, &at, "index")? as usize,
                to: NodeId(parse(to, &at, "to")?),
                to_index: parse::<u64>(to_index, &at, "index")? as usize,
            }),
            _ => return Err(format!("{at}: неожиданная строка: {line}")),
        }
    }

    if !header {
        return Err(format!("{label}: это не файл проекта Nodera"));
    }

    Ok(project)
}

fn parse<T: std::str::FromStr>(text: &str, at: &str, what: &str) -> Result<T, String> {
    text.parse::<T>()
        .map_err(|_| format!("{at}: неверное число в поле {what}: {text}"))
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

        let source = registry.instantiate(&mut graph, source, (-260.0, 40.0)).unwrap();
        let add = registry.instantiate(&mut graph, add, (-30.0, 0.0)).unwrap();
        graph.link(source, 0, add, 0);

        (graph, registry)
    }

    #[test]
    fn a_project_round_trips_nodes_and_links() {
        let (graph, registry) = demo();
        let path = scratch("roundtrip.nodera");

        save(&graph, &registry, &path).expect("save");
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
    fn a_link_to_an_unknown_type_is_dropped_on_save() {
        let registry = NodeRegistry::with_builtins();
        let mut graph = Graph::new();
        let known = registry.id_of("Source").unwrap();

        let ghost = graph.restore_node(
            crate::graph::NodeId(9),
            crate::nodes::KindId(999),
            "Ghost",
            (0.0, 0.0),
            &[],
            &[],
        );
        let source = registry.instantiate(&mut graph, known, (100.0, 0.0)).unwrap();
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
        save(&graph, &registry, &path).expect("save");
        let project = load(&path).expect("load");

        assert_eq!(project.nodes.len(), 1);
        assert_eq!(project.nodes[0].kind, "Source");
        assert!(project.links.is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_foreign_or_broken_file_is_rejected() {
        let path = scratch("broken.nodera");
        fs::write(&path, "node|1|Source|0|0\n").unwrap();
        assert!(load(&path).is_err());

        fs::write(&path, "nodera|1\nnode|1|Source|abc|0\n").unwrap();
        let error = load(&path).unwrap_err();
        assert!(error.contains("x"), "{error}");

        fs::write(&path, "nodera|1\nwhatever|1|2\n").unwrap();
        let error = load(&path).unwrap_err();
        assert!(error.contains("неожиданная"), "{error}");

        let _ = fs::remove_file(&path);
    }
}
