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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Link {
    pub from: PortRef,
    pub to: PortRef,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Handle {
    pub const ALL: [Handle; 8] = [
        Handle::TopLeft,
        Handle::TopRight,
        Handle::BottomRight,
        Handle::BottomLeft,
        Handle::Top,
        Handle::Right,
        Handle::Bottom,
        Handle::Left,
    ];

    pub fn west(self) -> bool {
        matches!(self, Self::TopLeft | Self::Left | Self::BottomLeft)
    }

    pub fn east(self) -> bool {
        matches!(self, Self::TopRight | Self::Right | Self::BottomRight)
    }

    pub fn north(self) -> bool {
        matches!(self, Self::TopLeft | Self::Top | Self::TopRight)
    }

    pub fn south(self) -> bool {
        matches!(self, Self::BottomLeft | Self::Bottom | Self::BottomRight)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Port {
    pub name: String,
    pub ty: String,
}

impl Port {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ty: String::new(),
        }
    }

    pub fn typed(name: impl Into<String>, ty: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ty: ty.into(),
        }
    }
}

pub struct Node {
    pub id: NodeId,
    pub kind: KindId,
    pub title: String,
    pub position: (f64, f64),
    pub size: (f64, f64),
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    pub body: f64,
    pub container: bool,
    pub parent: Option<NodeId>,
}

impl Node {
    pub const DEFAULT_WIDTH: f64 = 170.0;
    pub const MIN_WIDTH: f64 = 120.0;
    pub const HEADER_HEIGHT: f64 = 30.0;
    pub const PORT_ROW: f64 = 22.0;
    pub const FOOTER: f64 = 10.0;
    pub const GRID_STEP: f64 = 10.0;
    pub const CONTAINER_WIDTH: f64 = 460.0;
    pub const CONTAINER_HEIGHT: f64 = 300.0;
    pub const CONTAINER_GRIP: f64 = 10.0;

    pub fn default_size() -> (f64, f64) {
        (Self::DEFAULT_WIDTH, 0.0)
    }

    pub fn default_container_size() -> (f64, f64) {
        (Self::CONTAINER_WIDTH, Self::CONTAINER_HEIGHT)
    }

    pub fn rows(&self) -> usize {
        self.inputs.len().max(self.outputs.len())
    }

    pub fn content_height(&self) -> f64 {
        Self::HEADER_HEIGHT + self.body + self.rows() as f64 * Self::PORT_ROW + Self::FOOTER
    }

    pub fn width(&self) -> f64 {
        self.size.0.max(Self::MIN_WIDTH)
    }

    pub fn height(&self) -> f64 {
        self.content_height().max(self.size.1)
    }

