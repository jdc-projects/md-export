//! What the older names of boxes stand for, and what becomes of boxes for a renderer that has none.

use std::mem;

use md_export_contract::{COLLAPSIBLE, Colour, Data, Kind, Look, Node, Part, Tone};

use crate::html::{add, is_note, only_names, settle_all};

/// Each with its colour on a light page and on a dark one.
const ACCENTS: [(&str, &str, &str); 5] = [
    ("note", "#0969da", "#6cb6ff"),
    ("tip", "#1a7f37", "#57d364"),
    ("important", "#8250df", "#c297ff"),
    ("warning", "#976500", "#e3b341"),
    ("caution", "#cf222e", "#ff8a80"),
];
/// The other name that has a meaning.
pub(crate) const DETAILS: &str = "details";
const OPEN: &str = "▼";
/// What browsers call one that does not say what is in it.
const UNNAMED: &str = "Details";
/// In characters. A longer one would be text.
const LONGEST_MARKER: usize = 8;

/// Gives a box what its name stood for before a box could say how it looks, unless it does.
pub(crate) fn follow_name(node: &mut Node) {
    if node.look().is_some() || node.marker().is_some() {
        return;
    }
    let Kind::ContainerDirective {
        name,
        attributes,
        children,
    } = &mut node.kind
    else {
        return;
    };
    if name == DETAILS {
        if !children.first().is_some_and(Node::is_label) {
            attributes.title.get_or_insert_with(|| UNNAMED.into());
        }
        let data = node.data.get_or_insert_default();
        data.marker = Some(OPEN.into());
        data.role.get_or_insert_with(|| COLLAPSIBLE.into());
    } else if let Some((_, light, dark)) = ACCENTS.iter().find(|(known, ..)| known == name) {
        let tone = |text: &str| Tone::try_from(text.to_owned()).expect("they are colours");
        node.data.get_or_insert_default().look = Some(Look {
            accent: Some(Colour::Two {
                light: tone(light),
                dark: tone(dark),
            }),
            ..Look::default()
        });
    }
}

/// Whether what a transform says of the look of a node can be drawn.
pub(crate) fn check(node: &Node) -> Result<(), String> {
    let is_box = matches!(node.kind, Kind::ContainerDirective { .. });
    let is_list = matches!(node.kind, Kind::List { .. });
    let kind = node.kind.name();
    if node.look().is_some() && !is_box {
        return Err(format!("gave a `look` to a node of type {kind:?}"));
    }
    let Some(marker) = node.marker() else {
        return Ok(());
    };
    if !is_box && !is_list {
        return Err(format!("gave a `marker` to a node of type {kind:?}"));
    }
    if node.look().is_some() {
        return Err("gave a box both a `look` and a `marker`".into());
    }
    if marker.chars().count() > LONGEST_MARKER || marker.contains(char::is_control) {
        return Err(format!(
            "gave a `marker` that is not at most {LONGEST_MARKER} characters in one line"
        ));
    }
    Ok(())
}

/// Turns what the renderer does not draw into the nodes of Markdown.
pub(crate) fn simplify(root: &mut Node, draws: &[Part]) {
    if !draws.contains(&Part::Box) {
        without_boxes(root);
        settle_all(root);
    }
}

fn without_boxes(node: &mut Node) {
    let Some(children) = node.children_mut() else {
        return;
    };
    for mut child in mem::take(children) {
        without_boxes(&mut child);
        if let Kind::ContainerDirective { .. } = child.kind {
            children.append(&mut without_box(child));
        } else {
            children.push(child);
        }
    }
}

/// A quote that starts with the title, or only what is in it if it would have a marker instead of a box.
fn without_box(mut node: Node) -> Vec<Node> {
    let (position, file) = (node.position, node.file().map(Into::into));
    let new = |kind| Node {
        kind,
        position,
        data: Some(Data {
            file: file.clone(),
            ..Data::default()
        })
        .filter(|data| *data != Data::default()),
    };
    let mut nodes = vec![];
    if let Kind::ContainerDirective {
        attributes,
        children,
        ..
    } = &mut node.kind
    {
        nodes.extend(attributes.title.take().map(|value| {
            let children = vec![new(Kind::Text { value })];
            let children = vec![new(Kind::Strong { children })];
            new(Kind::Paragraph { children })
        }));
        nodes.append(children);
    }
    let names = node.names().to_vec();
    if node.marker().is_none() {
        let mut quote = new(Kind::Blockquote { children: nodes });
        add(&mut quote, names);
        return vec![quote];
    }
    if let Some(first) = nodes.iter_mut().find(|node| !is_note(node)) {
        add(first, names);
    } else if !names.is_empty() {
        nodes.push(only_names(names));
    }
    nodes
}
