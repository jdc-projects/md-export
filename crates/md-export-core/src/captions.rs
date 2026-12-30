//! Finds the captions of pictures, code and tables, and puts each where it belongs, so that renderers only have to draw them.

use std::mem;

use md_export_contract::{
    Align, Attributes, Data, Design, FIGURE, HeadingAlign, Kind, Manifest, Node, Part, Position,
};

use crate::{At, Warning, boxes::without_part, html::settle_all};

/// What a paragraph starts with that is the caption of what is before it.
const MARK: &str = ": ";

/// Puts what has a caption in a box with it: a picture with a title that is alone in its paragraph, and a picture, code or table
/// before a paragraph that starts with the mark in the `source`, which has the lines of a document. HTML has its own, which are
/// there already.
pub(crate) fn find(node: &mut Node, source: &[&str], warnings: &mut Vec<Warning>) {
    let has_caption = is_figure(node);
    let is_around_blocks = holds_blocks(&node.kind);
    let Some(children) = node.children_mut() else {
        return;
    };
    let mut found: Vec<Node> = vec![];
    let mut is_from_line = false;
    for mut child in mem::take(children) {
        find(&mut child, source, warnings);
        if !is_around_blocks {
            found.push(child);
            continue;
        }
        let is_below = !is_from_line && found.last().is_some_and(can_have_caption);
        if is_below && take_mark(&mut child, source) {
            let mut inside = vec![found.pop().expect("it was just there")];
            if is_figure(&inside[0]) {
                inside = take_caption(inside.remove(0), warnings);
            }
            found.extend(figure(inside, Some(child)));
            is_from_line = true;
            continue;
        }
        is_from_line = false;
        let title = title_of(&mut child).and_then(Option::take);
        match title.filter(|title| !title.trim().is_empty()) {
            Some(title) if has_caption => {
                warnings.push(left_out(&child, &title));
                found.push(child);
            }
            Some(title) => {
                let caption = paragraph(title, &child);
                found.extend(figure(vec![child], Some(caption)));
            }
            None => found.push(child),
        }
    }
    *children = found;
}

fn holds_blocks(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::Root { .. }
            | Kind::Blockquote { .. }
            | Kind::ListItem { .. }
            | Kind::FootnoteDefinition { .. }
            | Kind::ContainerDirective { .. }
    )
}

/// A box with nothing of its own to draw, with `inside` and its caption. Without either, only the other.
pub(crate) fn figure(mut inside: Vec<Node>, caption: Option<Node>) -> Vec<Node> {
    let Some(mut caption) = caption else {
        return inside;
    };
    let Some(first) = inside.first() else {
        return vec![caption];
    };
    let position = first.position.zip(caption.position);
    let position = position.map(|(first, last)| Position {
        start: first.start,
        end: last.end,
    });
    let file = first.file().map(Into::into);
    caption.data.get_or_insert_default().caption = true;
    inside.push(caption);
    vec![Node {
        kind: Kind::ContainerDirective {
            name: FIGURE.into(),
            attributes: Attributes::default(),
            children: inside,
        },
        position,
        data: file.map(|file| Data {
            file: Some(file),
            ..Data::default()
        }),
    }]
}

fn is_figure(node: &Node) -> bool {
    matches!(node.kind, Kind::ContainerDirective { .. })
        && node.children().iter().any(Node::is_caption)
}

fn can_have_caption(node: &Node) -> bool {
    match &node.kind {
        Kind::Code { .. } | Kind::Table { .. } => true,
        Kind::Paragraph { .. } => is_picture(node),
        _ => is_figure(node),
    }
}

/// Whether it holds one picture and nothing else.
fn is_picture(node: &Node) -> bool {
    match (&node.kind, node.children()) {
        (Kind::Image { .. }, _) => true,
        (Kind::Paragraph { .. } | Kind::Link { .. }, [only]) => is_picture(only),
        _ => false,
    }
}

/// The title of the picture that a paragraph holds, if that is all.
fn title_of(node: &mut Node) -> Option<&mut Option<String>> {
    if !matches!(node.kind, Kind::Paragraph { .. }) || !is_picture(node) {
        return None;
    }
    let mut inside = node;
    while !matches!(inside.kind, Kind::Image { .. }) {
        inside = inside.children_mut()?.first_mut()?;
    }
    match &mut inside.kind {
        Kind::Image { title, .. } => Some(title),
        _ => None,
    }
}

