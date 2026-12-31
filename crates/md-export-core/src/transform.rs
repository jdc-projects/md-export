use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    time::{Duration, Instant},
};

use jiff::Timestamp;
use md_export_contract::{
    Align, Asset, Data, Design, ImageFormat, Inline, Kind, Match, Matched, Node, Problem,
    Replacement, Request, Response, Syntax, Width,
};
use serde_json::Value;
use tracing::Span;

use crate::{
    Assets, At, Error, Files, Warning, boxes,
    headings::keep_names,
    html::{add, add_end, is_note, only_names, settle_all},
    images,
    limits::{self, Notes},
    one_line, pages,
    parts::Parts,
    svg,
};

/// How often a transform may ask for files in one conversion.
const MOST_ASKS: usize = 10;
/// In ems, for an image in a line of text. No page is as tall.
const LARGEST_INLINE: f64 = 1000.0;
/// In pixels, or per cent. More is a mistake.
pub(crate) const LARGEST_IMAGE: f64 = 100_000.0;
/// The most that Markdown can say.
pub(crate) const LARGEST_START: usize = 999_999_999;

/// What to do about an error a transform reports for a node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnError {
    /// Stop the conversion.
    #[default]
    Fail,
    /// Warn, and keep the node as it was.
    Warn,
}

/// Replaces some of a document's nodes, following the plugin contract.
pub trait Transform {
    fn name(&self) -> &str;
    fn matches(&self) -> &[Match];

    /// `used` is how long it has already taken in this conversion, when asked again with files it needs.
    ///
    /// # Errors
    /// If the transform itself fails, rather than one of the nodes.
    fn run(&self, request: &Request, used: Duration) -> Result<Response, String>;
}

/// What is the same for every transform in a conversion.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    /// The document's creation date.
    pub date: Timestamp,
    pub on_error: OnError,
    /// Where the files that transforms ask for come from.
    pub files: &'a dyn Files,
    /// How to read those that are Markdown.
    pub syntax: &'a [Syntax],
    /// What those have in place of `{{name}}`.
    pub variables: &'a BTreeMap<String, String>,
    pub design: Option<&'a Design>,
}

/// Runs one transform over the document, adding its images to `assets`. Gives whether there was anything for it.
///
/// # Errors
/// If the transform fails, breaks the contract, makes a document that is too deep or wide, or reports an error that
/// `on_error` does not allow.
pub fn apply(
    transform: &dyn Transform,
    options: &Value,
    context: &Context<'_>,
    root: &mut Node,
    assets: &mut Assets,
    warnings: &mut Vec<Warning>,
) -> Result<bool, Error> {
    let mut nodes = vec![];
    find(root, transform.matches(), &mut nodes);
    Span::current().record("nodes", nodes.len());
    if nodes.is_empty() {
        return Ok(false);
    }
    let mut request = Request {
        date: context.date.to_string(),
        options: options.clone(),
        nodes,
        files: BTreeMap::new(),
        design: context.design.cloned(),
    };
    let name = transform.name();
    let failed = |message| Error::Plugin {
        name: name.into(),
        message,
    };
    let mut parts = Parts::new(context, root);
    let response = ask(transform, &mut request, Some(&mut parts), warnings)?;

    let places: HashMap<_, _> = request
        .nodes
        .iter()
        .map(|matched| (matched.id.as_str(), At::node(&matched.node)))
        .collect();
    let place = |problem: &Problem| place_of(problem, &places);
    warnings.extend(response.warnings.iter().map(|problem| Warning {
        at: place(problem),
        message: format!("{name}: {}", one_line(&problem.message)),
    }));
    report(name, context.on_error, &response.errors, place, warnings)?;

    let users = asset_users(&response.replacements, &places);
    let removed = |asset: &str| {
        warnings.push(Warning {
            at: users.get(asset).cloned().unwrap_or_default(),
            message: format!("{name}: an image's references to other files are left out"),
        });
    };
    let names = accept_assets(&request, response.assets, assets, removed).map_err(failed)?;
    let mut swaps = Swaps::new();
    let mut replacements = response.replacements;
    keep_names(&request.nodes, &mut replacements, assets);
    for replacement in replacements {
        let (id, nodes) = prepare(replacement, &request, &names).map_err(failed)?;
        swaps.insert(id, nodes);
    }
    swap_root(root, transform.matches(), swaps);
    check_result(name, root)?;
    settle_all(root);
    Ok(true)
}

