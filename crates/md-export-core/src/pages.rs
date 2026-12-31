//! Where the writer of a document has pages start, or turned, with comments such as `<!-- page break -->`.
//!
//! Each is an empty paragraph that says so in its `data` until all transforms have run, as one could replace the block after it.

use std::mem;

use md_export_contract::{Data, Kind, Node, Position};

use crate::{At, Warning, html::is_note};

const BREAK: &str = "page break";
const LANDSCAPE: &str = "landscape";
const PORTRAIT: &str = "portrait";

/// What HTML in the document asks for, if it is only a comment that does.
pub(crate) fn of_comment(html: &str) -> Option<Data> {
    of_words(html.trim().strip_prefix("<!--")?.strip_suffix("-->")?)
}

/// What a comment with these words asks for, if anything.
pub(crate) fn of_words(words: &str) -> Option<Data> {
    let words: Vec<_> = words.split_whitespace().map(str::to_lowercase).collect();
    let (new_page, landscape) = match words.join(" ").as_str() {
        BREAK => (true, None),
        LANDSCAPE => (false, Some(true)),
        PORTRAIT => (false, Some(false)),
        _ => return None,
    };
    Some(Data {
        new_page,
        landscape,
        ..Data::default()
    })
}

/// Stands for the comment that asks for this.
pub(crate) fn mark(data: Data, position: Position) -> Node {
    Node {
        kind: Kind::Paragraph { children: vec![] },
        position: Some(position),
        data: Some(data),
    }
}

/// Whether it is there only for the pages of what comes after it.
pub(crate) fn is_mark(node: &Node) -> bool {
    matches!(&node.kind, Kind::Paragraph { children } if children.is_empty())
        && (node.is_on_new_page() || turn_of(node).is_some())
        && !node.is_label()
}

fn turn_of(node: &Node) -> Option<bool> {
    node.data.as_ref()?.landscape
}

/// For one with this `data` where no page can start.
pub(crate) fn misplaced(data: Option<&Data>, at: At) -> Warning {
    let words = match data.and_then(|data| data.landscape) {
        None => BREAK,
        Some(true) => LANDSCAPE,
        Some(false) => PORTRAIT,
    };
    let message = format!(
        "`<!-- {words} -->` is left out, as it only works between the blocks of a document, on a line of its own"
    );
    Warning { at, message }
}

/// Leaves out the breaks before all else, as nobody would call what comes after them the start of the document.
pub(crate) fn without_first(root: &mut Node) {
    if let Some(children) = root.children_mut() {
        let is_break = |node: &&Node| is_mark(node) && turn_of(node).is_none();
        let first = children.iter().take_while(is_break).count();
        children.drain(..first);
    }
}

/// Has the block after each start the page, and says for all blocks whether their page is turned.
pub(crate) fn settle(root: &mut Node, warnings: &mut Vec<Warning>) {
    let mut is_waiting = false;
    let mut is_turned = false;
    // Of the last block, if there is one yet.
    let mut before = None;
    let mut children = vec![];
    for mut child in root.children_mut().map_or_default(mem::take) {
        if is_mark(&child) {
            is_waiting |= child.is_on_new_page();
            is_turned = turn_of(&child).unwrap_or(is_turned);
            continue;
        }
        leave_out(&mut child, true, warnings);
        if !is_note(&child) {
            let is_so = turn_of(&child).unwrap_or(is_turned);
            // A title may still come before the first.
            let is_start = is_waiting || before.is_some_and(|before| before != is_so);
            if is_start || is_so || turn_of(&child).is_some() {
                let data = child.data.get_or_insert_default();
                data.new_page |= is_start;
                data.landscape = is_so.then_some(true);
            }
            (before, is_waiting) = (Some(is_so), false);
        }
        children.push(child);
    }
    if let Some(own) = root.children_mut() {
        *own = children;
    }
}

/// Says so for each that is not between the blocks of the document itself, which no transform has changed yet.
pub(crate) fn leave_out_inside(root: &mut Node, warnings: &mut Vec<Warning>) {
    for child in root.children_mut().into_iter().flatten() {
        leave_out(child, false, warnings);
    }
}

/// The first block of all, and of each of the `parts`, starts a page anyway. HTML would have an empty one.
pub(crate) fn settle_first(root: &mut Node, parts: &[usize]) {
    let Some(children) = root.children_mut() else {
        return;
    };
    for start in [0].iter().chain(parts) {
        let mut after = children.iter_mut().skip(*start);
        if let Some(data) = after
            .find(|node| !is_note(node))
            .and_then(|node| node.data.as_mut())
        {
            data.new_page = false;
        }
    }
}

/// `is_changed` is whether some may be of plugins, which nobody has to hear of, unlike those of an included file.
fn leave_out(node: &mut Node, is_changed: bool, warnings: &mut Vec<Warning>) {
    let Some(children) = node.children_mut() else {
        return;
    };
    children.retain(|child| {
        let is_mark = is_mark(child);
        if is_mark && (!is_changed || child.file().is_some()) {
            warnings.push(misplaced(child.data.as_ref(), At::node(child)));
        }
        !is_mark
    });
    for child in children {
        leave_out(child, is_changed, warnings);
    }
}
