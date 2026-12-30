//! Numbers what a transform asks for, such as captions, and names it where links lead to it.

use std::collections::HashMap;

use md_export_contract::{Count, Kind, Node};
use percent_encoding::percent_decode_str;

use crate::{html::is_note, numbers};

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
        counts: HashMap::new(),
        known: HashMap::new(),
        nodes: 0,
        first: HashMap::new(),
    };
    counter.walk(root, false);
    counter.walk(root, true);
    name_links(root, &counter.known);
}

fn has_count(node: &Node) -> bool {
    node.data.as_ref().is_some_and(|data| data.count.is_some())
        || node.children().iter().any(has_count)
}

struct Counter<I> {
    /// The numbers of the headings that are still to come.
    chapters: I,
    chapter: Option<String>,
    counts: HashMap<Count, usize>,
    /// What each place with a number is called.
    known: HashMap<String, String>,
    /// How many nodes there were so far, and at which one each name is first, as links lead there.
    nodes: usize,
    first: HashMap<String, usize>,
}

impl<I: Iterator<Item = Option<String>>> Counter<I> {
    /// Notes are drawn after all else, and have no chapters.
    fn walk(&mut self, node: &mut Node, are_notes: bool) {
        for child in node.children_mut().into_iter().flatten() {
            match (is_note(child), are_notes) {
                (false, true) => self.walk(child, true),
                (true, false) => {}
                _ => {
                    self.visit(child, are_notes);
                }
            }
        }
    }

    /// Gives what the node is called, if what is around it is called that too.
    fn visit(&mut self, node: &mut Node, is_in_note: bool) -> Option<String> {
        let start = self.nodes;
        self.nodes += 1;
        for name in node.names().iter().map(String::as_str).chain(node.id()) {
            self.first.entry(name.into()).or_insert(start);
        }
        if let Kind::Heading { .. } = node.kind
            && !is_in_note
            && let Some(chapter) = self.chapters.next().flatten()
            && !chapter.contains('.')
        {
            self.chapter = Some(chapter);
            self.counts.retain(|count, _| !count.by_chapter);
        }
        let mut label = self.number(node);
        let is_figure = node.children().iter().any(Node::is_caption);
        for child in node.children_mut().into_iter().flatten() {
            if is_note(child) {
                continue;
            }
            let own = self.visit(child, is_in_note);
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
        let by_chapter = count.by_chapter;
        let number = self.counts.entry(count).or_default();
        *number += 1;
        let words = without_number(value);
        let chapter = self.chapter.as_ref().filter(|_| by_chapter);
        *value = match chapter {
            Some(chapter) => format!("{words}{chapter}.{number}"),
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