/// Where the problem says it is, or else the node it is about.
fn place_of(problem: &Problem, nodes: &HashMap<&str, At>) -> At {
    let node = problem.id.as_deref().and_then(|id| nodes.get(id));
    let node = node.cloned().unwrap_or_default();
    if problem.file.is_some() {
        return At {
            file: problem.file.clone(),
            line: problem.line,
        };
    }
    At {
        line: problem.line.or(node.line),
        ..node
    }
}

/// Checks what only shows once the replacements are in the document.
fn check_result(name: &str, root: &Node) -> Result<(), Error> {
    limits::check(root, limits::TRANSFORMED_DEPTH).map_err(|(at, message)| Error::Document {
        at,
        message: format!("{name}: {message}"),
    })?;
    let failed = |message| Error::Plugin {
        name: name.into(),
        message,
    };
    boxes::check_nesting(root).map_err(failed)?;
    match Notes::of(root).missing() {
        Some(note) => Err(failed(format!(
            "left a reference to the footnote {note:?}, but not the footnote"
        ))),
        None => Ok(()),
    }
}

/// Whether the transform accepts these options, and what it warns of, without any document.
pub(crate) fn try_options(
    transform: &dyn Transform,
    options: &Value,
    design: Option<&Design>,
) -> Result<Vec<Warning>, Error> {
    let name = transform.name();
    let mut request = Request {
        date: Timestamp::UNIX_EPOCH.to_string(),
        options: options.clone(),
        nodes: vec![],
        files: BTreeMap::new(),
        design: design.cloned(),
    };
    let response = ask(transform, &mut request, None, &mut vec![])?;
    let warnings = response.warnings.into_iter().map(|problem| Warning {
        at: At::default(),
        message: format!("{name}: {}", one_line(&problem.message)),
    });
    Ok(warnings.collect())
}

/// Runs the transform, again with each file it asks for, and checks that it accepts its options and answers for each
/// node. Without `parts` it can have none.
fn ask(
    transform: &dyn Transform,
    request: &mut Request,
    mut parts: Option<&mut Parts<'_>>,
    warnings: &mut Vec<Warning>,
) -> Result<Response, Error> {
    let name = transform.name();
    let failed = |message: String| Error::Plugin {
        name: name.into(),
        message,
    };
    let start = Instant::now();
    for _ in 0..=MOST_ASKS {
        let response = transform.run(request, start.elapsed()).map_err(failed)?;
        let mut errors = response.errors.iter();
        let wrong = errors.find_map(|error| Some((error.option.as_ref()?, &error.message)));
        if let Some((option, message)) = wrong {
            return Err(Error::option(name, option, one_line(message)));
        }
        if response.needs.is_empty() {
            check_ids(request, &response).map_err(failed)?;
            return Ok(response);
        }
        let Response {
            contract, needs, ..
        } = &response;
        let only_needs = Response {
            contract: *contract,
            needs: needs.clone(),
            ..Response::default()
        };
        if response != only_needs {
            return Err(failed("asked for files and answered at once".into()));
        }
        let Some(parts) = &mut parts else {
            return Err(failed(
                "asked for files without being sent any nodes".into(),
            ));
        };
        for need in response.needs {
            parts.add(need, &mut request.files, warnings);
        }
    }
    Err(failed(format!(
        "asked for files more than {MOST_ASKS} times"
    )))
}

type Swaps = BTreeMap<String, Vec<Node>>;

fn is_match(node: &Node, matches: &[Match]) -> bool {
    matches.iter().any(|wanted| wanted.accepts(&node.kind)) && !pages::is_mark(node)
}

fn id(index: usize) -> String {
    format!("n{}", index + 1)
}

/// Only the outermost of nested matches, in document order.
fn find(node: &Node, matches: &[Match], found: &mut Vec<Matched>) {
    if is_match(node, matches) {
        found.push(Matched {
            id: id(found.len()),
            node: node.clone(),
        });
        return;
    }
    for child in node.children() {
        find(child, matches, found);
    }
}

fn check_ids(request: &Request, response: &Response) -> Result<(), String> {
    let mut waiting: BTreeSet<_> = request.nodes.iter().map(|node| node.id.as_str()).collect();
    let known = waiting.clone();
    let replaced = response.replacements.iter().map(|answer| Some(&answer.id));
    let failed = response.errors.iter().map(|error| error.id.as_ref());
    for id in replaced.chain(failed) {
        let id = id.ok_or("reported an error without an ID")?;
        if !waiting.remove(id.as_str()) {
            let problem = if known.contains(id.as_str()) {
                "more than once"
            } else {
                "which it was not sent"
            };
            return Err(format!("answered {id:?} {problem}"));
        }
    }
    match waiting.first() {
        Some(id) => Err(format!("did not answer {id:?}")),
        None => Ok(()),
    }
}

