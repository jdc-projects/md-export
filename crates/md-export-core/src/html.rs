//! Reads the HTML in a document as GitHub does: what the Markdown makes and the HTML around it go through one parser,
//! which ends and moves elements by the rules that browsers follow.

mod details;
mod feed;
mod lines;
mod names;
mod places;
mod read;
mod table;
mod tidy;
mod tree;

use md_export_contract::{Kind, Node};

use crate::{Error, Warning};

pub(crate) use places::{add, add_end, is_note, only_names, settle_all};

use feed::Feeder;
use read::Reader;
use tree::settle;

/// Turns the `html` nodes, and what is between them, into the nodes that Markdown makes.
///
/// # Errors
/// If its elements are nested too deeply, or a table is too large.
pub(crate) fn read(root: &mut Node, warnings: &mut Vec<Warning>) -> Result<(), Error> {
    if !has_html(root) {
        return Ok(());
    }
    let Some(children) = root.children_mut() else {
        return Ok(());
    };
    let known = warnings.len();
    let mut notes = vec![];
    let mut blocks = read_part(std::mem::take(children), &mut notes, warnings)?;
    // A note is drawn where the text refers to it, whatever is around its definition.
    let mut next = 0;
    while next < notes.len() {
        let mut note = notes[next].clone();
        if let Some(children) = note.children_mut() {
            *children = read_part(std::mem::take(children), &mut notes, warnings)?;
        }
        blocks.push(note);
        next += 1;
    }
    *children = blocks;
    warnings[known..].sort_by_key(|warning| warning.at.line);
    Ok(())
}

fn has_html(node: &Node) -> bool {
    matches!(node.kind, Kind::Html { .. }) || node.children().iter().any(has_html)
}

fn read_part(
    nodes: Vec<Node>,
    definitions: &mut Vec<Node>,
    warnings: &mut Vec<Warning>,
) -> Result<Vec<Node>, Error> {
    let mut feeder = Feeder::new(warnings);
    for node in nodes {
        feeder.add(node)?;
    }
    let mut part = feeder.finish();
    settle(&mut part.elements, 0, 0)?;
    definitions.extend(part.notes);
    Reader::new(&part.elements, &part.sources, warnings).read()
}
