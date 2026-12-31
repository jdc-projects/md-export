//! Finds where each footnote is drawn.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Value, json};

/// Moves the footnotes out of the tree, and marks the reference that draws each one with `first`. Also gives, for each
/// note the text refers to, those to draw there: itself, then those only it leads to.
///
/// Decided here, as a note that leads back to itself may never settle if Typst has to look for the first, and as Typst
/// can lose a note inside another at the end of a page. Text comes before notes, so that a note is on the page where
/// the text refers to it, and what a note leads to before the next.
pub(crate) fn take_notes(
    root: &mut Value,
) -> (BTreeMap<String, Value>, BTreeMap<String, Vec<String>>) {
    let mut notes = BTreeMap::new();
    remove_notes(root, &mut notes);
    let mut references = References::default();
    references.mark(root, true);
    let mut leads = BTreeMap::new();
    for first in std::mem::take(&mut references.found) {
        let mut names = vec![];
        let mut pending = vec![first.clone()];
        while let Some(name) = pending.pop() {
            if let Some(note) = notes.get_mut(&name) {
                references.mark(note, false);
                pending.extend(references.found.drain(..).rev());
            }
            names.push(name);
        }
        leads.insert(first, names);
    }
    notes.retain(|name, _| references.seen.contains(name));
    (notes, leads)
}

/// Of two with the same name, the first counts, as on GitHub.
fn remove_notes(view: &mut Value, notes: &mut BTreeMap<String, Value>) {
    let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) else {
        return;
    };
    for mut child in std::mem::take(children) {
        if child["type"] != "footnoteDefinition" {
            remove_notes(&mut child, notes);
            children.push(child);
            continue;
        }
        let name = child["identifier"].as_str().unwrap_or_default().to_owned();
        if !notes.contains_key(&name) {
            notes.insert(name.clone(), Value::Null);
            remove_notes(&mut child, notes);
            notes.insert(name, child);
        }
    }
}

#[derive(Default)]
struct References {
    seen: HashSet<String>,
    /// Notes whose own references are still to be marked.
    found: Vec<String>,
}

impl References {
    /// `draws` is whether a reference here may draw its note.
    fn mark(&mut self, view: &mut Value, draws: bool) {
        if view["type"] == "footnoteReference" {
            let name = view["identifier"].as_str().unwrap_or_default().to_owned();
            let is_first = self.seen.insert(name.clone());
            view["first"] = (is_first && draws).into();
            if is_first {
                self.found.push(name);
            }
        }
        let is_table = view["type"] == "table";
        let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) else {
            return;
        };
        if let [header, first_row, ..] = children.as_mut_slice()
            && is_table
            && draws
        {
            // Those in the header have then been seen, so none is `first` below.
            self.move_notes(header, first_row);
        }
        for child in children {
            self.mark(child, draws);
        }
    }

    /// The header of a table is drawn again on each page, and notes longer than a page would never let the rows start.
    fn move_notes(&mut self, header: &mut Value, first_row: &mut Value) {
        let Some(cell) = first_row.pointer_mut("/children/0") else {
            return;
        };
        let start = self.found.len();
        self.mark(header, false);
        let names = &self.found[start..];
        if names.is_empty() {
            return;
        }
        let mut inside = vec![json!({ "type": "notes", "names": names })];
        if let Some(children) = cell.get_mut("children").and_then(Value::as_array_mut) {
            inside.append(children);
        }
        cell["children"] = inside.into();
    }
}