/// Stops at the first error, saying where the others are, or turns them all into warnings.
fn report(
    name: &str,
    on_error: OnError,
    errors: &[Problem],
    place: impl Fn(&Problem) -> At,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    if on_error == OnError::Warn {
        warnings.extend(errors.iter().map(|error| Warning {
            at: place(error),
            message: format!("{name}: left as it was: {}", one_line(&error.message)),
        }));
        return Ok(());
    }
    let [first, others @ ..] = errors else {
        return Ok(());
    };
    let others: Vec<_> = others
        .iter()
        .map(|error| place(error).to_string())
        .collect();
    let more = if others.is_empty() {
        String::new()
    } else {
        format!("; more errors at {}", others.join(", "))
    };
    Err(Error::Document {
        at: place(first),
        message: format!("{name}: {}{more}", one_line(&first.message)),
    })
}

/// Where the original of each node that shows an asset was.
fn asset_users(replacements: &[Replacement], nodes: &HashMap<&str, At>) -> HashMap<String, At> {
    let mut users = HashMap::new();
    for replacement in replacements {
        let mut names = BTreeSet::new();
        for node in &replacement.nodes {
            asset_names(node, &mut names);
        }
        let place = nodes.get(replacement.id.as_str()).cloned();
        let place = place.unwrap_or_default();
        users.extend(names.into_iter().map(|name| (name.into(), place.clone())));
    }
    users
}

/// Every name of an asset in these nodes.
fn asset_names<'a>(node: &'a Node, names: &mut BTreeSet<&'a str>) {
    if let Kind::Image { url, .. } = &node.kind {
        names.extend(url.strip_prefix("asset:"));
    }
    for child in node.children() {
        asset_names(child, names);
    }
}

/// Adds the response's assets, and gives the new name of each one its nodes may use.
/// Calls `removed` for each that referred to other files.
fn accept_assets(
    request: &Request,
    response: BTreeMap<String, Asset>,
    assets: &mut Assets,
    mut removed: impl FnMut(&str),
) -> Result<HashMap<String, String>, String> {
    let mut received = BTreeSet::new();
    for matched in &request.nodes {
        asset_names(&matched.node, &mut received);
    }
    let mut names: HashMap<_, _> = received
        .iter()
        .map(|name| ((*name).to_owned(), (*name).to_owned()))
        .collect();
    for (key, mut asset) in response {
        if received.contains(key.as_str()) {
            return Err(format!("redefined the image {key:?}"));
        }
        let can_be = matches!(asset.format, ImageFormat::Svg | ImageFormat::Png);
        if can_be && images::format_of(&asset.data) != Some(asset.format) {
            return Err(format!("image {key:?} is not of the type it gives"));
        }
        let is_usual = |size: Inline| {
            size.height > 0.0 && size.height <= LARGEST_INLINE && size.depth.abs() <= LARGEST_INLINE
        };
        if !asset.inline.is_none_or(is_usual) {
            return Err(format!("image {key:?} has an unusable `inline` size"));
        }
        match asset.format {
            ImageFormat::Svg => {
                let cleaned =
                    svg::clean(&asset.data).map_err(|cause| format!("image {key:?}: {cause}"))?;
                if cleaned.removed > 0 {
                    removed(&key);
                }
                asset.data = cleaned.data;
            }
            ImageFormat::Png => {}
            _ => return Err(format!("image {key:?} is not an SVG or PNG")),
        }
        names.insert(key, images::add(assets, asset));
    }
    Ok(names)
}

/// Checks a replacement, names its images as the core does, and gives its nodes a position.
fn prepare(
    replacement: Replacement,
    request: &Request,
    names: &HashMap<String, String>,
) -> Result<(String, Vec<Node>), String> {
    let Replacement { id, mut nodes } = replacement;
    let original = request.nodes.iter().find(|matched| matched.id == id);
    let original = &original.ok_or("answered an unknown ID")?.node;
    let place = Place::of(&original.kind);
    if place == Some(Place::Root) && nodes.len() != 1 {
        return Err("did not replace the document with exactly one".into());
    }
    for node in &mut nodes {
        check_place(node, place)?;
        finish(node, original, names)?;
        if let Some(align) = original.align() {
            place_at(node, align);
        }
    }
    if place != Some(Place::Root) {
        keep_places(&mut nodes, original);
    }
    Ok((id, nodes))
}