/// Whether it is a caption by its mark, which it then no longer has.
fn take_mark(node: &mut Node, source: &[&str]) -> bool {
    let Kind::Paragraph { children } = &mut node.kind else {
        return false;
    };
    let is_only = children.len() == 1;
    // A backslash before it, for one, says that it is text.
    let start = children.first().and_then(|first| first.position);
    let is_written = start.is_some_and(|Position { start, .. }| {
        let line = source.get(start.line.wrapping_sub(1));
        let at = |column: usize| line?.chars().nth(column.checked_sub(1)?);
        at(start.column) == Some(':') && at(start.column - 1) != Some('\\')
    });
    if !is_written {
        return false;
    }
    let Some(Kind::Text { value }) = children.first_mut().map(|first| &mut first.kind) else {
        return false;
    };
    let Some(rest) = value.strip_prefix(MARK).map(str::trim_start) else {
        return false;
    };
    if rest.is_empty() && is_only {
        return false;
    }
    *value = rest.into();
    true
}

/// What is in a box without its caption, which another takes the place of.
fn take_caption(mut node: Node, warnings: &mut Vec<Warning>) -> Vec<Node> {
    let children = node.children_mut().map_or_default(mem::take);
    let (captions, others): (Vec<_>, Vec<_>) = children.into_iter().partition(Node::is_caption);
    warnings.extend(captions.iter().map(|it| left_out(it, &text_of(it))));
    others
}

fn left_out(node: &Node, text: &str) -> Warning {
    Warning {
        at: At::node(node),
        message: format!("title or caption is left out, as there is another for the same: {text}"),
    }
}

fn text_of(node: &Node) -> String {
    match &node.kind {
        Kind::Text { value } | Kind::InlineCode { value } => value.clone(),
        _ => node.children().iter().map(text_of).collect(),
    }
}

fn paragraph(value: String, picture: &Node) -> Node {
    let new = |kind| Node {
        kind,
        position: picture.position,
        data: picture.file().map(|file| Data {
            file: Some(file.into()),
            ..Data::default()
        }),
    };
    new(Kind::Paragraph {
        children: vec![new(Kind::Text { value })],
    })
}

/// Leaves only captions that something is in one box with, and one for each: above a table, and below all else. Only after the
/// last transform, as one may make anything of what has a caption.
pub(crate) fn settle(node: &mut Node, design: Option<&Design>) {
    for child in node.children_mut().into_iter().flatten() {
        settle(child, design);
    }
    let can_hold = node.look().is_none()
        && !node.has_columns()
        && node.marker().is_none_or(str::is_empty)
        && matches!(&node.kind, Kind::ContainerDirective { attributes, .. } if attributes.title.is_none());
    let Some(children) = node.children_mut() else {
        return;
    };
    // Also around a caption that nothing is left of but itself.
    let is_figure = can_hold && children.iter().any(Node::is_caption);
    let can_hold = can_hold && children.iter().any(|child| !child.is_caption());
    let mut caption = None;
    let mut others = vec![];
    for mut child in mem::take(children) {
        let is_caption = child.is_caption() && matches!(child.kind, Kind::Paragraph { .. });
        if is_caption && can_hold && caption.is_none() {
            caption = Some(child);
            continue;
        }
        if let Some(data) = &mut child.data {
            data.caption = false;
        }
        others.push(child);
    }
    let Some(mut caption) = caption else {
        *children = others;
        if is_figure {
            node.data.get_or_insert_default().marker = Some(String::new());
        }
        return;
    };
    align(&mut others, &mut caption, design);
    let is_table = matches!(others[0].kind, Kind::Table { .. });
    others.insert(if is_table { 0 } else { others.len() }, caption);
    *children = others;
    node.data.get_or_insert_default().marker = Some(String::new());
}

/// A caption is on the side of what it belongs to.
fn align(others: &mut [Node], caption: &mut Node, design: Option<&Design>) {
    let is_table = matches!(others[0].kind, Kind::Table { .. });
    let of_design = design.and_then(|design| {
        let of_tables = design.tables.as_ref().and_then(|tables| tables.align);
        let own = design.captions.as_ref().and_then(|captions| captions.align);
        if is_table { of_tables } else { own }
    });
    let of_design = of_design.filter(|align| *align == HeadingAlign::Center);
    let Some(side) = others[0].align().or(of_design.map(|_| Align::Center)) else {
        return;
    };
    let pictures = others.iter_mut().filter(|node| is_picture(node));
    for node in pictures.chain([caption]) {
        node.data.get_or_insert_default().align.get_or_insert(side);
    }
}

/// Makes ordinary paragraphs of captions for a renderer that does not draw them.
pub(crate) fn simplify(root: &mut Node, manifest: &Manifest) {
    if !manifest.is_drawing(Part::Captions) {
        without_figures(root);
        settle_all(root);
    }
}

fn without_figures(node: &mut Node) {
    let Some(children) = node.children_mut() else {
        return;
    };
    for mut child in mem::take(children) {
        without_figures(&mut child);
        if !is_figure(&child) {
            children.push(child);
            continue;
        }
        let mut inside = without_part(child);
        for data in inside.iter_mut().filter_map(|node| node.data.as_mut()) {
            data.caption = false;
        }
        children.append(&mut inside);
    }
}
