//! Makes the parts that transforms build with simpler for renderers, and Markdown of those that a renderer does not draw.

use std::{mem, ops::RangeInclusive};

use md_export_contract::{
    Attributes, COLLAPSIBLE, Colour, Data, Design, Kind, Look, Manifest, Node, Part, Tone,
};

use crate::colours;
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
const LONGEST_KIND: usize = 20;
const LONGEST_MARKER: usize = 8;
const MOST_COLUMNS: usize = 12;
/// In each other. Typst has a limit of its own, and nothing could be read long before it.
const DEEPEST_COLUMNS: usize = 4;
/// Beyond these, one would have no width.
const SHARES: RangeInclusive<f64> = 0.1..=100.0;

/// Of text, and of the space before a block.
const SIZES: RangeInclusive<f64> = 0.25..=8.0;
const SPACES: RangeInclusive<f64> = 0.0..=40.0;

/// Gives each box what its name stood for before a box could say how it looks, unless it does. Only after the last transform,
/// as one that is older may give a box another name, or make something else of it.
pub(crate) fn follow_names(node: &mut Node, design: Option<&Design>) {
    if node.look().is_none() && node.marker().is_none() && !node.has_columns() {
        follow_name(node, design);
    }
    if let Some(design) = design {
        follow_design(node, design);
    }
    for child in node.children_mut().into_iter().flatten() {
        follow_names(child, design);
    }
}

/// Says what the title of a box is to look like, so that no renderer has to work out what is readable.
fn follow_design(node: &mut Node, design: &Design) {
    if !matches!(node.kind, Kind::ContainerDirective { .. }) {
        return;
    }
    let boxes = design.boxes.as_ref();
    let is_filled = boxes.is_some_and(|boxes| boxes.title_fill == Some(true));
    // What renderers draw a plain box in anyway.
    let usual = || is_filled.then(|| Colour::One(tone("quiet")));
    let is_box = if node.is_group() {
        has_box(node)
    } else {
        !node.has_columns() || has_box(node) || node.children().first().is_some_and(Node::is_label)
    };
    let is_plain = is_box
        && node.marker().is_none()
        && node.look().is_none_or(|look| *look == Look::default());
    if is_plain && let Some(colour) = boxes.and_then(|boxes| boxes.colour.clone().or_else(usual)) {
        node.data.get_or_insert_default().look = Some(Look {
            accent: Some(colour),
            ..Look::default()
        });
    }
    let look = node.data.as_mut().and_then(|data| data.look.as_mut());
    if let Some(look) = look
        && let Some(accent) = &look.accent
    {
        look.title = colours::title_ink(accent, &design.colours, is_filled);
    }
}

fn tone(text: &str) -> Tone {
    Tone::try_from(text.to_owned()).expect("they are colours")
}

