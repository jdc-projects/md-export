use std::collections::HashMap;

use md_export_contract::{Kind, Node};

/// The footnotes, which md-export gives in the order of their numbers.
#[derive(Default)]
pub(crate) struct Notes<'a> {
    pub(crate) drawn: Vec<(&'a str, &'a Node)>,
    /// By name, counted from 1.
    numbers: HashMap<&'a str, usize>,
}

impl<'a> Notes<'a> {
    pub(crate) fn of(root: &'a Node) -> Self {
        let mut notes = Self::default();
        for node in root.children() {
            if let Kind::FootnoteDefinition { identifier, .. } = &node.kind {
                notes.drawn.push((identifier, node));
                notes.numbers.insert(identifier, notes.drawn.len());
            }
        }
        notes
    }

    pub(crate) fn number(&self, name: &str) -> Option<usize> {
        self.numbers.get(name).copied()
    }
}
