//! Names the headings, for links to lead to.

use std::{
    collections::{HashMap, HashSet},
    mem,
};

use comrak::html::Anchorizer;
use md_export_contract::{Data, Kind, Node};

use crate::{Assets, html::is_note};

/// Gives names as GitHub does. Once given, one belongs to its heading, whatever transforms then do to the text or put before.
#[derive(Default)]
pub(crate) struct Names {
    anchors: Anchorizer,
    given: HashSet<String>,
}

impl Names {
    /// The next free name for a heading with this text.
    pub(crate) fn next(&mut self, text: &str) -> String {
        let name = self.anchors.anchorize(text);
        self.given.insert(name.clone());
        name
    }

    /// Names the headings that have none. Of two with the same, the first keeps it, and one that a transform made up goes.
    pub(crate) fn give(&mut self, root: &mut Node, assets: &Assets) {
        let mut nameless = vec![];
        self.keep(root, &mut HashSet::new(), &mut nameless);
        for heading in nameless {
            let name = self.next(&text(heading, assets));
            heading.data.get_or_insert_default().id = Some(name);
        }
    }

    fn keep<'a>(
        &self,
        node: &'a mut Node,
        seen: &mut HashSet<String>,
        nameless: &mut Vec<&'a mut Node>,
    ) {
        let is_heading = matches!(node.kind, Kind::Heading { .. });
        let id = node.id().map(str::to_owned);
        if id.is_some_and(|id| !is_heading || !self.given.contains(&id) || !seen.insert(id)) {
            forget(node);
        }
        if is_heading {
            if node.id().is_none() {
                nameless.push(node);
            }
            return; // no block can be in it
        }
        for child in node.children_mut().into_iter().flatten() {
            self.keep(child, seen, nameless);
        }
    }
}

fn forget(node: &mut Node) {
    node.data = node.data.take().map(|data| Data { id: None, ..data });
    node.data = node.data.take().filter(|data| *data != Data::default());
}

/// Gives the headings in what replaces `original` the names that were lost, if a plugin gives one back without its `data`:
/// to the one from the same place, or else with the same text. Links to any other lead to the start of what replaces it.
pub(crate) fn keep_names(nodes: &mut [Node], original: &Node, assets: &Assets) {
    let mut before = vec![];
    find(original, &mut before);
    if before.is_empty() {
        return;
    }
    let mut kept = HashSet::new();
    let mut nameless = vec![];
    for node in &mut *nodes {
        sort(node, &mut kept, &mut nameless);
    }
    before.retain(|heading| heading.id().is_some_and(|id| !kept.contains(id)));
    let mut by_place = HashMap::new();
    let mut by_text: HashMap<_, Vec<_>> = HashMap::new();
    for heading in before.iter().rev() {
        by_place.insert(place(heading), *heading);
        by_text
            .entry(text(heading, assets))
            .or_default()
            .push(*heading);
    }
    let mut found = HashSet::new();
    nameless.retain_mut(|heading| {
        let same = by_place.remove(&place(heading));
        same.is_none_or(|same| !name_as(heading, same, &mut found))
    });
    for heading in nameless {
        let same = by_text.get_mut(&text(heading, assets));
        let Some(same) = same else { continue };
        while let Some(next) = same.pop() {
            if name_as(heading, next, &mut found) {
                break;
            }
        }
    }
    if matches!(original.kind, Kind::Root { .. }) {
        return;
    }
    let lost = before.iter().filter_map(|heading| heading.id());
    let mut lost: Vec<_> = lost
        .filter(|id| !found.contains(*id))
        .map(Into::into)
        .collect();
    if let Some(first) = nodes.iter_mut().find(|node| !is_note(node))
        && !lost.is_empty()
    {
        let names = &mut first.data.get_or_insert_default().names;
        lost.append(&mut mem::take(names));
        *names = lost;
    }
}

/// Unless another has its name already.
fn name_as(heading: &mut Node, same: &Node, found: &mut HashSet<String>) -> bool {
    let name = same.id().filter(|id| found.insert((*id).into()));
    if let Some(name) = name {
        heading.data.get_or_insert_default().id = Some(name.into());
    }
    name.is_some()
}

fn place(heading: &Node) -> (Option<(usize, usize)>, Option<String>) {
    let start = heading.position.map(|position| position.start);
    (
        start.map(|start| (start.line, start.column)),
        heading.file().map(Into::into),
    )
}

fn find<'a>(node: &'a Node, headings: &mut Vec<&'a Node>) {
    if let Kind::Heading { .. } = node.kind {
        headings.push(node);
    }
    for child in node.children() {
        find(child, headings);
    }
}

fn sort<'a>(node: &'a mut Node, named: &mut HashSet<String>, nameless: &mut Vec<&'a mut Node>) {
    if let Kind::Heading { .. } = node.kind {
        match node.id().map(Into::into) {
            Some(id) => _ = named.insert(id),
            None => nameless.push(node),
        }
        return;
    }
    for child in node.children_mut().into_iter().flatten() {
        sort(child, named, nameless);
    }
}

/// With the source of formulas, as GitHub has it. Once drawn, that is the alternative text of an image that belongs in a line.
pub(crate) fn text(node: &Node, assets: &Assets) -> String {
    let is_inline = |url: &str| {
        let asset = url.strip_prefix("asset:").and_then(|name| assets.get(name));
        asset.is_some_and(|asset| asset.inline.is_some())
    };
    match &node.kind {
        Kind::Image { url, alt, .. } if is_inline(url) => alt.clone().unwrap_or_default(),
        Kind::Text { value } | Kind::InlineCode { value } | Kind::InlineMath { value } => {
            value.clone()
        }
        _ => node
            .children()
            .iter()
            .map(|child| text(child, assets))
            .collect(),
    }
}