fn follow_name(node: &mut Node, design: Option<&Design>) {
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
        let own = design.and_then(|design| design.boxes.as_ref()?.colour.clone());
        node.data.get_or_insert_default().look = Some(Look {
            // What needs no attention is as the rest of the design.
            accent: own.filter(|_| name == "note").or(Some(Colour::Two {
                light: tone(light),
                dark: tone(dark),
            })),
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
    let size = node.look().and_then(|look| look.size);
    for (name, value, range) in [("size", size, SIZES), ("space", node.space(), SPACES)] {
        if value.is_some_and(|value| !range.contains(&value)) {
            let (least, most) = (range.start(), range.end());
            return Err(format!(
                "gave a `{name}` that is not a number from {least} to {most}"
            ));
        }
    }
    let count = node.data.as_ref().and_then(|data| data.count.as_ref());
    if count.is_some_and(|count| !is_kind(&count.of)) {
        return Err("gave a `count` whose `of` is not lowercase letters".into());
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

/// What is counted, which Word needs a short name for.
fn is_kind(of: &str) -> bool {
    (1..=LONGEST_KIND).contains(&of.len()) && of.bytes().all(|letter| letter.is_ascii_lowercase())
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

/// Leaves flow only where it can be, so that no renderer has to know: a new page at a block of the document itself, and space
/// before a block, unless that is beside a marker or a column. A group without a box, or with a marker, is one with an empty
/// marker, around what it is without the group.
pub(crate) fn settle_flow(root: &mut Node) {
    settle_inside(root, false);
}

/// `is_beside` is whether a marker stands beside where the node starts.
fn settle_inside(node: &mut Node, is_beside: bool) {
    let is_document = matches!(node.kind, Kind::Root { .. });
    let is_beside = match &node.kind {
        Kind::ListItem { .. } | Kind::FootnoteDefinition { .. } => true,
        Kind::ContainerDirective { attributes, .. } => {
            let marker = node.marker().filter(|_| attributes.title.is_none());
            marker.is_some_and(|marker| is_beside || !marker.is_empty())
        }
        _ => false,
    };
    let has_columns = node.has_columns();
    for (index, child) in node.children_mut().into_iter().flatten().enumerate() {
        let is_beside = is_beside && index == 0;
        let can_have_space = !is_note(child) && !has_columns && !is_beside;
        if let Some(data) = &mut child.data {
            data.new_page &= is_document && can_have_space;
            data.landscape = data
                .landscape
                .filter(|is_so| *is_so && is_document && can_have_space);
            data.space = data.space.filter(|space| *space > 0.0 && can_have_space);
            data.group &= matches!(child.kind, Kind::ContainerDirective { .. });
        }
        if child.is_group() {
            settle_group(child);
        }
        settle_inside(child, is_beside);
    }
}

fn settle_group(node: &mut Node) {
    match node.marker() {
        Some("") => {}
        None if has_box(node) => {}
        None => node.data.get_or_insert_default().marker = Some(String::new()),
        Some(_) => {
            let own = node.data.take().unwrap_or_default();
            let group = Data {
                group: true,
                marker: Some(String::new()),
                file: own.file.clone(),
                ..outside(Some(own.clone()))
            };
            let around = Node {
                kind: Kind::ContainerDirective {
                    name: String::new(),
                    attributes: Attributes::default(),
                    children: vec![],
                },
                position: node.position,
                data: Some(group),
            };
            let mut inside = mem::replace(node, around);
            inside.data = Some(Data {
                names: vec![],
                space: None,
                group: false,
                ..own
            });
            node.children_mut()
                .expect("a box has children")
                .push(inside);
        }
    }
}

/// Whether a group, or what has columns, says that it has a box.
fn has_box(node: &Node) -> bool {
    let is_titled = matches!(&node.kind, Kind::ContainerDirective { attributes, .. } if attributes.title.is_some());
    is_titled || node.look().is_some()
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
            ..if is_box {
                Data::default()
            } else {
                outside(node.data.take())
            }
        }),
    };
    if !is_box {
        return (inside, notes);
    }
    children.extend(label);
    children.push(inside);
    (node, notes)
}

/// What a node has by where it is, and not by how it is drawn.
fn outside(data: Option<Data>) -> Data {
    let Data {
        names,
        new_page,
        landscape,
        space,
        ..
    } = data.unwrap_or_default();
    Data {
        names,
        new_page,
        landscape,
        space,
        ..Data::default()
    }
}

/// Turns what the renderer does not draw into the nodes of Markdown. Columns need boxes too, as what is in one with a marker
/// would otherwise be in several.
pub(crate) fn simplify(root: &mut Node, manifest: &Manifest) {
    let has_boxes = manifest.is_drawing(Part::Box);
    if !has_boxes || !manifest.is_drawing(Part::Columns) {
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
pub(crate) fn without_part(mut node: Node) -> Vec<Node> {
    let (position, source) = (node.position, node.source());
    let new = |kind| Node {
        kind,
        position,
        data: source.clone(),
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
    let is_box = node.marker().is_none() && !node.has_columns();
    let Data {
        names,
        new_page,
        landscape,
        space,
        ..
    } = outside(node.data.take());
    if landscape.is_some() {
        for node in nodes.iter_mut().filter(|node| !is_note(node)) {
            node.data.get_or_insert_default().landscape = landscape;
        }
    }
    let flow = |node: &mut Node| {
        if new_page || space.is_some() {
            let data = node.data.get_or_insert_default();
            data.new_page |= new_page;
            data.space = data.space.or(space);
        }
    };
    if is_box {
        let mut quote = new(Kind::Blockquote { children: nodes });
        if landscape.is_some() {
            quote.data.get_or_insert_default().landscape = landscape;
        }
        add(&mut quote, names);
        flow(&mut quote);
        return vec![quote];
    }
    if let Some(first) = nodes.iter_mut().find(|node| !is_note(node)) {
        add(first, names);
        flow(first);
    } else if !names.is_empty() {
        nodes.push(only_names(names));
    }
    nodes
}
