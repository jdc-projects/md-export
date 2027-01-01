//! Gives headings numbers, if the design asks for them, and the links that name a heading its number.

use std::collections::HashMap;

use md_export_contract::{CONTENTS, Design, Kind, Manifest, Node, Part};
use percent_encoding::percent_decode_str;

use crate::{Assets, headings::text, html::is_note};

/// Between a number and what it is of. A line cannot end there.
const GAP: char = '\u{a0}';

struct Numbered {
    number: String,
    text: String,
}

/// `is_drawn` is whether the renderer draws those of headings by itself. In links, they are always text.
fn add(root: &mut Node, assets: &Assets, is_drawn: bool) {
    let mut depths = vec![];
    find(root, &mut |_, depth| depths.push(depth));
    let mut numbers = numbers(&depths).into_iter();
    let mut known = HashMap::new();
    find(root, &mut |heading, _| {
        let Some(number) = numbers.next().flatten() else {
            return;
        };
        let text = text(heading, assets);
        let data = heading.data.get_or_insert_default();
        for name in data.id.iter().chain(&data.names) {
            let (number, text) = (number.clone(), text.clone());
            known.insert(name.clone(), Numbered { number, text });
        }
        if is_drawn {
            data.number = Some(number);
        } else {
            put_before(heading, &number);
        }
    });
    if !known.is_empty() {
        name_links(root, &known, assets, false);
    }
}

/// Gives headings the numbers that the design asks for, and takes away those from plugins.
pub(crate) fn settle(
    root: &mut Node,
    assets: &Assets,
    design: Option<&Design>,
    manifest: &Manifest,
) {
    remove(root);
    if design.is_some_and(|design| design.numbered_headings) {
        add(root, assets, manifest.is_drawing(Part::Numbers));
    }
}

/// Takes away those that a plugin made up.
fn remove(root: &mut Node) {
    find(root, &mut |heading, _| {
        if let Some(data) = &mut heading.data {
            data.number = None;
        }
    });
}

/// In the order of the document. Notes may be drawn nowhere, so they do not count.
pub(crate) fn find(node: &mut Node, work: &mut impl FnMut(&mut Node, u8)) {
    if let Kind::Heading { depth, .. } = node.kind {
        work(node, depth);
        return;
    }
    for child in node.children_mut().into_iter().flatten() {
        if !is_note(child) {
            find(child, work);
        }
    }
}

/// The number of each heading. Only one of level 1 is the title, and has none. One that skips a level counts as if it did not,
/// so that no number has a zero.
pub(crate) fn numbers(depths: &[u8]) -> Vec<Option<String>> {
    let mut first = depths.iter().filter(|depth| **depth == 1);
    let has_title = first.next().is_some() && first.next().is_none();
    // The depth and the count of each level that is open.
    let mut open: Vec<(u8, usize)> = vec![];
    let number = |depth: &u8| {
        if has_title && *depth == 1 {
            return None;
        }
        let mut before = 0;
        while let Some((_, count)) = open.pop_if(|(above, _)| *above >= *depth) {
            before = count;
        }
        open.push((*depth, before + 1));
        let counts: Vec<_> = open.iter().map(|(_, count)| count.to_string()).collect();
        Some(counts.join("."))
    };
    depths.iter().map(number).collect()
}

fn put_before(node: &mut Node, number: &str) {
    if let Some(children) = node.children_mut() {
        let text = Node {
            kind: Kind::Text {
                value: format!("{number}{GAP}"),
            },
            position: None,
            data: None,
        };
        children.insert(0, text);
    }
}

/// Those with the text of the heading that they lead to, and all in a list of contents, but for the numbers of pages.
fn name_links(
    node: &mut Node,
    known: &HashMap<String, Numbered>,
    assets: &Assets,
    is_contents: bool,
) {
    // One in a heading would be a second number there.
    if let Kind::Heading { .. } = node.kind {
        return;
    }
    let is_contents = is_contents || node.role() == Some(CONTENTS);
    if let Kind::Link { url, children, .. } = &node.kind {
        let name = url.strip_prefix('#');
        let name = name.map(|name| percent_decode_str(name).decode_utf8_lossy());
        let target = name.and_then(|name| known.get(&*name));
        if let Some(target) = target
            .filter(|_| !children.is_empty() && !node.data.as_ref().is_some_and(|data| data.page))
            && (is_contents || text(node, assets) == target.text)
        {
            put_before(node, &target.number);
        }
        return;
    }
    for child in node.children_mut().into_iter().flatten() {
        name_links(child, known, assets, is_contents);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(depths: &[u8]) -> String {
        let numbers = numbers(depths).into_iter();
        let numbers: Vec<_> = numbers.map(|it| it.unwrap_or("-".into())).collect();
        numbers.join(" ")
    }

    #[test]
    fn numbers_go_by_what_is_open() {
        assert_eq!(joined(&[1, 2, 3, 3, 2, 3]), "- 1 1.1 1.2 2 2.1");
        assert_eq!(joined(&[2, 3, 2]), "1 1.1 2");
        // Several of level 1, as in a combined document.
        assert_eq!(joined(&[1, 2, 1, 2, 2]), "1 1.1 2 2.1 2.2");
        // Skipped levels.
        assert_eq!(joined(&[1, 2, 4, 3, 4, 2]), "- 1 1.1 1.2 1.2.1 2");
        assert_eq!(joined(&[3, 2]), "1 2");
    }
}
