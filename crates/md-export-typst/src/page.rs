//! Draws a document as a PDF or an image, with Typst.

use std::{
    collections::{BTreeMap, HashMap},
    io::Cursor,
    mem,
};

use ::image::ImageReader;
use jiff::{Timestamp, tz::TimeZone};
use md_export_contract::{Asset, Drawn, ImageFormat, Kind, Node, Problem, RenderRequest};
use md_export_render::{
    collect_text, inline_images, is_right_to_left, problem, problem_at, title_of,
};
use md_export_text::fonts::{Choice, EMOJI, Fonts, MONO};
use serde::Deserialize;
use serde_json::{Value, json};
use typst::{
    comemo::Track,
    diag::SourceDiagnostic,
    foundations::{Datetime, Label, Smart},
    introspection::Introspector,
    model::LateLinkResolver,
    utils::PicoStr,
};
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;

use crate::{
    code::Colours,
    fonts::{DEFAULT_FONT, choose_fonts, has_character, is_only_named, other_fonts},
    image,
    links::Links,
    marks,
    notes::take_notes,
    options::{Options, band, texts_of},
    sources::Sources,
    word,
    words::{LONG_WORD, has_sizes, place_keys, place_text, placed},
};

pub(crate) type Assets = BTreeMap<String, Asset>;

/// Draws the document as a PDF or an image.
pub(crate) fn render(
    request: &mut RenderRequest,
    warnings: &mut Vec<Problem>,
) -> Result<Drawn, Problem> {
    let date = request.date.parse().map_err(|_| problem("bad date"))?;
    let options = options_of(request)?;
    let image = match request.format.as_str() {
        "docx" => return word::prepare(request, &options, warnings).map(Drawn::File),
        "png" => {
            let is_separate = image::is_separate(&options.pages)?;
            Some((image::scale(options.scale.as_ref())?, is_separate))
        }
        _ => None,
    };
    let mut view = options.view(image.is_some_and(|(_, is_separate)| !is_separate), request)?;
    let texts = all_texts(request);
    let choice = choose_fonts(
        &options.font,
        &other_fonts(request.design.as_ref()),
        &texts,
        request,
        warnings,
    )?;
    view["fallbacks"] = json!(choice.fallbacks);

    let inline = inline_images(request);
    let Tree {
        mut root,
        mut notes,
        leads,
        names,
    } = Tree::of(request, warnings);
    let colours = Colours::of(request, view["dark_code"] == true, &choice.whole);
    for view in notes.values_mut().chain([&mut root]) {
        place(view, request, &choice);
        colours.place(view);
    }
    let input = json!({
        "has_sizes": has_sizes(&root) || notes.values().any(has_sizes),
        "root": root,
        "notes": notes,
        "leads": leads,
        "title": request.metadata.title,
        "file_title": title_of(request, &inline),
        "drawn_title": request.metadata.title.as_deref().map(|title| placed(title, LONG_WORD, &choice.whole)),
        "authors": request.metadata.authors,
        "lang": request.metadata.lang,
        "is_reversed": request.metadata.lang.as_deref().is_some_and(is_right_to_left),
        "options": view,
        "design": request.design.clone().unwrap_or_default(),
        "header": request.header.as_ref().map(|header| band(header, &choice.whole)),
        "footer": request.footer.as_ref().map(|footer| band(footer, &choice.whole)),
        "inline": inline,
        "sides": sides(&request.assets),
    });
    let document = compile(
        &Sources::new(input, mem::take(&mut request.assets), choice.fonts),
        warnings,
    )?;
    match image {
        Some((scale, is_separate)) => image::draw(&document, scale, is_separate),
        None => pdf(&marks::once(document), &names, date, warnings).map(Drawn::File),
    }
}

fn place(view: &mut Value, request: &RenderRequest, choice: &Choice) {
    place_text(view, &choice.whole);
    place_keys(view, &|character| {
        key_font(request, choice.fonts, character)
    });
}

/// Which font draws it in a key, by its place among those to try.
fn key_font(request: &RenderRequest, fonts: &Fonts, character: char) -> usize {
    let design = request.design.as_ref();
    let own = design.and_then(|design| design.code_font.as_deref());
    let mut all = [own.unwrap_or(MONO), EMOJI].into_iter();
    all.position(|font| has_character(fonts, font, character))
        .unwrap_or(usize::MAX)
}

/// All that it says, for choosing fonts.
fn all_texts(request: &RenderRequest) -> Vec<&str> {
    let mut texts = vec![];
    collect_text(&request.document, &HashMap::new(), &mut texts);
    let bands = [&request.header, &request.footer].into_iter().flatten();
    texts.extend(bands.flat_map(texts_of));
    texts
}

fn options_of(request: &RenderRequest) -> Result<Options, Problem> {
    let mut options =
        Options::deserialize(&request.options).map_err(|error| problem(error.to_string()))?;
    if is_only_named(&options.font, &request.fonts) {
        // There is nothing to draw, as only the options are checked.
        options.font = DEFAULT_FONT.into();
    }
    Ok(options)
}

/// The width and height together, in pixels, of each image that is not an SVG, by address.
fn sides(assets: &Assets) -> BTreeMap<String, u32> {
    let sides = assets.iter().filter_map(|(name, asset)| {
        let format = match asset.format {
            ImageFormat::Png => ::image::ImageFormat::Png,
            ImageFormat::Jpeg => ::image::ImageFormat::Jpeg,
            _ => return None,
        };
        // Typst says what is wrong with a file that cannot be read.
        let size = ImageReader::with_format(Cursor::new(&asset.data), format).into_dimensions();
        let (width, height) = size.ok()?;
        Some((format!("asset:{name}"), width.saturating_add(height)))
    });
    sides.collect()
}