/// Links still lead to what replaces a node, also if the plugin does not know of places. They lead to its start, or its end
/// for those after code, unless it says where the places in the original now are.
fn keep_places(nodes: &mut Vec<Node>, original: &Node) {
    let mut kept = Names::default();
    for node in &*nodes {
        kept.add(node);
    }
    let kept: HashSet<_> = kept.starts.into_iter().chain(kept.ends).collect();
    let mut names = Names::default();
    names.add(original);
    names.starts.retain(|name| !kept.contains(name));
    names.ends.retain(|name| !kept.contains(name));
    if names.starts.is_empty() && names.ends.is_empty() {
        return;
    }
    if let Some(first) = nodes.iter_mut().find(|node| !is_note(node)) {
        add(first, names.starts);
    } else {
        nodes.push(only_names(names.starts));
    }
    if let Some(last) = nodes.iter_mut().rfind(|node| !is_note(node)) {
        add_end(last, names.ends);
    }
}

/// Those in a node and all that is in it.
#[derive(Default)]
struct Names {
    starts: Vec<String>,
    ends: Vec<String>,
}

impl Names {
    fn add(&mut self, node: &Node) {
        self.starts.extend_from_slice(node.names());
        self.ends.extend_from_slice(node.end_names());
        node.children().iter().for_each(|child| self.add(child));
    }
}

/// Adds what the original node had and this one lacks, and what mdast lets a plugin leave out.
fn finish(node: &mut Node, original: &Node, names: &HashMap<String, String>) -> Result<(), String> {
    // Together, as a line means nothing in another file.
    if node.position.is_none() {
        node.position = original.position;
        let mut data = node.data.take().unwrap_or_default();
        data.file = original.file().map(Into::into);
        keep_look(&node.kind, &mut data, original);
        node.data = Some(data).filter(|data| *data != Data::default());
    }
    if let Kind::List {
        ordered: true,
        start,
        ..
    } = &mut node.kind
    {
        start.get_or_insert(1);
    }
    if let Kind::Table { align, children } = &mut node.kind {
        fill_rows(align, children);
    }
    if let Kind::Image { url, .. } = &mut node.kind
        && let Some(name) = url.strip_prefix("asset:")
    {
        let known = names.get(name);
        *url = format!(
            "asset:{}",
            known.ok_or(format!("lacks the image {name:?}"))?
        );
    }
    for child in node.children_mut().into_iter().flatten() {
        finish(child, original, names)?;
    }
    Ok(())
}

/// What is around a node in Markdown, such as bold, stays when a plugin that does not know of it replaces the node. So does this.
fn keep_look(kind: &Kind, data: &mut Data, original: &Node) {
    if let (Kind::Text { .. } | Kind::InlineCode { .. }, Some(before)) = (kind, &original.data) {
        if data.style.is_empty() {
            data.style.clone_from(&before.style);
        }
        if data.look.is_none() {
            data.look.clone_from(&before.look);
        }
    }
}

/// Puts what replaces a node where that was, but not lists, as in HTML.
fn place_at(node: &mut Node, align: Align) {
    match &mut node.kind {
        Kind::Table { align: columns, .. } => {
            for column in columns {
                column.get_or_insert(align);
            }
            node.data.get_or_insert_default().align.get_or_insert(align);
        }
        Kind::Paragraph { .. } | Kind::Heading { .. } | Kind::Code { .. } | Kind::Math { .. } => {
            node.data.get_or_insert_default().align.get_or_insert(align);
        }
        Kind::Blockquote { children } | Kind::ContainerDirective { children, .. } => {
            // A label stays beside the marker of its box.
            for child in children.iter_mut().filter(|child| !child.is_label()) {
                place_at(child, align);
            }
        }
        _ => {}
    }
}

/// Gives every row as many cells as the longest.
pub(crate) fn fill_rows(align: &mut Vec<Option<Align>>, rows: &mut [Node]) {
    let width = rows.iter().map(|row| row.children().len()).max();
    let width = width.unwrap_or_default();
    align.resize(width, None);
    for cells in rows.iter_mut().filter_map(Node::children_mut) {
        cells.resize_with(width, || Node {
            kind: Kind::TableCell { children: vec![] },
            position: None,
            data: None,
        });
    }
}

