//! Names the headings, for links to lead to.

use std::collections::{HashMap, HashSet};

use comrak::html::Anchorizer;
use md_export_contract::{Data, Kind, Matched, Node, Replacement};

use crate::{Assets, html::is_note, limits};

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

/// Lets links lead to a heading by the name that its text gives it in the end too, as a plugin that changes headings may link
/// to those, unless something else has the name.
pub(crate) fn follow_texts(root: &mut Node, assets: &Assets) {
    let mut taken = HashSet::new();
    collect_places(root, &mut taken);
    let mut headings = vec![];
    find(root, &mut headings);
    taken.extend(headings.iter().filter_map(|node| node.id().map(Into::into)));
    let mut anchors = Anchorizer::new();
    headings_of(root, &mut |heading| {
        let name = anchors.anchorize(&text(heading, assets));
        if taken.insert(name.clone()) {
            heading.data.get_or_insert_default().names.push(name);
        }
    });
}

/// Gives headings the names that they had before a transform, if it gives them back without their `data`: to one with the same
/// text, first from the same place, or else to one from the same place. It may have moved them from one replacement to
/// another. Links to any other lead to the start of what replaces it.
pub(crate) fn keep_names(originals: &[Matched], replacements: &mut [Replacement], assets: &Assets) {
    let mut before = vec![];
    for original in originals {
        find(&original.node, &mut before);
    }
    let known: HashSet<_> = before.iter().filter_map(|heading| heading.id()).collect();
    let mut kept = HashSet::new();
    let mut nameless = vec![];
    let order: HashMap<_, _> = originals.iter().map(|it| &*it.id).zip(0..).collect();
    replacements.sort_by_key(|it| order.get(&*it.id).copied().unwrap_or(usize::MAX));
    for node in replacements.iter_mut().flat_map(|it| &mut it.nodes) {
        collect_places(node, &mut kept);
        headings_of(node, &mut |heading| {
            if let Some(id) = heading.id().filter(|id| known.contains(id)) {
                kept.insert(id.into());
            } else {
                forget(heading);
            }
        });
        list_nameless(node, &mut nameless);
    }
    before.retain(|heading| heading.id().is_some_and(|id| !kept.contains(id)));
    // Each by what it is found by, with the first last.
    let mut lost: Vec<_> = before
        .iter()
        .rev()
        .map(|heading| (text(heading, assets), start(heading), heading.id()))
        .collect();
    let texts: Vec<_> = nameless.iter().map(|node| text(node, assets)).collect();
    let mut nameless: Vec<_> = nameless.into_iter().zip(texts).collect();
    let by: [fn(&str, Start) -> Option<(String, Start)>; 3] = [
        |text, start| start.map(|_| (text.into(), start)),
        |text, _| Some((text.into(), None)),
        |_, start| start.map(|_| (String::new(), start)),
    ];
    for key in by {
        let mut same: HashMap<_, Vec<usize>> = HashMap::new();
        for (index, (text, start, id)) in lost.iter().enumerate() {
            if let Some(key) = key(text, *start).filter(|_| id.is_some()) {
                same.entry(key).or_default().push(index);
            }
        }
        let mut found = vec![];
        nameless.retain_mut(|(heading, text)| {
            let same = key(text, start(heading)).and_then(|key| same.get_mut(&key)?.pop());
            if let Some(index) = same {
                heading.data.get_or_insert_default().id = lost[index].2.map(Into::into);
                found.push(index);
            }
            same.is_none()
        });
        for index in found {
            kept.extend(lost[index].2.take().map(Into::into));
        }
    }
    let mut replaced: HashMap<_, _> = replacements
        .iter_mut()
        .map(|it| (it.id.clone(), &mut it.nodes))
        .collect();
    for original in originals {
        if !matches!(original.node.kind, Kind::Root { .. })
            && let Some(nodes) = replaced.get_mut(&original.id)
            && let Some(first) = nodes.iter_mut().find(|node| !is_note(node))
        {
            lead_to(first, &original.node, &kept);
        }
    }
}

/// Lets links to the headings in `original` that are gone lead to `node`.
fn lead_to(node: &mut Node, original: &Node, kept: &HashSet<String>) {
    let mut headings = vec![];
    find(original, &mut headings);
    let gone = headings.iter().filter_map(|heading| heading.id());
    let mut names: Vec<_> = gone
        .filter(|id| !kept.contains(*id) && id.len() <= limits::NAME)
        .map(Into::into)
        .collect();
    if !names.is_empty() {
        let own = &mut node.data.get_or_insert_default().names;
        names.append(own);
        *own = names;
    }
}

/// The line and column. Not the file, which is in the `data` that a plugin may leave out.
type Start = Option<(usize, usize)>;

fn start(heading: &Node) -> Start {
    let start = heading.position.map(|position| position.start);
    start.map(|start| (start.line, start.column))
}

fn collect_places(node: &Node, places: &mut HashSet<String>) {
    places.extend(node.names().iter().chain(node.end_names()).cloned());
    for child in node.children() {
        collect_places(child, places);
    }
}

fn find<'a>(node: &'a Node, headings: &mut Vec<&'a Node>) {
    if let Kind::Heading { .. } = node.kind {
        headings.push(node);
    }
    for child in node.children() {
        find(child, headings);
    }
}

fn headings_of(node: &mut Node, change: &mut impl FnMut(&mut Node)) {
    if let Kind::Heading { .. } = node.kind {
        return change(node);
    }
    for child in node.children_mut().into_iter().flatten() {
        headings_of(child, change);
    }
}

fn list_nameless<'a>(node: &'a mut Node, nameless: &mut Vec<&'a mut Node>) {
    if let Kind::Heading { .. } = node.kind {
        if node.id().is_none() {
            nameless.push(node);
        }
        return;
    }
    for child in node.children_mut().into_iter().flatten() {
        list_nameless(child, nameless);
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
