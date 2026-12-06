use std::collections::{HashMap, HashSet};

use mlua::{MultiValue, Table, Value as LuaValue};

use super::value::Value;
use crate::graph::{Graph, NodeId, Port};

pub(super) fn outputs_from(result: MultiValue, names: &[Port]) -> Vec<Value> {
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

fn outputs_from_table(table: &Table, names: &[Port]) -> Vec<Value> {
    let mut values = vec![Value::Nil; names.len()];
    let mut named = false;

    for (index, name) in names.iter().enumerate() {
        match table.get::<LuaValue>(name.name.as_str()) {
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

pub(super) fn evaluation_order(graph: &Graph) -> Vec<NodeId> {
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

    for node in &graph.nodes {
        if let Some(count) = node
            .parent
            .filter(|parent| *parent != node.id && pending.contains_key(parent))
            .and_then(|_| pending.get_mut(&node.id))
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

        for node in graph.nodes.iter().filter(|node| node.parent == Some(id)) {
            if let Some(count) = pending.get_mut(&node.id) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    queue.push(node.id);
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

#[cfg(test)]
mod tests {
    use super::*;
    use mlua::Lua;

    fn names(list: &[&str]) -> Vec<Port> {
        list.iter().map(|name| Port::new(*name)).collect()
    }

    fn multi(lua: &Lua, source: &str) -> MultiValue {
        let value: LuaValue = lua.load(source).eval().expect("lua value");
        MultiValue::from_vec(vec![value])
    }

    #[test]
    fn a_named_table_fills_the_outputs_in_order() {
        let lua = Lua::new();
        let result = multi(&lua, r#"{ text = "hi", ok = true }"#);
        let values = outputs_from(result, &names(&["text", "ok"]));

        assert_eq!(values[0], Value::Text("hi".to_owned()));
        assert_eq!(values[1], Value::Bool(true));
    }

    #[test]
    fn a_positional_table_falls_back_to_the_sequence() {
        let lua = Lua::new();
        let result = multi(&lua, r#"{ 1, "two" }"#);
        let values = outputs_from(result, &names(&["a", "b"]));

        assert_eq!(values[0], Value::Number(1.0));
        assert_eq!(values[1], Value::Text("two".to_owned()));
    }

    #[test]
    fn a_missing_output_stays_nil() {
        let lua = Lua::new();
        let result = multi(&lua, r#"{ text = "hi" }"#);
        let values = outputs_from(result, &names(&["text", "ok"]));

        assert_eq!(values[1], Value::Nil);
    }

    #[test]
    fn a_container_is_ordered_before_the_nodes_inside_it() {
        let mut graph = Graph::new();
        let zone = graph.add_node(
            crate::nodes::KindId(1),
            "Zone",
            (0.0, 0.0),
            crate::graph::Node::default_container_size(),
            &[],
            &[],
        );
        let member = graph.add_node(
            crate::nodes::KindId(2),
            "Member",
            (40.0, 40.0),
            crate::graph::Node::default_size(),
            &[],
            &[],
        );

        graph.node_mut(zone).unwrap().container = true;
        graph.node_mut(member).unwrap().parent = Some(zone);

        let order = evaluation_order(&graph);
        let container_at = order.iter().position(|id| *id == zone).expect("zone");
        let member_at = order.iter().position(|id| *id == member).expect("member");

        assert!(container_at < member_at);
    }
}
