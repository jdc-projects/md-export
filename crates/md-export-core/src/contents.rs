//! Makes the list of contents of a combined document, or of any if an option of the renderer asks for it.

use md_export_contract::{CONTENTS, Data, Kind, Node, Part};
use serde_json::Value;

use crate::{Assets, config::Step, html::is_note};

/// The option of a renderer that says how deep headings can be to be listed, and what it is without.
const DEPTH: &str = "contents_depth";
const USUAL_DEPTH: u64 = 3;

/// Puts the list first, and moves where the `parts` start. A renderer that does not say what it draws is older than this, and
/// makes a list itself.
pub(crate) fn add(step: &Step, root: &mut Node, assets: &Assets, parts: &mut [usize]) {
    let manifest = &step.program.manifest;
    let is_wanted = !parts.is_empty() || step.options.get("contents") == Some(&Value::Bool(true));
    if manifest.draws.is_none() || !is_wanted {
        return;
    }
    // The renderer says what is wrong with any other.
    let deepest = step.options.get(DEPTH).and_then(Value::as_u64);
    let mut headings = vec![];
    find(root, deepest.unwrap_or(USUAL_DEPTH), &mut headings);
    if headings.is_empty() {
        return;
    }
    let mut contents = list(&headings, assets);
    contents.data.get_or_insert_default().role = Some(CONTENTS.into());
    if !manifest.is_drawing(Part::Page) {
        without_pages(&mut contents);
    }
    if let Some(children) = root.children_mut() {
        children.insert(0, contents);
        parts.iter_mut().for_each(|start| *start += 1);
    }
}

struct Entry<'a> {
    depth: u8,
    heading: &'a Node,
}

fn find<'a>(node: &'a Node, deepest: u64, headings: &mut Vec<Entry<'a>>) {
    if let Kind::Heading { depth, .. } = node.kind {
        if u64::from(depth) <= deepest {
            headings.push(Entry {
                depth,
                heading: node,
            });
        }
        return;
    }
    // Notes may be drawn nowhere.
    for child in node.children().iter().filter(|child| !is_note(child)) {
        find(child, deepest, headings);
    }
}

/// The entries, each with those below it in a list of its own.
fn list(entries: &[Entry<'_>], assets: &Assets) -> Node {
    let mut items = vec![];
    let mut rest = entries;
    while let [first, others @ ..] = rest {
        let below = others.iter().take_while(|entry| entry.depth > first.depth);
        let (below, after) = others.split_at(below.count());
        let mut children = vec![entry(first.heading, assets)];
        if !below.is_empty() {
            children.push(list(below, assets));
        }
        items.push(node(Kind::ListItem {
            checked: None,
            children,
        }));
        rest = after;
    }
    let mut list = node(Kind::List {
        ordered: false,
        start: None,
        spread: false,
        children: items,
    });
    list.data.get_or_insert_default().marker = Some(String::new());
    list
}

fn entry(heading: &Node, assets: &Assets) -> Node {
    let url = format!("#{}", heading.id().unwrap_or_default());
    let link = |children| Kind::Link {
        url: url.clone(),
        title: None,
        children,
    };
    let title = heading.children().iter();
    let title = title.flat_map(|node| brief(node, assets)).collect();
    let mut dots = node(Kind::Text {
        value: String::new(),
    });
    dots.data.get_or_insert_default().filler = true;
    let mut page = node(link(vec![]));
    page.data.get_or_insert_default().page = true;
    node(Kind::Paragraph {
        children: vec![node(link(title)), dots, page],
    })
}

/// What a heading says, with neither its notes, its links and its looks, nor its pictures, which may be of any size.
fn brief(from: &Node, assets: &Assets) -> Vec<Node> {
    let is_inline = |url: &str| {
        let asset = url.strip_prefix("asset:").and_then(|name| assets.get(name));
        asset.is_some_and(|asset| asset.inline.is_some())
    };
    let text = |value| vec![node(Kind::Text { value })];
    match &from.kind {
        Kind::FootnoteReference { .. } => return vec![],
        Kind::Image { url, alt, .. } if !is_inline(url) => {
            return text(alt.clone().unwrap_or_default());
        }
        Kind::Break => return text(" ".into()),
        _ => {}
    }
    let children = from.children().iter();
    let children = children.flat_map(|child| brief(child, assets)).collect();
    if let Kind::Link { .. } = from.kind {
        return children;
    }
    let mut brief = Node {
        kind: from.kind.clone(),
        position: from.position,
        data: from.data.as_ref().map(|data| Data {
            file: data.file.clone(),
            style: data.style.clone(),
            ..Data::default()
        }),
    };
    if let Some(own) = brief.children_mut() {
        *own = children;
    }
    vec![brief]
}

fn node(kind: Kind) -> Node {
    Node {
        kind,
        position: None,
        data: None,
    }
}

/// Makes ordinary links of those that show a page, and leaves out dots, for a renderer without pages.
pub(crate) fn without_pages(node: &mut Node) {
    let Some(children) = node.children_mut() else {
        return;
    };
    children.retain_mut(|child| {
        without_pages(child);
        let Some(data) = &mut child.data else {
            return true;
        };
        let (page, filler) = (data.page, data.filler);
        data.page = false;
        data.filler = false;
        match &child.kind {
            Kind::Link { children, .. } => !page || !children.is_empty(),
            Kind::Text { value } => !filler || !value.is_empty(),
            _ => true,
        }
    });
}
