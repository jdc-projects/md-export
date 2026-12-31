//! Keeps the places that HTML names, with `id` or `<a name>`, by giving the names to what is drawn there.

use std::mem;

use md_export_contract::{Data, Kind, Node, Position};

use crate::{pages::is_mark as is_mark_of_page, transform::fill_rows};

use super::tidy::is_empty_link;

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
pub(crate) fn add(node: &mut Node, mut names: Vec<String>) {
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

/// Adds the names of a place after a node to the last thing that is drawn in it.
pub(crate) fn add_end(node: &mut Node, names: Vec<String>) {
    if names.is_empty() {
        return;
    }
    if let Kind::Code { .. } = node.kind {
        let data = node.data.get_or_insert_default();
        return data.end_names.extend(names);
    }
    let is_root = matches!(node.kind, Kind::Root { .. });
    let is_whole = matches!(node.kind, Kind::Heading { .. });
    let has_last = !is_whole && node.children().iter().any(is_last);
    let children = node.children_mut().filter(|_| has_last);
    let last = children.and_then(|children| children.iter_mut().rev().find(|child| is_last(child)));
    match last {
        Some(last) => add_end(last, names),
        None if is_root => {}
        None => add_last(node, names),
    }
}

fn is_last(node: &Node) -> bool {
    node.kind != Kind::Break && !is_note(node) && !is_mark_of_page(node)
}

/// Notes are drawn elsewhere.
pub(crate) fn is_note(node: &Node) -> bool {
    matches!(node.kind, Kind::FootnoteDefinition { .. })
}

/// Stands for places after which nothing is drawn, until what is around it is known.
pub(crate) fn only_names(names: Vec<String>) -> Node {
    Node {
        kind: Kind::Paragraph { children: vec![] },
        position: None,
        data: Some(Data {
            names,
            ..Data::default()
        }),
    }
}

/// Whether nothing is drawn for a node: one that is there only for its names, or a table that a transform took all out of.
fn is_nothing(node: &Node) -> bool {
    match &node.kind {
        Kind::Paragraph { children } => children.is_empty() && is_named(node) && !node.is_label(),
        Kind::Text { value } => value.is_empty() && is_named(node),
        Kind::Table { children, .. } | Kind::TableRow { children } => children.is_empty(),
        _ => false,
    }
}

/// Gives the names of what is not drawn to what comes next in the document, or at the end of what it is in, to what is
/// before. Only code keeps those of its end apart.
pub(crate) fn settle_all(node: &mut Node) {
    let mut waiting = vec![];
    let mut children = vec![];
    for mut child in node.children_mut().map_or_default(mem::take) {
        settle_all(&mut child);
        if is_mark_of_page(&child) {
            waiting.append(&mut take(&mut child));
            children.push(child);
            continue;
        }
        if is_nothing(&child) {
            waiting.append(&mut take(&mut child));
            continue;
        }
        if !is_note(&child) {
            add(&mut child, mem::take(&mut waiting));
        }
        children.push(child);
    }
    // A note is drawn even if there is nothing in it, and only what is in it can be linked to.
    if children.is_empty() && !waiting.is_empty() && is_note(node) {
        children.push(only_names(mem::take(&mut waiting)));
    }
    if let Some(own) = node.children_mut() {
        *own = children;
    }
    let is_code = matches!(node.kind, Kind::Code { .. });
    if !is_code && !node.end_names().is_empty() {
        let data = node.data.take().map(|mut data| {
            waiting.append(&mut data.end_names);
            data
        });
        node.data = data.filter(|data| *data != Data::default());
    }
    add_end(node, waiting);
    if let Kind::Table { align, children } = &mut node.kind {
        fill_rows(align, children);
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
        if !is_empty_link(&node)
            && let Some(children) = node.children_mut()
        {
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
