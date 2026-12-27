//! Makes one document of several, after their transforms and before the renderer.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    mem,
    path::Path,
};

use comrak::html::Anchorizer;
use md_export_contract::{Kind, Node};
use percent_encoding::{percent_decode_str, utf8_percent_encode};

use crate::{
    Assets, At, Prepared, Warning,
    images::add,
    jobs::{file_name, folder_of, resolve},
    limits::Notes,
    parts::{UNSAFE, folder, is_relative},
};

/// A document that is ready to be put in another.
pub struct Part {
    pub(crate) name: String,
    /// More names for the same file.
    pub(crate) others: Vec<String>,
    pub(crate) prepared: Prepared,
}

/// Where the links to a document lead.
struct Place {
    /// The first heading.
    start: String,
    /// What each heading, and each other place that HTML names, is called in the whole, by its name in the document
    /// alone. Of two with the same name, the first counts.
    names: HashMap<String, String>,
    /// The new names of the others.
    others: HashMap<String, String>,
}

/// Gives the whole, and where each part starts among the children of its root.
pub(crate) fn combine(
    mut parts: Vec<Part>,
    warnings: &mut Vec<Warning>,
) -> (Node, Assets, Vec<usize>) {
    let mut anchors = Anchorizer::new();
    let mut used = BTreeSet::new();
    let places: Vec<_> = parts
        .iter_mut()
        .map(|part| place(part, &mut anchors, &mut used))
        .collect();
    let mut by_name = BTreeMap::new();
    for (part, place) in parts.iter().zip(&places) {
        let names = part.others.iter().chain([&part.name]);
        by_name.extend(names.map(|name| (name.clone(), place)));
    }
    let mut children = vec![];
    let mut assets = Assets::new();
    let mut notes = BTreeSet::new();
    let mut starts = vec![];
    for Part { name, prepared, .. } in parts {
        starts.push(children.len());
        let mut root = prepared.document.root;
        let mover = Mover {
            folder: folder_of(&name),
            notes: rename_notes(&root, &name, &mut notes),
            assets: move_assets(prepared.assets, &mut assets),
            name: &name,
            names: by_name.get(&name).map(|place| &place.others),
            places: &by_name,
            warnings,
        };
        if let Some(inside) = root.children_mut() {
            children.extend(mover.nodes(mem::take(inside)));
        }
    }
    let root = Node {
        kind: Kind::Root { children },
        position: None,
        data: None,
    };
    (root, assets, starts)
}

/// Names the part's headings as a renderer will, which takes the whole as one document. One that does not start with a
/// title gets it, for the list of contents.
fn place(part: &mut Part, anchors: &mut Anchorizer, used: &mut BTreeSet<String>) -> Place {
    let Prepared {
        document, assets, ..
    } = &mut part.prepared;
    let mut texts = vec![];
    headings(&document.root, assets, &mut texts);
    let mut children = document.root.children().iter();
    let mut before = vec![];
    let first = children.find(|node| {
        let is_first = !is_aside(node, assets);
        if !is_first {
            headings(node, assets, &mut before);
        }
        is_first
    });
    let is_titled = first.is_some_and(|node| {
        matches!(node.kind, Kind::Heading { depth: 1, .. }) && !text(node, assets).trim().is_empty()
    });
    let start = (!is_titled).then(|| {
        let title = document.metadata.title.clone();
        let title = title.filter(|title| !title.trim().is_empty());
        let title = title.unwrap_or_else(|| {
            let stem = Path::new(file_name(&part.name)).file_stem();
            stem.unwrap_or_default().to_string_lossy().into_owned()
        });
        let start = anchors.anchorize(&title);
        if let Some(children) = document.root.children_mut() {
            children.insert(0, heading(title));
        }
        start
    });
    let mut alone = Anchorizer::new();
    let headings: Vec<_> = texts
        .iter()
        .map(|text| (alone.anchorize(text), anchors.anchorize(text)))
        .collect();
    let start = start.unwrap_or_else(|| headings[before.len()].1.clone());
    let mut place = Place {
        start,
        names: HashMap::new(),
        others: HashMap::new(),
    };
    place.add(&document.root, &part.name, &mut headings.into_iter(), used);
    place
}

impl Place {
    /// `headings` are the names of those that are still to come, alone and in the whole.
    fn add(
        &mut self,
        node: &Node,
        part: &str,
        headings: &mut impl Iterator<Item = (String, String)>,
        used: &mut BTreeSet<String>,
    ) {
        if let Kind::Heading { .. } = node.kind
            && let Some((alone, whole)) = headings.next()
        {
            self.names.entry(alone).or_insert(whole);
        }
        for name in node.names().iter().chain(node.end_names()) {
            let new = self.others.entry(name.clone());
            let new = new.or_insert_with(|| new_name(part, name, used));
            self.names
                .entry(name.clone())
                .or_insert_with(|| new.clone());
        }
        for child in node.children() {
            self.add(child, part, headings, used);
        }
    }
}

/// No heading has a colon in its name.
fn new_name(part: &str, name: &str, used: &mut BTreeSet<String>) -> String {
    let mut new = format!("{part}:{name}");
    while !used.insert(new.clone()) {
        new.push('+');
    }
    new
}