    pub fn resize(&mut self, size: (f64, f64)) {
        self.size = (
            size.0.max(Self::MIN_WIDTH),
            size.1.max(self.content_height()),
        );
    }

    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        let (x, y) = self.position;
        (x, y, x + self.width(), y + self.height())
    }

    pub fn grabbable(&self, point: (f64, f64)) -> bool {
        let (min_x, min_y, max_x, max_y) = self.bounds();

        if !contains((min_x, min_y, max_x, max_y), point) {
            return false;
        }

        point.1 >= max_y - Self::HEADER_HEIGHT
            || point.0 <= min_x + Self::CONTAINER_GRIP
            || point.0 >= max_x - Self::CONTAINER_GRIP
            || point.1 <= min_y + Self::CONTAINER_GRIP
            || point.1 >= max_y - Self::CONTAINER_GRIP
    }

    pub fn port_count(&self, kind: PortKind) -> usize {
        match kind {
            PortKind::Input => self.inputs.len(),
            PortKind::Output => self.outputs.len(),
        }
    }

    pub fn port_label(&self, kind: PortKind, index: usize) -> Option<&str> {
        self.port(kind, index).map(|port| port.name.as_str())
    }

    pub fn port_type(&self, kind: PortKind, index: usize) -> Option<&str> {
        self.port(kind, index)
            .map(|port| port.ty.as_str())
            .filter(|ty| !ty.is_empty())
    }

    fn port(&self, kind: PortKind, index: usize) -> Option<&Port> {
        match kind {
            PortKind::Input => self.inputs.get(index),
            PortKind::Output => self.outputs.get(index),
        }
    }

    pub fn port_position(&self, kind: PortKind, index: usize) -> (f64, f64) {
        let (min_x, _, max_x, max_y) = self.bounds();
        let x = match kind {
            PortKind::Input => min_x + PORT_RADIUS,
            PortKind::Output => max_x - PORT_RADIUS,
        };
        let header_low = max_y - Self::HEADER_HEIGHT;
        let y = header_low - (index as f64 + 0.5) * Self::PORT_ROW;
        (x, y)
    }

    pub fn handle_box(&self, handle: Handle, reach: f64) -> (f64, f64, f64, f64) {
        let (min_x, min_y, max_x, max_y) = self.bounds();
        let left = (min_x + reach).min(max_x);
        let right = (max_x - reach).max(min_x);
        let bottom = (min_y + reach).min(max_y);
        let top = (max_y - reach).max(min_y);

        match handle {
            Handle::TopLeft => (min_x, top, left, max_y),
            Handle::Top => (left, top, right, max_y),
            Handle::TopRight => (right, top, max_x, max_y),
            Handle::Right => (right, min_y, max_x, top),
            Handle::BottomRight => (right, min_y, max_x, bottom),
            Handle::Bottom => (left, min_y, right, bottom),
            Handle::BottomLeft => (min_x, min_y, left, bottom),
            Handle::Left => (min_x, bottom, left, top),
        }
    }

    pub fn resize_from(
        &mut self,
        handle: Handle,
        start: (f64, f64, f64, f64),
        delta: (f64, f64),
        snap: bool,
    ) {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = start;
        let min_height = self.content_height();
        let grid = |value: f64| {
            if snap {
                (value / Self::GRID_STEP).round() * Self::GRID_STEP
            } else {
                value
            }
        };

        if handle.west() {
            let width = grid(start.2 - start.0 - delta.0).max(Self::MIN_WIDTH);
            min_x = start.2 - width;
        }

        if handle.east() {
            let width = grid(start.2 - start.0 + delta.0).max(Self::MIN_WIDTH);
            max_x = start.0 + width;
        }

        if handle.south() {
            let height = grid(start.3 - start.1 - delta.1).max(min_height);
            min_y = start.3 - height;
        }

        if handle.north() {
            let height = grid(start.3 - start.1 + delta.1).max(min_height);
            max_y = start.1 + height;
        }

        self.position = (min_x, min_y);
        self.size = (max_x - min_x, max_y - min_y);
    }
}

