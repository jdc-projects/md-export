use std::collections::HashMap;

use md_export_contract::{Kind, Node};

/// The footnotes, which are at the end in the order that the text refers to them.
#[derive(Default)]
pub(crate) struct Notes<'a> {
    definitions: HashMap<&'a str, &'a Node>,
    /// By name, counted from 1.
    numbers: HashMap<&'a str, usize>,
    pub(crate) drawn: Vec<(&'a str, &'a Node)>,
}

impl<'a> Notes<'a> {
    pub(crate) fn of(root: &'a Node) -> Self {
        let mut notes = Self::default();
        notes.find(root);
        notes.count(root);
        // What only a note refers to comes after what the text does.
        let mut next = 0;
        while let Some((_, note)) = notes.drawn.get(next).copied() {
            note.children().iter().for_each(|child| notes.count(child));
            next += 1;
        }
        notes
    }

    pub(crate) fn number(&self, name: &str) -> Option<usize> {
        self.numbers.get(name).copied()
    }

    /// Of two with the same name, the first counts, as on GitHub.
    fn find(&mut self, node: &'a Node) {
        if let Kind::FootnoteDefinition { identifier, .. } = &node.kind {
            self.definitions.entry(identifier).or_insert(node);
        }
        node.children().iter().for_each(|child| self.find(child));
    }

    fn count(&mut self, node: &'a Node) {
        match &node.kind {
            Kind::FootnoteDefinition { .. } => return,
            Kind::FootnoteReference { identifier } => {
                let name = identifier.as_str();
                if let Some(note) = self.definitions.get(name).copied()
                    && !self.numbers.contains_key(name)
                {
                    self.drawn.push((name, note));
                    self.numbers.insert(name, self.drawn.len());
                }
            }
            _ => {}
        }
        node.children().iter().for_each(|child| self.count(child));
    }
}