/// Whether a title may come after it: notes, and pictures such as a logo.
fn is_aside(node: &Node, assets: &Assets) -> bool {
    match node.kind {
        Kind::FootnoteDefinition { .. } => true,
        Kind::Paragraph { .. } => text(node, assets).trim().is_empty(),
        _ => false,
    }
}

fn heading(title: String) -> Node {
    let node = |kind| Node {
        kind,
        position: None,
        data: None,
    };
    node(Kind::Heading {
        depth: 1,
        children: vec![node(Kind::Text { value: title })],
    })
}

fn headings(node: &Node, assets: &Assets, texts: &mut Vec<String>) {
    if let Kind::Heading { .. } = node.kind {
        texts.push(text(node, assets));
    }
    for child in node.children() {
        headings(child, assets, texts);
    }
}

/// With the alternative text of images that belong in a line, such as formulas, as renderers have it in link names.
fn text(node: &Node, assets: &Assets) -> String {
    let is_inline = |url: &str| {
        let asset = url.strip_prefix("asset:").and_then(|name| assets.get(name));
        asset.is_some_and(|asset| asset.inline.is_some())
    };
    match &node.kind {
        Kind::Image { url, alt, .. } if is_inline(url) => alt.clone().unwrap_or_default(),
        Kind::Text { value } | Kind::InlineCode { value } => value.clone(),
        _ => node
            .children()
            .iter()
            .map(|child| text(child, assets))
            .collect(),
    }
}

/// A new name for each footnote, as two documents may use the same.
fn rename_notes(root: &Node, part: &str, used: &mut BTreeSet<String>) -> HashMap<String, String> {
    let names = Notes::of(root).defined.into_iter();
    let renamed = names.map(|name| (name.to_owned(), new_name(part, name, used)));
    renamed.collect()
}

/// Puts a part's images with the others, those that are the same only once. Gives their new names.
fn move_assets(from: Assets, to: &mut Assets) -> HashMap<String, String> {
    let moved = from.into_iter().map(|(name, asset)| {
        let same = to.iter().find(|(_, other)| **other == asset);
        let new = same.map(|(name, _)| name.clone());
        (name, new.unwrap_or_else(|| add(to, asset)))
    });
    moved.collect()
}

/// Makes what a part holds mean the same in the whole.
struct Mover<'a> {
    name: &'a str,
    folder: &'a str,
    notes: HashMap<String, String>,
    assets: HashMap<String, String>,
    /// Those of the places in the part.
    names: Option<&'a HashMap<String, String>>,
    places: &'a BTreeMap<String, &'a Place>,
    warnings: &'a mut Vec<Warning>,
}

impl Mover<'_> {
    fn nodes(mut self, nodes: Vec<Node>) -> Vec<Node> {
        self.all(nodes)
    }

    fn all(&mut self, nodes: Vec<Node>) -> Vec<Node> {
        nodes.into_iter().flat_map(|node| self.node(node)).collect()
    }

    /// Gives only what is inside a link that leads nowhere.
    fn node(&mut self, mut node: Node) -> Vec<Node> {
        let data = node.data.get_or_insert_default();
        data.file = Some(match &data.file {
            Some(file) => format!("{}{file}", self.folder),
            None => self.name.into(),
        });
        for name in data.names.iter_mut().chain(&mut data.end_names) {
            if let Some(new) = self.names.and_then(|names| names.get(name)) {
                name.clone_from(new);
            }
        }
        let at = At::node(&node);
        match &mut node.kind {
            Kind::Link { url, children, .. } => match self.target(url) {
                Ok(target) => *url = target,
                Err(message) => {
                    self.warnings.push(Warning { at, message });
                    let inside = mem::take(children);
                    return self.all(inside);
                }
            },
            Kind::Image { url, .. } => {
                let name = url.strip_prefix("asset:");
                if let Some(name) = name.and_then(|name| self.assets.get(name)) {
                    *url = format!("asset:{name}");
                }
            }
            Kind::FootnoteDefinition { identifier, .. }
            | Kind::FootnoteReference { identifier } => {
                if let Some(name) = self.notes.get(identifier) {
                    identifier.clone_from(name);
                }
            }
            _ => {}
        }
        if let Some(children) = node.children_mut() {
            *children = self.all(mem::take(children));
        }
        vec![node]
    }

    /// The place in the whole of a heading, another place or another part, or an address that starts beside the whole.
    fn target(&self, url: &str) -> Result<String, String> {
        let is_here = url.starts_with('#');
        if !is_here && !is_relative(url) {
            return Ok(url.into());
        }
        let (path, rest) = url.split_at(url.find(['?', '#']).unwrap_or(url.len()));
        let name = if is_here {
            Some(self.name.to_owned())
        } else {
            let path = percent_decode_str(path).decode_utf8().ok();
            path.and_then(|path| resolve(self.folder, &path))
        };
        let Some(place) = name.and_then(|name| self.places.get(&name)) else {
            return Ok(format!("{}{url}", folder(self.name)));
        };
        let id = rest.split_once('#').map_or("", |(_, id)| id);
        let id = percent_decode_str(id).decode_utf8_lossy();
        let target = if id.is_empty() && !is_here {
            Some(&place.start)
        } else {
            let names = &place.names;
            names.get(&*id).or_else(|| names.get(&id.to_lowercase())) // as GitHub does
        };
        let target = target.ok_or_else(|| format!("link to a place that does not exist: {url}"))?;
        Ok(format!("#{}", utf8_percent_encode(target, UNSAFE)))
    }
}
