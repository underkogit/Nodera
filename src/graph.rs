use crate::nodes::KindId;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PortKind {
    Input,
    Output,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PortRef {
    pub node: NodeId,
    pub kind: PortKind,
    pub index: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub from: PortRef,
    pub to: PortRef,
}

pub struct Node {
    pub id: NodeId,
    pub kind: KindId,
    pub title: String,
    pub position: (f64, f64),
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub body: f64,
}

impl Node {
    pub const WIDTH: f64 = 170.0;
    pub const HEADER_HEIGHT: f64 = 30.0;
    pub const PORT_ROW: f64 = 22.0;
    pub const FOOTER: f64 = 10.0;

    pub fn rows(&self) -> usize {
        self.inputs.len().max(self.outputs.len())
    }

    pub fn height(&self) -> f64 {
        Self::HEADER_HEIGHT + self.body + self.rows() as f64 * Self::PORT_ROW + Self::FOOTER
    }

    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        let (x, y) = self.position;
        (x, y, x + Self::WIDTH, y + self.height())
    }

    pub fn port_count(&self, kind: PortKind) -> usize {
        match kind {
            PortKind::Input => self.inputs.len(),
            PortKind::Output => self.outputs.len(),
        }
    }

    pub fn port_label(&self, kind: PortKind, index: usize) -> Option<&str> {
        match kind {
            PortKind::Input => self.inputs.get(index),
            PortKind::Output => self.outputs.get(index),
        }
        .map(String::as_str)
    }

    pub fn port_position(&self, kind: PortKind, index: usize) -> (f64, f64) {
        let (min_x, min_y, max_x, _) = self.bounds();
        let x = match kind {
            PortKind::Input => min_x,
            PortKind::Output => max_x,
        };
        let slot = self.rows().saturating_sub(index + 1) as f64;
        let y = min_y + Self::FOOTER + slot * Self::PORT_ROW + Self::PORT_ROW / 2.0;
        (x, y)
    }
}

pub const PORT_RADIUS: f64 = 4.5;

pub struct Graph {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    next_id: u64,
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

impl Graph {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            links: Vec::new(),
            next_id: 1,
        }
    }

    pub fn add_node(
        &mut self,
        kind: KindId,
        title: impl Into<String>,
        position: (f64, f64),
        inputs: &[&str],
        outputs: &[&str],
    ) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;

        self.nodes.push(Node {
            id,
            kind,
            title: title.into(),
            position,
            inputs: inputs.iter().map(|s| (*s).to_string()).collect(),
            outputs: outputs.iter().map(|s| (*s).to_string()).collect(),
            body: 0.0,
        });

        id
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    pub fn restore_node(
        &mut self,
        id: NodeId,
        kind: KindId,
        title: impl Into<String>,
        position: (f64, f64),
        inputs: &[&str],
        outputs: &[&str],
    ) -> NodeId {
        self.next_id = self.next_id.max(id.0 + 1);
        self.nodes.push(Node {
            id,
            kind,
            title: title.into(),
            position,
            inputs: inputs.iter().map(|s| (*s).to_string()).collect(),
            outputs: outputs.iter().map(|s| (*s).to_string()).collect(),
            body: 0.0,
        });

        id
    }

    pub fn bring_to_front(&mut self, id: NodeId) {
        if let Some(index) = self.nodes.iter().position(|node| node.id == id) {
            let node = self.nodes.remove(index);
            self.nodes.push(node);
        }
    }

    pub fn remove_node(&mut self, id: NodeId) {
        self.nodes.retain(|node| node.id != id);
        self.links.retain(|link| link.from.node != id && link.to.node != id);
    }

    pub fn connect(&mut self, from: PortRef, to: PortRef) -> bool {
        if from.kind != PortKind::Output || to.kind != PortKind::Input || from.node == to.node {
            return false;
        }
        if self.node(from.node).is_none() || self.node(to.node).is_none() {
            return false;
        }

        self.links.retain(|link| link.to != to);

        if self.links.iter().any(|link| link.from == from && link.to == to) {
            return false;
        }

        self.links.push(Link { from, to });
        true
    }

    pub fn link(&mut self, from: NodeId, from_index: usize, to: NodeId, to_index: usize) -> bool {
        let output = PortRef {
            node: from,
            kind: PortKind::Output,
            index: from_index,
        };
        let input = PortRef {
            node: to,
            kind: PortKind::Input,
            index: to_index,
        };

        self.connect(output, input)
    }

    pub fn link_endpoints(&self, link: &Link) -> Option<((f64, f64), (f64, f64))> {
        let from = self.node(link.from.node)?.port_position(link.from.kind, link.from.index);
        let to = self.node(link.to.node)?.port_position(link.to.kind, link.to.index);
        Some((from, to))
    }

    pub fn node_at(&self, world: (f64, f64)) -> Option<NodeId> {
        self.nodes
            .iter()
            .rev()
            .find(|node| contains(node.bounds(), world))
            .map(|node| node.id)
    }

    pub fn port_at(&self, world: (f64, f64), tolerance: f64) -> Option<PortRef> {
        let reach = tolerance.max(PORT_RADIUS);

        self.nodes
            .iter()
            .rev()
            .flat_map(|node| {
                [PortKind::Input, PortKind::Output]
                    .into_iter()
                    .flat_map(move |kind| (0..node.port_count(kind)).map(move |index| (node, kind, index)))
            })
            .find(|(node, kind, index)| {
                distance(node.port_position(*kind, *index), world) <= reach
            })
            .map(|(node, kind, index)| PortRef {
                node: node.id,
                kind,
                index,
            })
    }

    pub fn link_at(&self, world: (f64, f64), tolerance: f64) -> Option<usize> {
        self.links
            .iter()
            .position(|link| {
                self.link_endpoints(link)
                    .is_some_and(|(from, to)| distance_to_link(from, to, world) <= tolerance)
            })
    }
}

