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
    collect_ids(root, &mut taken);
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
    name_again(nameless, &before, &mut kept, assets);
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

/// What a heading is found by.
type Key = (String, Start);

/// Gives the nameless the names of those in `lost` that they are, and adds those names to `kept`.
fn name_again(
    nameless: Vec<&mut Node>,
    lost: &[&Node],
    kept: &mut HashSet<String>,
    assets: &Assets,
) {
    let key = |heading: &Node| (text(heading, assets), start(heading));
    // The first is last, to be taken first.
    let mut lost: Vec<(Key, &str)> = lost
        .iter()
        .rev()
        .filter_map(|heading| Some((key(heading), heading.id()?)))
        .collect();
    let mut nameless: Vec<(Key, &mut Node)> = nameless
        .into_iter()
        .map(|heading| (key(heading), heading))
        .collect();
    let ways: [fn(&Key) -> Option<Key>; 3] = [
        |(text, start)| start.map(|_| (text.clone(), *start)),
        |(text, _)| Some((text.clone(), None)),
        |(_, start)| start.map(|_| (String::new(), *start)),
    ];
    for way in ways {
        let mut same: HashMap<_, Vec<&str>> = HashMap::new();
        for (key, id) in &lost {
            if let Some(key) = way(key) {
                same.entry(key).or_default().push(id);
            }
        }
        nameless.retain_mut(|(key, heading)| {
            let id = way(key).and_then(|key| same.get_mut(&key)?.pop());
            if let Some(id) = id {
                heading.data.get_or_insert_default().id = Some(id.into());
                kept.insert(id.into());
            }
            id.is_none()
        });
        lost.retain(|(_, id)| !kept.contains(*id));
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

/// The names of all places, those of headings too.
pub(crate) fn collect_ids(root: &Node, ids: &mut HashSet<String>) {
    collect_places(root, ids);
    let mut headings = vec![];
    find(root, &mut headings);
    ids.extend(headings.iter().filter_map(|node| node.id().map(Into::into)));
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

/// Whether the image belongs in a line of text, as a formula does.
pub(crate) fn is_inline(url: &str, assets: &Assets) -> bool {
    let asset = url.strip_prefix("asset:").and_then(|name| assets.get(name));
    asset.is_some_and(|asset| asset.inline.is_some())
}

/// With the source of formulas, as GitHub has it. Once drawn, that is the alternative text of an image that belongs in a line.
pub(crate) fn text(node: &Node, assets: &Assets) -> String {
    match &node.kind {
        Kind::Image { url, alt, .. } if is_inline(url, assets) => alt.clone().unwrap_or_default(),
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
