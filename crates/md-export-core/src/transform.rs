use std::collections::{BTreeMap, BTreeSet, HashMap};

use jiff::Timestamp;
use md_export_contract::{
    Asset, ImageFormat, Kind, Match, Matched, Node, Position, Problem, Replacement, Request,
    Response,
};
use serde_json::Value;
use tracing::Span;

use crate::{Assets, Error, Warning, images, one_line, svg};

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

    /// # Errors
    /// If the transform itself fails, rather than one of the nodes.
    fn run(&self, request: &Request) -> Result<Response, String>;
}

/// Runs one transform over the document, adding its images to `assets`.
///
/// # Errors
/// If the transform fails, breaks the contract, or reports an error that `on_error` does not allow.
pub fn apply(
    transform: &dyn Transform,
    options: &Value,
    date: Timestamp,
    on_error: OnError,
    root: &mut Node,
    assets: &mut Assets,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    let mut nodes = vec![];
    find(root, transform.matches(), &mut nodes);
    Span::current().record("nodes", nodes.len());
    if nodes.is_empty() {
        return Ok(());
    }
    let request = Request {
        date: date.to_string(),
        options: options.clone(),
        nodes,
    };
    let name = transform.name();
    let failed = |message| Error::Plugin {
        name: name.into(),
        message,
    };
    let response = ask(transform, &request)?;

    let lines: HashMap<_, _> = request
        .nodes
        .iter()
        .map(|matched| (matched.id.as_str(), line(&matched.node)))
        .collect();
    let place = |problem: &Problem| {
        let node = problem.id.as_deref().and_then(|id| lines.get(id));
        problem.line.or(node.copied())
    };
    warnings.extend(response.warnings.iter().map(|problem| Warning {
        line: place(problem),
        message: format!("{name}: {}", one_line(&problem.message)),
    }));
    report(name, on_error, &response.errors, place, warnings)?;

    let mut users = HashMap::new();
    for replacement in &response.replacements {
        let mut names = BTreeSet::new();
        replacement
            .nodes
            .iter()
            .for_each(|node| asset_names(node, &mut names));
        let line = lines.get(replacement.id.as_str());
        users.extend(names.into_iter().zip(std::iter::repeat(line.copied())));
    }
    let removed = |asset: &str| {
        warnings.push(Warning {
            line: users.get(asset).copied().flatten(),
            message: format!("{name}: an image's references to other files are left out"),
        });
    };
    let names = accept_assets(&request, response.assets, assets, removed).map_err(failed)?;
    let mut swaps = Swaps::new();
    for replacement in response.replacements {
        let (id, nodes) = prepare(replacement, &request, &names).map_err(failed)?;
        swaps.insert(id, nodes);
    }
    swap_root(root, transform.matches(), swaps);
    Ok(())
}

/// Whether the transform accepts these options, and what it warns of, without any document.
pub(crate) fn try_options(
    transform: &dyn Transform,
    options: &Value,
) -> Result<Vec<Warning>, Error> {
    let name = transform.name();
    let request = Request {
        date: Timestamp::UNIX_EPOCH.to_string(),
        options: options.clone(),
        nodes: vec![],
    };
    let response = ask(transform, &request)?;
    let warnings = response.warnings.into_iter().map(|problem| Warning {
        line: None,
        message: format!("{name}: {}", one_line(&problem.message)),
    });
    Ok(warnings.collect())
}

/// Runs the transform, and checks that it accepts its options and answers for each node.
fn ask(transform: &dyn Transform, request: &Request) -> Result<Response, Error> {
    let name = transform.name();
    let failed = |message| Error::Plugin {
        name: name.into(),
        message,
    };
    let response = transform.run(request).map_err(failed)?;
    let mut errors = response.errors.iter();
    let wrong = errors.find_map(|error| Some((error.option.as_ref()?, &error.message)));
    if let Some((option, message)) = wrong {
        return Err(Error::option(name, option, one_line(message)));
    }
    check_ids(request, &response).map_err(failed)?;
    Ok(response)
}

type Swaps = BTreeMap<String, Vec<Node>>;

fn is_match(node: &Node, matches: &[Match]) -> bool {
    matches.iter().any(|wanted| wanted.accepts(&node.kind))
}

fn id(index: usize) -> String {
    format!("n{}", index + 1)
}

fn line(node: &Node) -> usize {
    node.position.map_or(1, |position| position.start.line)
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
    place: impl Fn(&Problem) -> Option<usize>,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    if on_error == OnError::Warn {
        warnings.extend(errors.iter().map(|error| Warning {
            line: place(error),
            message: format!("{name}: left as it was: {}", one_line(&error.message)),
        }));
        return Ok(());
    }
    let [first, others @ ..] = errors else {
        return Ok(());
    };
    let others: Vec<_> = others.iter().filter_map(&place).collect();
    let others: Vec<_> = others.iter().map(ToString::to_string).collect();
    let more = if others.is_empty() {
        String::new()
    } else {
        format!("; more errors at line {}", others.join(", "))
    };
    Err(Error::Document {
        line: place(first).unwrap_or(1),
        message: format!("{name}: {}{more}", one_line(&first.message)),
    })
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
            ImageFormat::Jpeg => return Err(format!("image {key:?} is not an SVG or PNG")),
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
        finish(node, original.position, names)?;
    }
    Ok((id, nodes))
}

fn finish(
    node: &mut Node,
    position: Option<Position>,
    names: &HashMap<String, String>,
) -> Result<(), String> {
    node.position = node.position.or(position);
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
        finish(child, position, names)?;
    }
    Ok(())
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
            | Kind::FootnoteDefinition { .. }
            | Kind::Table { .. }
            | Kind::ContainerDirective { .. } => Self::Block,
            Kind::Text { .. }
            | Kind::Emphasis { .. }
            | Kind::Strong { .. }
            | Kind::Delete { .. }
            | Kind::InlineCode { .. }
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
    let inside = Some(Place::inside(&node.kind));
    let mut children = node.children().iter();
    children.try_for_each(|child| check_place(child, inside))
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
