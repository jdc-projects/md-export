//! Makes the parts that transforms build with simpler for renderers, and Markdown of those that a renderer does not draw.

use std::{mem, ops::RangeInclusive};

use md_export_contract::{Attributes, COLLAPSIBLE, Colour, Data, Kind, Look, Node, Part, Tone};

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
const MOST_COLUMNS: usize = 12;
/// In each other. Typst has a limit of its own, and nothing could be read long before it.
const DEEPEST_COLUMNS: usize = 4;
/// Beyond these, one would have no width.
const SHARES: RangeInclusive<f64> = 0.1..=100.0;

/// Gives each box what its name stood for before a box could say how it looks, unless it does. Only after the last transform,
/// as one that is older may give a box another name, or make something else of it.
pub(crate) fn follow_names(node: &mut Node) {
    if node.look().is_none() && node.marker().is_none() && !node.has_columns() {
        follow_name(node);
    }
    for child in node.children_mut().into_iter().flatten() {
        follow_names(child);
    }
}

fn follow_name(node: &mut Node) {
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
    let columns = node.columns();
    if columns.len() > MOST_COLUMNS || !columns.iter().all(|share| SHARES.contains(share)) {
        return Err(format!(
            "gave `columns` that are not at most {MOST_COLUMNS} numbers from {} to {}",
            SHARES.start(),
            SHARES.end()
        ));
    }
    let Some(marker) = node.marker() else {
        return Ok(());
    };
    if node.look().is_some() && matches!(node.kind, Kind::ContainerDirective { .. }) {
        return Err("gave a box both a `look` and a `marker`".into());
    }
    if marker.chars().count() > LONGEST_MARKER || marker.contains(char::is_control) {
        return Err(format!(
            "gave a `marker` that is not at most {LONGEST_MARKER} characters in one line"
        ));
    }
    Ok(())
}

pub(crate) fn check_nesting(root: &Node) -> Result<(), String> {
    if nesting(root) > DEEPEST_COLUMNS {
        return Err(format!(
            "put more than {DEEPEST_COLUMNS} columns in each other"
        ));
    }
    Ok(())
}

fn nesting(node: &Node) -> usize {
    let inside = node.children().iter().map(nesting).max();
    inside.unwrap_or_default() + usize::from(node.has_columns())
}

/// Leaves nothing in a node with columns but what is in them. If it has a title or a look of its own, that is a box around
/// them, so renderers have only one of both to draw.
pub(crate) fn separate_columns(node: &mut Node) {
    let Some(children) = node.children_mut() else {
        return;
    };
    for mut child in mem::take(children) {
        separate_columns(&mut child);
        if !child.has_columns() {
            children.push(child);
            continue;
        }
        let (columns, mut notes) = without_box_or_notes(child);
        children.push(columns);
        children.append(&mut notes);
    }
}

/// Also gives the footnotes, which would take up a column.
fn without_box_or_notes(mut node: Node) -> (Node, Vec<Node>) {
    let (position, file) = (node.position, node.file().map(Into::into));
    let is_box = node.look().is_some() || node.marker().is_some();
    let columns = node.data.as_mut().map(|data| mem::take(&mut data.columns));
    let Kind::ContainerDirective {
        name,
        attributes,
        children,
    } = &mut node.kind
    else {
        unreachable!("only these have columns");
    };
    let (notes, mut cells): (Vec<_>, Vec<_>) = mem::take(children).into_iter().partition(is_note);
    let label = cells.first().is_some_and(Node::is_label);
    let label = label.then(|| cells.remove(0));
    let is_box = is_box || label.is_some() || attributes.title.is_some();
    let inside = Node {
        kind: Kind::ContainerDirective {
            name: name.clone(),
            attributes: Attributes::default(),
            children: cells,
        },
        position,
        data: Some(Data {
            columns: columns.unwrap_or_default(),
            file,
            names: if is_box {
                vec![]
            } else {
                node.data.take().unwrap_or_default().names
            },
            ..Data::default()
        }),
    };
    if !is_box {
        return (inside, notes);
    }
    children.extend(label);
    children.push(inside);
    (node, notes)
}

/// Turns what the renderer does not draw into the nodes of Markdown. Columns need boxes too, as what is in one with a marker
/// would otherwise be in several.
pub(crate) fn simplify(root: &mut Node, draws: &[Part]) {
    let has_boxes = draws.contains(&Part::Box);
    if !has_boxes || !draws.contains(&Part::Columns) {
        without_parts(root, has_boxes);
        settle_all(root);
    }
}

fn without_parts(node: &mut Node, has_boxes: bool) {
    let Some(children) = node.children_mut() else {
        return;
    };
    for mut child in mem::take(children) {
        without_parts(&mut child, has_boxes);
        let is_box = matches!(child.kind, Kind::ContainerDirective { .. });
        if !is_box || has_boxes && !child.has_columns() {
            children.push(child);
        } else {
            children.append(&mut without_part(child));
        }
    }
}

/// A quote that starts with the title, or only what is in it if it would have no box.
fn without_part(mut node: Node) -> Vec<Node> {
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
    if node.marker().is_none() && !node.has_columns() {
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
