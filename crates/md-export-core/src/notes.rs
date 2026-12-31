//! Puts footnotes in the order that every format numbers them in.

use std::{
    collections::{HashMap, HashSet},
    mem,
};

use md_export_contract::{Kind, Node};

/// The names of those that are drawn: each that the text refers to, followed by those that only it leads to. So on paper,
/// a note is on the page that leads to it.
pub(crate) fn order(root: &Node) -> Vec<String> {
    let mut notes = HashMap::new();
    find(root, &mut notes);
    let mut seen = HashSet::new();
    let mut ordered = vec![];
    let mut pending = vec![]; // the next is last
    let mut node = root;
    loop {
        let mut found = vec![];
        for child in node.children() {
            references(child, &mut found);
        }
        found.retain(|name| notes.contains_key(name) && seen.insert(*name));
        pending.extend(found.into_iter().rev());
        let Some(name) = pending.pop() else {
            return ordered;
        };
        ordered.push(name.to_owned());
        node = notes[name];
    }
}

/// Of two with the same name, the first counts, as on GitHub.
fn find<'a>(node: &'a Node, notes: &mut HashMap<&'a str, &'a Node>) {
    if let Kind::FootnoteDefinition { identifier, .. } = &node.kind {
        notes.entry(identifier).or_insert(node);
    }
    for child in node.children() {
        find(child, notes);
    }
}

/// Those in the text, not in the notes in it.
fn references<'a>(node: &'a Node, found: &mut Vec<&'a str>) {
    match &node.kind {
        Kind::FootnoteReference { identifier } => found.push(identifier),
        Kind::FootnoteDefinition { .. } => {}
        _ => {
            for child in node.children() {
                references(child, found);
            }
        }
    }
}

/// Puts the notes that are drawn at the end of the document, in their order, and leaves out the others. `parts` is where
/// each document starts, if it is several combined.
pub(crate) fn arrange(root: &mut Node, parts: &mut [usize]) {
    let order = order(root);
    let is_note = |node: &Node| matches!(node.kind, Kind::FootnoteDefinition { .. });
    for start in parts {
        let before = root.children().iter().take(*start);
        *start -= before.filter(|node| is_note(node)).count();
    }
    let mut notes = HashMap::new();
    take(root, &mut notes);
    if let Some(children) = root.children_mut() {
        children.extend(order.iter().filter_map(|name| notes.remove(name).flatten()));
    }
}

fn take(node: &mut Node, notes: &mut HashMap<String, Option<Node>>) {
    let Some(children) = node.children_mut() else {
        return;
    };
    for mut child in mem::take(children) {
        let Kind::FootnoteDefinition { identifier, .. } = &child.kind else {
            take(&mut child, notes);
            children.push(child);
            continue;
        };
        let name = identifier.clone();
        let is_first = !notes.contains_key(&name);
        if is_first {
            notes.insert(name.clone(), None); // before those in it
        }
        take(&mut child, notes);
        if is_first {
            notes.insert(name, Some(child));
        }
    }
}
