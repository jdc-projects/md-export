//! What a document may hold, as read and as each transform leaves it.

use std::collections::BTreeSet;

use md_export_contract::{Kind, Node};

use crate::At;

/// The most levels in a document as read.
pub(crate) const DEPTH: usize = 28;

/// The most once transformed, as a code block becomes an image in a paragraph. Typst fails at 31 levels of quotes.
pub(crate) const TRANSFORMED_DEPTH: usize = DEPTH + 1;

/// More could not fit on a page, and every short row is filled up to its table's width.
pub(crate) const COLUMNS: usize = 100;

/// The longest name of a place, in bytes. A link to a longer one would be too long itself.
pub(crate) const NAME: usize = 7_999;

pub(crate) fn too_deep(most: usize) -> String {
    format!("nested more than {most} levels deep")
}

/// Gives the place and the problem, if there is one.
pub(crate) fn check(root: &Node, most: usize) -> Result<(), (At, String)> {
    let mut deepest = Deepest {
        most,
        note: 0,
        reference: None,
    };
    visit(root, 0, false, &mut deepest)?;
    // A note is drawn where it is referred to.
    match deepest.reference {
        Some((depth, node)) if depth + deepest.note > most => Err((At::node(node), too_deep(most))),
        _ => Ok(()),
    }
}

struct Deepest<'a> {
    most: usize,
    note: usize,
    reference: Option<(usize, &'a Node)>,
}

fn visit<'a>(
    node: &'a Node,
    depth: usize,
    in_note: bool,
    deepest: &mut Deepest<'a>,
) -> Result<(), (At, String)> {
    if depth > deepest.most {
        return Err((At::node(node), too_deep(deepest.most)));
    }
    if let Kind::TableRow { children } = &node.kind
        && children.len() > COLUMNS
    {
        let message = format!("table with more than {COLUMNS} columns");
        return Err((At::node(node), message));
    }
    let is_deeper = deepest.reference.is_none_or(|(deepest, _)| depth > deepest);
    if matches!(node.kind, Kind::FootnoteReference { .. }) && is_deeper {
        deepest.reference = Some((depth, node));
    }
    let in_note = in_note || matches!(node.kind, Kind::FootnoteDefinition { .. });
    if in_note {
        deepest.note = deepest.note.max(depth);
    }
    let mut children = node.children().iter();
    children.try_for_each(|child| visit(child, depth + 1, in_note, deepest))
}

/// The names of footnotes that are defined, and of those that are referred to.
#[derive(Default)]
pub(crate) struct Notes<'a> {
    pub(crate) defined: BTreeSet<&'a str>,
    pub(crate) referred: BTreeSet<&'a str>,
}

impl<'a> Notes<'a> {
    pub(crate) fn of(root: &'a Node) -> Self {
        let mut notes = Self::default();
        notes.add(root);
        notes
    }

    fn add(&mut self, node: &'a Node) {
        match &node.kind {
            Kind::FootnoteDefinition { identifier, .. } => _ = self.defined.insert(identifier),
            Kind::FootnoteReference { identifier } => _ = self.referred.insert(identifier),
            _ => {}
        }
        for child in node.children() {
            self.add(child);
        }
    }

    /// One that is referred to but not there.
    pub(crate) fn missing(&self) -> Option<&'a str> {
        self.referred.difference(&self.defined).next().copied()
    }
}
