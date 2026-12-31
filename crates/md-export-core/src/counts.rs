//! Numbers what a transform asks for, such as captions, and names it where links lead to it.

use std::{collections::HashMap, mem};

use md_export_contract::{Count, Kind, Node};
use percent_encoding::percent_decode_str;

use crate::{At, Warning, notes, numbers};

/// Can be repeated, as a later transform, or another document before it, changes the numbers.
pub(crate) fn fill(root: &mut Node) {
    if !has_count(root) {
        return;
    }
    let mut depths = vec![];
    numbers::find(root, &mut |_, depth| depths.push(depth));
    let mut counter = Counter {
        chapters: numbers::numbers(&depths).into_iter(),
        chapter: None,
        started: 0,
        notes: HashMap::new(),
        is_in_note: false,
        counts: HashMap::new(),
        known: HashMap::new(),
        nodes: 0,
        first: HashMap::new(),
    };
    let order = notes::order(root);
    let mut notes = HashMap::new();
    take_notes(root, &mut notes);
    counter.visit(root);
    // Drawn after all else. One that nothing refers to is not drawn.
    for name in order {
        if let Some(note) = notes.get_mut(&name) {
            counter.chapter = counter.notes.get(&name).cloned().flatten();
            counter.is_in_note = true;
            counter.visit(note);
        }
    }
    put_back(root, &mut notes);
    name_links(root, &counter.known);
}

/// Leaves an empty note in place of each.
fn take_notes(node: &mut Node, notes: &mut HashMap<String, Node>) {
    for child in node.children_mut().into_iter().flatten() {
        let Kind::FootnoteDefinition { identifier, .. } = &child.kind else {
            take_notes(child, notes);
            continue;
        };
        let identifier = identifier.clone();
        let is_first = !notes.contains_key(&identifier);
        let empty = Node {
            kind: Kind::FootnoteDefinition {
                identifier: identifier.clone(),
                children: vec![],
            },
            position: None,
            data: None,
        };
        if is_first {
            notes.insert(identifier.clone(), empty.clone()); // before those in it
        }
        take_notes(child, notes);
        if is_first {
            notes.insert(identifier, mem::replace(child, empty));
        }
    }
}

fn put_back(node: &mut Node, notes: &mut HashMap<String, Node>) {
    if let Kind::FootnoteDefinition { identifier, .. } = &node.kind
        && let Some(note) = notes.remove(identifier)
    {
        *node = note;
    }
    for child in node.children_mut().into_iter().flatten() {
        put_back(child, notes);
    }
}

/// Says which links are left without words, as what they lead to has no number.
pub(crate) fn check(node: &Node, warnings: &mut Vec<Warning>) {
    if let Kind::Link { url, children, .. } = &node.kind
        && let [
            Node {
                kind: Kind::Text { value },
                data: Some(data),
                ..
            },
        ] = &children[..]
        && data.label
        && value.is_empty()
    {
        warnings.push(Warning {
            at: At::node(node),
            message: format!("link to {url} has no words, as what it leads to has no number"),
        });
    }
    for child in node.children() {
        check(child, warnings);
    }
}

fn has_count(node: &Node) -> bool {
    node.data.as_ref().is_some_and(|data| data.count.is_some())
        || node.children().iter().any(has_count)
}

/// Which one it is, and its number.
type Chapter = (usize, String);

struct Counter<I> {
    /// The numbers of the headings that are still to come.
    chapters: I,
    chapter: Option<Chapter>,
    /// How many chapters there were so far.
    started: usize,
    /// Those that are referred to, each with the chapter of the first reference.
    notes: HashMap<String, Option<Chapter>>,
    is_in_note: bool,
    /// By chapter too, if they start again there. A note may add to one that has ended.
    counts: HashMap<(Count, Option<usize>), usize>,
    /// What each place with a number is called.
    known: HashMap<String, String>,
    /// How many nodes there were so far, and at which one each name is first, as links lead there.
    nodes: usize,
    first: HashMap<String, usize>,
}

impl<I: Iterator<Item = Option<String>>> Counter<I> {
    /// Gives what the node is called, if what is around it is called that too.
    fn visit(&mut self, node: &mut Node) -> Option<String> {
        let start = self.nodes;
        self.nodes += 1;
        for name in node.names().iter().map(String::as_str).chain(node.id()) {
            self.first.entry(name.into()).or_insert(start);
        }
        if let Kind::Heading { .. } = node.kind
            && !self.is_in_note
            && let Some(chapter) = self.chapters.next().flatten()
            && !chapter.contains('.')
        {
            self.started += 1;
            self.chapter = Some((self.started, chapter));
        }
        if let Kind::FootnoteReference { identifier } = &node.kind {
            let chapter = self.notes.entry(identifier.clone());
            chapter.or_insert_with(|| self.chapter.clone());
        }
        let mut label = self.number(node);
        let is_figure = node.children().iter().any(Node::is_caption);
        for child in node.children_mut().into_iter().flatten() {
            let own = self.visit(child);
            label = label.or(own);
        }
        let is_caption = node.is_caption();
        let name = label?;
        self.name(node, &name, start);
        let is_whole = matches!(
            node.kind,
            Kind::Paragraph { .. } | Kind::Heading { .. } | Kind::TableCell { .. }
        );
        (!is_figure && (!is_whole || is_caption)).then_some(name)
    }

    fn number(&mut self, node: &mut Node) -> Option<String> {
        let count = node.data.as_ref()?.count.clone()?;
        let Kind::Text { value } = &mut node.kind else {
            return None;
        };
        let chapter = self.chapter.as_ref().filter(|_| count.by_chapter);
        let started = chapter.map(|(started, _)| *started);
        let number = self.counts.entry((count, started)).or_default();
        *number += 1;
        let words = without_number(value);
        *value = match chapter {
            Some((_, chapter)) => format!("{words}{chapter}.{number}"),
            None => format!("{words}{number}"),
        };
        Some(value.clone())
    }

    /// Names those places that are first in what starts at the node `start`.
    fn name(&mut self, node: &Node, label: &str, start: usize) {
        for name in node.names() {
            if self.first.get(name).is_some_and(|first| *first < start) {
                continue;
            }
            self.known
                .entry(name.clone())
                .or_insert_with(|| label.into());
        }
        for child in node.children() {
            self.name(child, label, start);
        }
    }
}

/// The words before a number, such as `2.1`, that an earlier time put there.
fn without_number(text: &str) -> &str {
    let words = text.trim_end_matches(|letter: char| letter.is_ascii_digit());
    match words.strip_suffix('.') {
        Some(chapter)
            if words.len() < text.len() && chapter.ends_with(|it: char| it.is_ascii_digit()) =>
        {
            without_number(chapter)
        }
        _ => words,
    }
}

fn name_links(node: &mut Node, known: &HashMap<String, String>) {
    if let Kind::Link { url, children, .. } = &mut node.kind {
        let name = url.strip_prefix('#');
        let name = name.map(|name| percent_decode_str(name).decode_utf8_lossy());
        if let Some(label) = name.and_then(|name| known.get(&*name)) {
            for child in children {
                set(child, label);
            }
        }
        return;
    }
    for child in node.children_mut().into_iter().flatten() {
        name_links(child, known);
    }
}

fn set(node: &mut Node, label: &str) {
    if node.data.as_ref().is_some_and(|data| data.label)
        && let Kind::Text { value } = &mut node.kind
    {
        *value = label.into();
    }
    for child in node.children_mut().into_iter().flatten() {
        set(child, label);
    }
}