pub const PORT_RADIUS: f64 = 4.5;
pub const HANDLE_REACH: f64 = 12.0;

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
        size: (f64, f64),
        inputs: &[Port],
        outputs: &[Port],
    ) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;

        self.push_node(Node {
            id,
            kind,
            title: title.into(),
            position,
            size,
            inputs: inputs.to_vec(),
            outputs: outputs.to_vec(),
            body: 0.0,
            container: false,
            parent: None,
        })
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
        size: (f64, f64),
        inputs: &[Port],
        outputs: &[Port],
    ) -> NodeId {
        self.next_id = self.next_id.max(id.0 + 1);

        self.push_node(Node {
            id,
            kind,
            title: title.into(),
            position,
            size,
            inputs: inputs.to_vec(),
            outputs: outputs.to_vec(),
            body: 0.0,
            container: false,
            parent: None,
        })
    }

    fn push_node(&mut self, mut node: Node) -> NodeId {
        let id = node.id;
        let size = node.size;
        node.resize(size);
        self.nodes.push(node);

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

        for node in &mut self.nodes {
            if node.parent == Some(id) {
                node.parent = None;
            }
        }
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
        let plain = self
            .nodes
            .iter()
            .rev()
            .find(|node| !node.container && contains(node.bounds(), world));

        if let Some(node) = plain {
            return Some(node.id);
        }

        self.nodes
            .iter()
            .rev()
            .find(|node| node.container && node.grabbable(world))
            .map(|node| node.id)
    }

    pub fn adopt(&mut self, id: NodeId) {
        let Some(node) = self.node(id) else {
            return;
        };

        let (min_x, min_y, max_x, max_y) = node.bounds();
        let center = ((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);

        let candidates: Vec<(NodeId, f64)> = self
            .nodes
            .iter()
            .filter(|other| other.container && other.id != id)
            .filter(|other| contains(other.bounds(), center))
            .filter(|other| !self.descends_from(other.id, id))
            .map(|other| (other.id, area(other.bounds())))
            .collect();

        let parent = candidates
            .into_iter()
            .min_by(|(_, left), (_, right)| left.total_cmp(right))
            .map(|(id, _)| id);

        if let Some(node) = self.node_mut(id) {
            node.parent = parent;
        }
    }

    pub fn members(&self, id: NodeId) -> Vec<NodeId> {
        let mut found = Vec::new();
        let mut queue = vec![id];

        while let Some(current) = queue.pop() {
            for node in self.nodes.iter().filter(|node| node.parent == Some(current)) {
                if !found.contains(&node.id) {
                    found.push(node.id);
                    queue.push(node.id);
                }
            }
        }

        found
    }

    pub fn adopt_all(&mut self) {
        let ids: Vec<NodeId> = self.nodes.iter().map(|node| node.id).collect();

        for id in ids {
            self.adopt(id);
        }
    }

    pub fn depth(&self, id: NodeId) -> usize {
        let mut depth = 0;
        let mut current = self.node(id).and_then(|node| node.parent);

        while let Some(parent) = current {
            depth += 1;

            if depth > self.nodes.len() {
                break;
            }

            current = self.node(parent).and_then(|node| node.parent);
        }

        depth
    }

    fn descends_from(&self, node: NodeId, ancestor: NodeId) -> bool {
        let mut current = self.node(node).and_then(|node| node.parent);

        while let Some(id) = current {
            if id == ancestor {
                return true;
            }

            current = self.node(id).and_then(|node| node.parent);
        }

        false
    }

    pub fn handle_at(&self, world: (f64, f64), reach: f64) -> Option<(NodeId, Handle)> {
        self.nodes.iter().rev().find_map(|node| {
            Handle::ALL
                .into_iter()
                .find(|handle| contains(node.handle_box(*handle, reach), world))
                .map(|handle| (node.id, handle))
        })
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

fn area((min_x, min_y, max_x, max_y): (f64, f64, f64, f64)) -> f64 {
    (max_x - min_x) * (max_y - min_y)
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
        let inputs: Vec<Port> = inputs.iter().map(|name| Port::new(*name)).collect();
        let outputs: Vec<Port> = outputs.iter().map(|name| Port::new(*name)).collect();

        graph.add_node(
            KindId::default(),
            title,
            position,
            Node::default_size(),
            &inputs,
            &outputs,
        )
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
            Node::default_size(),
            &[Port::new("a")],
            &[Port::new("b")],
        );
        let fresh = add(&mut graph, "Fresh", (0.0, 0.0), &[], &[]);

        assert_eq!(restored, NodeId(7));
        assert_eq!(fresh, NodeId(8));
        assert_eq!(graph.node(restored).unwrap().position, (10.0, 20.0));
        assert_eq!(
            graph.node(restored).unwrap().inputs,
            vec![Port::new("a")]
        );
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
    fn a_port_sits_in_the_port_band_under_the_header() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a", "b"], &["result"]);
        let node = graph.node(node).unwrap();

        let header_low = node.bounds().3 - Node::HEADER_HEIGHT;
        let band_high = header_low;
        let band_low = band_high - node.rows() as f64 * Node::PORT_ROW;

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
    fn the_body_of_a_node_sits_under_the_port_band() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a", "b"], &["result"]);
        let node = graph.node_mut(node).unwrap();
        node.body = 40.0;

        let header_low = node.bounds().3 - Node::HEADER_HEIGHT;
        let band_low = header_low - node.rows() as f64 * Node::PORT_ROW;
        let body_low = node.bounds().1 + Node::FOOTER;

        assert_eq!(band_low - body_low, 40.0);

        for kind in [PortKind::Input, PortKind::Output] {
            for index in 0..node.port_count(kind) {
                let y = node.port_position(kind, index).1;
                assert!(y > band_low && y < header_low);
            }
        }
    }

    #[test]
    fn a_resized_node_keeps_the_size_it_was_given() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a"], &["b"]);
        let node = graph.node_mut(node).unwrap();

        node.resize((240.0, 180.0));

        assert_eq!(node.width(), 240.0);
        assert_eq!(node.height(), 180.0);
        assert_eq!(node.bounds(), (0.0, 0.0, 240.0, 180.0));
    }

    #[test]
    fn a_resized_node_never_shrinks_below_its_content() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a", "b"], &["result"]);
        let node = graph.node_mut(node).unwrap();
        let content = node.content_height();

        node.resize((10.0, 10.0));

        assert_eq!(node.width(), Node::MIN_WIDTH);
        assert_eq!(node.height(), content);
    }

    #[test]
    fn a_port_center_stays_inside_the_node() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a"], &["b"]);
        let node = graph.node(node).unwrap();
        let (min_x, min_y, max_x, max_y) = node.bounds();

        for kind in [PortKind::Input, PortKind::Output] {
            let (x, y) = node.port_position(kind, 0);

            assert!(x - PORT_RADIUS >= min_x && x + PORT_RADIUS <= max_x, "{kind:?} {x}");
            assert!(y - PORT_RADIUS >= min_y && y + PORT_RADIUS <= max_y, "{kind:?} {y}");
        }
    }

    #[test]
    fn a_resize_handle_sits_in_the_bottom_right_corner() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a"], &["b"]);
        let (_, min_y, max_x, _) = graph.node(node).unwrap().bounds();

        assert_eq!(
            graph.handle_at((max_x - 2.0, min_y + 2.0), HANDLE_REACH),
            Some((node, Handle::BottomRight))
        );
        assert_eq!(graph.handle_at((max_x - 60.0, min_y + 30.0), HANDLE_REACH), None);
    }

    #[test]
    fn every_edge_and_corner_offers_a_handle() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a"], &["b"]);
        let (min_x, min_y, max_x, max_y) = graph.node(node).unwrap().bounds();
        let middle_x = (min_x + max_x) / 2.0;
        let middle_y = (min_y + max_y) / 2.0;
        let probe = |point| graph.handle_at(point, HANDLE_REACH).map(|(_, handle)| handle);

        assert_eq!(probe((min_x + 2.0, max_y - 2.0)), Some(Handle::TopLeft));
        assert_eq!(probe((middle_x, max_y - 2.0)), Some(Handle::Top));
        assert_eq!(probe((max_x - 2.0, max_y - 2.0)), Some(Handle::TopRight));
        assert_eq!(probe((max_x - 2.0, middle_y)), Some(Handle::Right));
        assert_eq!(probe((max_x - 2.0, min_y + 2.0)), Some(Handle::BottomRight));
        assert_eq!(probe((middle_x, min_y + 2.0)), Some(Handle::Bottom));
        assert_eq!(probe((min_x + 2.0, min_y + 2.0)), Some(Handle::BottomLeft));
        assert_eq!(probe((min_x + 2.0, middle_y)), Some(Handle::Left));
    }

    #[test]
    fn dragging_the_bottom_edge_down_grows_the_node() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a"], &["b"]);
        let start = graph.node(node).unwrap().bounds();
        let height = graph.node(node).unwrap().height();

        graph
            .node_mut(node)
            .unwrap()
            .resize_from(Handle::Bottom, start, (0.0, -50.0), false);

        let node = graph.node(node).unwrap();
        assert_eq!(node.height(), height + 50.0);
        assert_eq!(node.position, (0.0, -50.0));
    }

    #[test]
    fn dragging_the_top_edge_up_grows_the_node() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a"], &["b"]);
        let start = graph.node(node).unwrap().bounds();
        let height = graph.node(node).unwrap().height();

        graph
            .node_mut(node)
            .unwrap()
            .resize_from(Handle::Top, start, (0.0, 50.0), false);

        let node = graph.node(node).unwrap();
        assert_eq!(node.height(), height + 50.0);
        assert_eq!(node.position, (0.0, 0.0));
    }

    #[test]
    fn dragging_the_left_edge_moves_the_position() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a"], &["b"]);
        let start = graph.node(node).unwrap().bounds();
        let width = graph.node(node).unwrap().width();

        graph
            .node_mut(node)
            .unwrap()
            .resize_from(Handle::Left, start, (-40.0, 0.0), false);

        let node = graph.node(node).unwrap();
        assert_eq!(node.width(), width + 40.0);
        assert_eq!(node.position, (-40.0, 0.0));
    }

    #[test]
    fn a_dragged_edge_stops_at_the_minimum_size() {
        let mut graph = Graph::new();
        let node = add(&mut graph, "Add", (0.0, 0.0), &["a", "b"], &["result"]);
        let start = graph.node(node).unwrap().bounds();
        let content = graph.node(node).unwrap().content_height();

        graph
            .node_mut(node)
            .unwrap()
            .resize_from(Handle::Bottom, start, (0.0, 500.0), false);

        let first = graph.node(node).unwrap();
        assert_eq!(first.height(), content);
        assert_eq!(first.position, (0.0, 0.0));

        graph
            .node_mut(node)
            .unwrap()
            .resize_from(Handle::Right, start, (-500.0, 0.0), false);

        assert_eq!(graph.node(node).unwrap().width(), Node::MIN_WIDTH);
    }

    fn container(graph: &mut Graph, position: (f64, f64)) -> NodeId {
        let id = graph.add_node(
            KindId::default(),
            "Zone",
            position,
            Node::default_container_size(),
            &[Port::new("run")],
            &[Port::new("run")],
        );

        if let Some(node) = graph.node_mut(id) {
            node.container = true;
        }

        id
    }

    #[test]
    fn a_container_is_grabbed_by_its_header_and_its_border() {
        let mut graph = Graph::new();
        let zone = container(&mut graph, (0.0, 0.0));
        let (min_x, min_y, max_x, max_y) = graph.node(zone).unwrap().bounds();

        assert_eq!(graph.node_at((min_x + 40.0, max_y - 10.0)), Some(zone));
        assert_eq!(graph.node_at((min_x + 3.0, min_y + 40.0)), Some(zone));
        assert_eq!(graph.node_at((max_x - 3.0, min_y + 40.0)), Some(zone));
        assert_eq!(graph.node_at((max_x - 40.0, min_y + 40.0)), None);
    }

    #[test]
    fn a_node_inside_a_container_keeps_the_click() {
        let mut graph = Graph::new();
        let zone = container(&mut graph, (0.0, 0.0));
        let inner = add(&mut graph, "Inner", (100.0, 60.0), &[], &[]);
        graph.node_mut(inner).unwrap().parent = Some(zone);

        let (min_x, min_y, max_x, max_y) = graph.node(inner).unwrap().bounds();
        let center = ((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);

        assert_eq!(graph.node_at(center), Some(inner));
    }

    #[test]
    fn dropping_a_node_inside_a_container_makes_it_a_member() {
        let mut graph = Graph::new();
        let zone = container(&mut graph, (0.0, 0.0));
        let node = add(&mut graph, "Node", (100.0, 100.0), &[], &[]);

        graph.adopt(node);
        assert_eq!(graph.node(node).unwrap().parent, Some(zone));

        graph.node_mut(node).unwrap().position = (900.0, 900.0);
        graph.adopt(node);
        assert_eq!(graph.node(node).unwrap().parent, None);
    }

    #[test]
    fn a_nested_container_takes_the_innermost_parent() {
        let mut graph = Graph::new();
        let outer = container(&mut graph, (0.0, 0.0));
        let inner = container(&mut graph, (60.0, 60.0));
        graph.node_mut(inner).unwrap().size = (120.0, 120.0);

        let node = add(&mut graph, "Node", (80.0, 80.0), &[], &[]);
        graph.adopt_all();

        assert_eq!(graph.node(node).unwrap().parent, Some(inner));
        assert_eq!(graph.node(inner).unwrap().parent, Some(outer));
        assert_eq!(graph.members(outer), vec![inner, node]);
    }

    #[test]
    fn removing_a_container_releases_its_members() {
        let mut graph = Graph::new();
        let zone = container(&mut graph, (0.0, 0.0));
        let node = add(&mut graph, "Node", (100.0, 100.0), &[], &[]);
        graph.adopt(node);

        graph.remove_node(zone);

        assert_eq!(graph.node(node).unwrap().parent, None);
    }
}