pub fn link_points(from: (f64, f64), to: (f64, f64)) -> [(f64, f64); 4] {
    let reach = ((to.0 - from.0).abs() * 0.5).max(40.0);
    [from, (from.0 + reach, from.1), (to.0 - reach, to.1), to]
}

pub fn bezier_point(points: [(f64, f64); 4], t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        a * points[0].0 + b * points[1].0 + c * points[2].0 + d * points[3].0,
        a * points[0].1 + b * points[1].1 + c * points[2].1 + d * points[3].1,
    )
}

fn contains((min_x, min_y, max_x, max_y): (f64, f64, f64, f64), (x, y): (f64, f64)) -> bool {
    x >= min_x && x <= max_x && y >= min_y && y <= max_y
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

fn distance_to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length2 = dx * dx + dy * dy;

    if length2 <= f64::EPSILON {
        return distance(p, a);
    }

    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length2).clamp(0.0, 1.0);
    distance(p, (a.0 + t * dx, a.1 + t * dy))
}

fn distance_to_link(from: (f64, f64), to: (f64, f64), p: (f64, f64)) -> f64 {
    const STEPS: usize = 24;

    let points = link_points(from, to);
    let mut previous = bezier_point(points, 0.0);
    let mut best = f64::INFINITY;

    for step in 1..=STEPS {
        let current = bezier_point(points, step as f64 / STEPS as f64);
        best = best.min(distance_to_segment(p, previous, current));
        previous = current;
    }

    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(
        graph: &mut Graph,
        title: &str,
        position: (f64, f64),
        inputs: &[&str],
        outputs: &[&str],
    ) -> NodeId {
        graph.add_node(KindId::default(), title, position, inputs, outputs)
    }

    fn output(node: NodeId, index: usize) -> PortRef {
        PortRef {
            node,
            kind: PortKind::Output,
            index,
        }
    }

    fn input(node: NodeId, index: usize) -> PortRef {
        PortRef {
            node,
            kind: PortKind::Input,
            index,
        }
    }

    fn two_nodes() -> (Graph, NodeId, NodeId) {
        let mut graph = Graph::new();
        let a = add(&mut graph, "A", (0.0, 0.0), &[], &["out"]);
        let b = add(&mut graph, "B", (300.0, 0.0), &["in"], &[]);
        (graph, a, b)
    }

    #[test]
    fn restored_nodes_keep_their_ids_and_new_ones_avoid_them() {
        let mut graph = Graph::new();
        let restored = graph.restore_node(
            NodeId(7),
            KindId::default(),
            "Saved",
            (10.0, 20.0),
            &["a"],
            &["b"],
        );
        let fresh = add(&mut graph, "Fresh", (0.0, 0.0), &[], &[]);

        assert_eq!(restored, NodeId(7));
        assert_eq!(fresh, NodeId(8));
        assert_eq!(graph.node(restored).unwrap().position, (10.0, 20.0));
        assert_eq!(graph.node(restored).unwrap().inputs, vec!["a".to_owned()]);
    }

    #[test]
    fn an_output_connects_to_an_input() {
        let (mut graph, a, b) = two_nodes();

        assert!(graph.connect(output(a, 0), input(b, 0)));
        assert_eq!(graph.links.len(), 1);
    }

    #[test]
    fn an_input_keeps_only_the_last_link() {
        let (mut graph, a, b) = two_nodes();
        let other = add(&mut graph, "C", (300.0, 200.0), &["in"], &[]);

        graph.connect(output(a, 0), input(b, 0));
        graph.connect(output(other, 0), input(b, 0));

        assert_eq!(graph.links.len(), 1);
        assert_eq!(graph.links[0].from.node, other);
    }

    #[test]
    fn two_outputs_do_not_connect() {
        let (mut graph, a, b) = two_nodes();

        assert!(!graph.connect(output(a, 0), output(b, 0)));
        assert!(graph.links.is_empty());
    }

    #[test]
    fn a_node_does_not_connect_to_itself() {
        let mut graph = Graph::new();
        let a = add(&mut graph, "A", (0.0, 0.0), &["in"], &["out"]);

        assert!(!graph.connect(output(a, 0), input(a, 0)));
    }

    #[test]
    fn removing_a_node_removes_its_links() {
        let (mut graph, a, b) = two_nodes();
        graph.connect(output(a, 0), input(b, 0));

        graph.remove_node(a);

        assert_eq!(graph.nodes.len(), 1);
        assert!(graph.links.is_empty());
    }

    #[test]
    fn the_topmost_node_is_picked() {
        let mut graph = Graph::new();
        let lower = add(&mut graph, "Lower", (0.0, 0.0), &[], &[]);
        let upper = add(&mut graph, "Upper", (10.0, 10.0), &[], &[]);

        assert_eq!(graph.node_at((20.0, 20.0)), Some(upper));

        graph.bring_to_front(lower);
        assert_eq!(graph.node_at((20.0, 20.0)), Some(lower));
    }

    #[test]
    fn a_port_is_found_next_to_its_position() {
        let (graph, a, b) = two_nodes();
        let (x, y) = graph.node(a).unwrap().port_position(PortKind::Output, 0);

        assert_eq!(graph.port_at((x + 2.0, y), 6.0), Some(output(a, 0)));
        assert_eq!(graph.port_at((x + 40.0, y), 6.0), None);
        assert_eq!(graph.port_at((x, y), 6.0).unwrap().node, a);
        assert_ne!(graph.port_at((x, y), 6.0).unwrap().node, b);
    }

    #[test]
    fn a_link_is_found_on_its_curve() {
        let (mut graph, a, b) = two_nodes();
        graph.connect(output(a, 0), input(b, 0));

        let (from, to) = graph.link_endpoints(&graph.links[0]).unwrap();
        let middle = bezier_point(link_points(from, to), 0.5);

        assert_eq!(graph.link_at(middle, 2.0), Some(0));
        assert_eq!(graph.link_at((middle.0, middle.1 + 120.0), 2.0), None);
    }

    #[test]
    fn a_node_box_grows_with_its_ports() {
        let mut graph = Graph::new();
        let small = add(&mut graph, "Small", (0.0, 0.0), &[], &["out"]);
        let wide = add(&mut graph, "Wide", (0.0, 0.0), &["a", "b", "c"], &["out"]);

        let small_height = graph.node(small).unwrap().height();
        let wide_height = graph.node(wide).unwrap().height();

        assert!(wide_height > small_height);
        assert_eq!(
            wide_height,
            Node::HEADER_HEIGHT + 3.0 * Node::PORT_ROW + Node::FOOTER
        );
    }

    #[test]
    fn a_node_box_keeps_only_its_port_rows() {
        let mut graph = Graph::new();
        let two_inputs = add(&mut graph, "In", (0.0, 0.0), &["a", "b"], &[]);
        let two_outputs = add(&mut graph, "Out", (0.0, 0.0), &[], &["a", "b"]);

        assert_eq!(
            graph.node(two_inputs).unwrap().height(),
            Node::HEADER_HEIGHT + 2.0 * Node::PORT_ROW + Node::FOOTER
        );
        assert_eq!(
            graph.node(two_outputs).unwrap().height(),
            Node::HEADER_HEIGHT + 2.0 * Node::PORT_ROW + Node::FOOTER
        );
    }

    #[test]
    fn a_port_sits_in_the_port_band_under_the_body() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a", "b"], &["result"]);
        let node = graph.node(node).unwrap();

        let band_low = node.bounds().1 + Node::FOOTER;
        let band_high = band_low + node.rows() as f64 * Node::PORT_ROW;
        let header_low = node.bounds().3 - Node::HEADER_HEIGHT;

        for kind in [PortKind::Input, PortKind::Output] {
            for index in 0..node.port_count(kind) {
                let y = node.port_position(kind, index).1;
                assert!(y > band_low && y < band_high, "{kind:?} {index}: {y}");
                assert!(y < header_low, "{kind:?} {index}: {y} >= {header_low}");
            }
        }

        assert!(
            node.port_position(PortKind::Input, 0).1
                > node.port_position(PortKind::Input, 1).1
        );
        assert_eq!(
            node.port_position(PortKind::Input, 0).1,
            band_high - Node::PORT_ROW / 2.0
        );
        assert_eq!(
            node.port_position(PortKind::Input, 1).1,
            band_low + Node::PORT_ROW / 2.0
        );
    }

    #[test]
    fn the_body_of_a_node_starts_where_the_ports_end() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a", "b"], &["result"]);
        let node = graph.node_mut(node).unwrap();
        node.body = 40.0;

        let band_low = node.bounds().1 + Node::FOOTER;
        let band_high = band_low + node.rows() as f64 * Node::PORT_ROW;
        let header_low = node.bounds().3 - Node::HEADER_HEIGHT;

        assert_eq!(header_low - band_high, 40.0);

        for kind in [PortKind::Input, PortKind::Output] {
            for index in 0..node.port_count(kind) {
                let y = node.port_position(kind, index).1;
                assert!(y > band_low && y < band_high && y < header_low);
            }
        }
    }
}