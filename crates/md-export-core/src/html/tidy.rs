//! Leaves out the space that a browser does not draw.

use md_export_contract::{Kind, Node, Style};

use super::places::is_named;

/// Makes each run of whitespace one space, or one line break of the source, and leaves out any at the start or end of a
/// line. Then joins texts beside each other, and drops what is left with nothing in it.
pub(super) fn tidy(nodes: &mut Vec<Node>) {
    collapse(nodes, &mut true);
    trim_lines(nodes);
    join(nodes);
}

pub(super) fn collapsed(text: &str) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(is_space) {
        collapsed.push_str(&rest[..at]);
        let after = rest[at..].trim_start_matches(is_space);
        let space = &rest[at..rest.len() - after.len()];
        collapsed.push(if space.contains('\n') { '\n' } else { ' ' });
        rest = after;
    }
    collapsed + rest
}

fn is_space(character: char) -> bool {
    character.is_ascii_whitespace()
}

/// One that Markdown has, as a plugin may give it words. HTML's are left out before.
pub(super) fn is_empty_link(node: &Node) -> bool {
    matches!(&node.kind, Kind::Link { children, .. } if children.is_empty())
}

/// `after_space` is whether the line has just started, or has a space before these.
fn collapse(nodes: &mut [Node], after_space: &mut bool) {
    for node in nodes {
        if is_empty_link(node) {
            *after_space = false;
            continue;
        }
        match &mut node.kind {
            Kind::Text { value } => {
                *value = collapsed(value);
                if *after_space && value.starts_with(is_space) {
                    value.remove(0);
                }
                if !value.is_empty() {
                    *after_space = value.ends_with(is_space);
                }
            }
            Kind::Break => *after_space = true,
            _ => match node.children_mut() {
                Some(children) => collapse(children, after_space),
                None => *after_space = false,
            },
        }
    }
}

fn trim_lines(nodes: &mut [Node]) {
    let is_break = |node: &Node| node.kind == Kind::Break;
    for line in nodes.split_mut(is_break) {
        trim_end(line);
    }
}

/// Gives whether anything is left that ends the line.
fn trim_end(nodes: &mut [Node]) -> bool {
    nodes.iter_mut().rev().any(|node| {
        if let Kind::Text { value } = &mut node.kind {
            value.truncate(value.trim_end_matches(is_space).len());
            return !value.is_empty();
        }
        if is_empty_link(node) {
            return true;
        }
        node.children_mut()
            .is_none_or(|children| trim_end(children))
    })
}

fn styles(node: &Node) -> &[Style] {
    node.data.as_ref().map_or(&[], |data| &data.style)
}

/// As the parser cuts text where any tag was, even one that is left out. Text stays apart where a place starts.
pub(super) fn join(nodes: &mut Vec<Node>) {
    let mut joined: Vec<Node> = vec![];
    for mut node in std::mem::take(nodes) {
        if !is_empty_link(&node)
            && let Some(children) = node.children_mut()
        {
            join(children);
            if children.is_empty() {
                continue;
            }
        }
        if matches!(&node.kind, Kind::Text { value } | Kind::InlineCode { value } if value.is_empty() && !is_named(&node))
        {
            continue;
        }
        let end = node.position.map(|position| position.end);
        // Each key is one of its own.
        if let (Kind::Text { value }, Some(last)) = (&node.kind, joined.last_mut())
            && !is_named(&node)
            && styles(&node) == styles(last)
            && !styles(&node).contains(&Style::Kbd)
            && let Kind::Text { value: before } = &mut last.kind
        {
            before.push_str(value);
            if let (Some(position), Some(end)) = (&mut last.position, end) {
                position.end = end;
            }
            continue;
        }
        joined.push(node);
    }
    *nodes = joined;
}