/// The document, and what is known of where its links and notes lead.
pub(crate) struct Tree {
    pub(crate) root: Value,
    pub(crate) notes: BTreeMap<String, Value>,
    /// For each note that the text refers to, those to draw there.
    pub(crate) leads: BTreeMap<String, Vec<String>>,
    /// Those of places that HTML names, each with its label.
    pub(crate) names: Vec<(String, String)>,
}

impl Tree {
    pub(crate) fn of(request: &RenderRequest, warnings: &mut Vec<Problem>) -> Self {
        let mut links = Links::default();
        let mut root = tree_of(&request.document);
        split(&mut root, &request.parts);
        let (mut notes, leads) = take_notes(&mut root);
        links.follow(&mut root, &mut notes, warnings);
        warn_of_titles(&request.document, warnings);
        Self {
            root,
            notes,
            leads,
            names: links.names,
        }
    }
}

fn compile(world: &Sources, warnings: &mut Vec<Problem>) -> Result<PagedDocument, Problem> {
    #[cfg(feature = "profile")]
    let compiled = crate::times::record(world, || typst::compile(world));
    #[cfg(not(feature = "profile"))]
    let compiled = typst::compile::<PagedDocument>(world);
    let found = compiled.warnings.iter();
    warnings.extend(found.map(|warning| problem(warning.message.as_str())));
    compiled.output.map_err(|errors| failure(&errors))
}

/// Links from other files lead to `names`, as they do to headings by their labels.
fn pdf(
    document: &PagedDocument,
    names: &[(String, String)],
    date: Timestamp,
    warnings: &mut Vec<Problem>,
) -> Result<Vec<u8>, Problem> {
    let mut options = PdfOptions {
        creator: Smart::Custom(Some("md-export".into())),
        timestamp: datetime(date).map(typst_pdf::Timestamp::new_utc),
        ..PdfOptions::default()
    };
    let introspector = document.introspector();
    let places = names.iter().filter_map(|(name, label)| {
        let label = Label::new(PicoStr::intern(label))?;
        let place = introspector.query_label(label).ok()?;
        Some((place.location()?, name.into()))
    });
    let places: Vec<_> = places.collect();
    let links = LateLinkResolver::new(None, &**introspector);
    let write = |options: &PdfOptions| {
        typst_pdf::pdf_in_bundle(document, options, &places, links.track())
            .map_err(|errors| failure(&errors))
    };
    // Typst can lay out some documents but not tag them, such as one with a note in a heading that is longer than a page and in
    // a list or another block. It has several messages for that.
    write(&options).or_else(|error| {
        options.tagged = false;
        let written = write(&options).map_err(|_| error)?;
        warnings.push(problem(
            "the PDF has no tags for screen readers, as Typst cannot make them for this document, such as for a very long heading",
        ));
        Ok(written)
    })
}

fn failure(errors: &[SourceDiagnostic]) -> Problem {
    let messages: Vec<_> = errors.iter().map(|error| error.message.as_str()).collect();
    problem(messages.join("; "))
}

fn datetime(date: Timestamp) -> Option<Datetime> {
    let date = TimeZone::UTC.to_datetime(date);
    Datetime::from_ymd_hms(
        date.year().into(),
        date.month().try_into().ok()?,
        date.day().try_into().ok()?,
        date.hour().try_into().ok()?,
        date.minute().try_into().ok()?,
        date.second().try_into().ok()?,
    )
}

/// Turns the tree into what the template reads: the same nodes, with an `id` on each heading, and a `place` on what starts
/// one that HTML names.
fn tree_of(node: &Node) -> Value {
    let mut view = json!(Node {
        kind: match &node.kind {
            Kind::Root { .. } => Kind::Root { children: vec![] },
            other => other.clone(),
        },
        position: None,
        data: node.data.clone(),
    });
    if let Kind::Heading { .. } = node.kind {
        view["id"] = node.id().unwrap_or_default().into();
    }
    if let (Kind::Link { .. }, Some(position)) = (&node.kind, node.position) {
        view["line"] = position.start.line.into();
        view["file"] = node.file().into();
    }
    if !node.children().is_empty() {
        view["children"] = node.children().iter().map(tree_of).collect();
    }
    view
}

/// The core makes captions of those of other pictures.
fn warn_of_titles(node: &Node, warnings: &mut Vec<Problem>) {
    if let Kind::Image {
        title: Some(title), ..
    } = &node.kind
        && !title.trim().is_empty()
    {
        let message = format!("title of a picture within text is left out: {title}");
        warnings.push(problem_at(node, message));
    }
    for child in node.children() {
        warn_of_titles(child, warnings);
    }
}

/// Puts each part of a combined document in a node of its own.
fn split(root: &mut Value, starts: &[usize]) {
    let Some(children) = root.get_mut("children").and_then(Value::as_array_mut) else {
        return;
    };
    let mut parts = vec![];
    for start in starts.iter().rev() {
        let inside = children.split_off((*start).min(children.len()));
        parts.push(json!({ "type": "part", "children": inside }));
    }
    children.extend(parts.into_iter().rev());
}
