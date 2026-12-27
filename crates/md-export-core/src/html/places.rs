//! Keeps the places that HTML names, with `id` or `<a name>`, by giving the names to what is drawn there.

use std::mem;

use md_export_contract::{Data, Kind, Node, Position};

/// An empty text, which stands for a place in a line until all of the line is known.
pub(super) fn mark(names: Vec<String>, position: Position) -> Node {
    Node {
        kind: Kind::Text {
            value: String::new(),
        },
        position: Some(position),
        data: Some(Data {
            names,
            ..Data::default()
        }),
    }
}

pub(super) fn is_named(node: &Node) -> bool {
    !node.names().is_empty()
}

fn is_mark(node: &Node) -> bool {
    is_named(node) && matches!(&node.kind, Kind::Text { value } if value.is_empty())
}

/// Puts names before those that the node has.
pub(super) fn add(node: &mut Node, mut names: Vec<String>) {
    if !names.is_empty() {
        let own = &mut node.data.get_or_insert_default().names;
        names.append(own);
        *own = names;
    }
}

/// Adds the names of a place that is after all that is drawn.
pub(super) fn add_last(node: &mut Node, names: Vec<String>) {
    if !names.is_empty() {
        node.data.get_or_insert_default().names.extend(names);
    }
}

pub(super) fn take(node: &mut Node) -> Vec<String> {
    let names = node
        .data
        .as_mut()
        .map_or_default(|data| mem::take(&mut data.names));
    node.data = node.data.take().filter(|data| *data != Data::default());
    names
}

/// Takes the names of nodes and of all that is in them, and the marks out.
pub(super) fn take_all(nodes: &mut Vec<Node>) -> Vec<String> {
    let mut names = vec![];
    nodes.retain_mut(|node| {
        let is_mark = is_mark(node);
        names.append(&mut take(node));
        names.extend(node.children_mut().map_or_default(take_all));
        !is_mark
    });
    names
}

/// Gives the names of the marks in a line to what comes after them, or at its end to what is before. What it returns is
/// left, as nothing in the line is drawn.
pub(super) fn settle(nodes: &mut Vec<Node>) -> Vec<String> {
    let left = give(nodes);
    let last = nodes.iter_mut().rev().find(|node| node.kind != Kind::Break);
    match last {
        Some(last) => {
            add_last(last, left);
            vec![]
        }
        None => left,
    }
}

/// Gives the names that nothing comes after.
fn give(nodes: &mut Vec<Node>) -> Vec<String> {
    let mut waiting = vec![];
    for mut node in mem::take(nodes) {
        if is_mark(&node) {
            waiting.append(&mut take(&mut node));
            continue;
        }
        let mut left = vec![];
        if let Some(children) = node.children_mut() {
            left = give(children);
            if children.is_empty() {
                waiting.append(&mut take(&mut node));
                waiting.append(&mut left);
                continue;
            }
        }
        if node.kind != Kind::Break {
            add(&mut node, mem::take(&mut waiting));
        }
        waiting.append(&mut left);
        nodes.push(node);
    }
    waiting
}