/// What may stand where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Root,
    Block,
    Inline,
    ListItem,
    TableRow,
    TableCell,
}

impl Place {
    /// `None` for what no document holds after parsing.
    fn of(kind: &Kind) -> Option<Self> {
        Some(match kind {
            Kind::Root { .. } => Self::Root,
            Kind::ListItem { .. } => Self::ListItem,
            Kind::TableRow { .. } => Self::TableRow,
            Kind::TableCell { .. } => Self::TableCell,
            Kind::Html { .. } => return None,
            Kind::Paragraph { .. }
            | Kind::Heading { .. }
            | Kind::ThematicBreak
            | Kind::Blockquote { .. }
            | Kind::List { .. }
            | Kind::Code { .. }
            | Kind::Math { .. }
            | Kind::FootnoteDefinition { .. }
            | Kind::Table { .. }
            | Kind::ContainerDirective { .. } => Self::Block,
            Kind::Text { .. }
            | Kind::Emphasis { .. }
            | Kind::Strong { .. }
            | Kind::Delete { .. }
            | Kind::InlineCode { .. }
            | Kind::InlineMath { .. }
            | Kind::Break
            | Kind::Link { .. }
            | Kind::Image { .. }
            | Kind::FootnoteReference { .. } => Self::Inline,
        })
    }

    /// What the children of `kind` must be.
    fn inside(kind: &Kind) -> Self {
        match kind {
            Kind::Root { .. }
            | Kind::Blockquote { .. }
            | Kind::ListItem { .. }
            | Kind::FootnoteDefinition { .. }
            | Kind::ContainerDirective { .. } => Self::Block,
            Kind::List { .. } => Self::ListItem,
            Kind::Table { .. } => Self::TableRow,
            Kind::TableRow { .. } => Self::TableCell,
            _ => Self::Inline,
        }
    }
}

fn check_place(node: &Node, place: Option<Place>) -> Result<(), String> {
    if place.is_none() || Place::of(&node.kind) != place {
        let kind = node.kind.name();
        return Err(format!("put a node of type {kind:?} where it cannot be"));
    }
    if !node.data.as_ref().is_none_or(has_usual_size) {
        return Err("gave an image an unusable size".into());
    }
    let is_usable = |name: &String| (1..=limits::NAME).contains(&name.len());
    if !node.names().iter().chain(node.end_names()).all(is_usable) {
        return Err("gave a place an unusable name".into());
    }
    boxes::check(node)?;
    match &node.kind {
        Kind::Heading { depth, .. } if !(1..=6).contains(depth) => {
            return Err(format!("made a heading of depth {depth}, not 1 to 6"));
        }
        Kind::List {
            start: Some(start), ..
        } if *start > LARGEST_START => {
            return Err(format!(
                "made a list that starts at {start}, above {LARGEST_START}"
            ));
        }
        Kind::Table { children, .. } | Kind::TableRow { children } if children.is_empty() => {
            let kind = node.kind.name();
            return Err(format!("made a node of type {kind:?} with nothing in it"));
        }
        _ => {}
    }
    let inside = Some(Place::inside(&node.kind));
    let mut children = node.children().iter();
    children.try_for_each(|child| check_place(child, inside))
}

fn has_usual_size(data: &Data) -> bool {
    let width = data.width.map(|width| match width {
        Width::Pixels(size) | Width::Percent { percent: size } => size,
    });
    let mut sizes = width.into_iter().chain(data.height);
    sizes.all(|size| size > 0.0 && size <= LARGEST_IMAGE)
}

fn swap_root(root: &mut Node, matches: &[Match], mut swaps: Swaps) {
    if is_match(root, matches) {
        if let Some(node) = swaps.remove(&id(0)).and_then(|mut nodes| nodes.pop()) {
            *root = node;
        }
        return;
    }
    swap(root, matches, &mut swaps, &mut 0);
}

/// Visits in the order of `find`, so that the IDs agree. Nodes without a swap stay.
fn swap(parent: &mut Node, matches: &[Match], swaps: &mut Swaps, seen: &mut usize) {
    let Some(children) = parent.children_mut() else {
        return;
    };
    for mut child in std::mem::take(children) {
        if is_match(&child, matches) {
            let swapped = swaps.remove(&id(*seen));
            *seen += 1;
            children.extend(swapped.unwrap_or_else(|| vec![child]));
        } else {
            swap(&mut child, matches, swaps, seen);
            children.push(child);
        }
    }
}
