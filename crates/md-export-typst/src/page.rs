use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::Cursor,
    ops::RangeInclusive,
    str::FromStr,
};

use ::image::ImageReader;
use icu_segmenter::{LineSegmenter, options::LineBreakOptions};
use jiff::{Timestamp, tz::TimeZone};
use md_export_contract::{
    Asset, Band, Design, Drawn, FontFile, FontStyle, ImageFormat, Kind, Line, Node, Piece, Problem,
    RenderRequest,
};
use md_export_render::{
    Places, code, collect_text, contents_depth, inline_images, is_dark, problem, title_of, wrong,
};
use md_export_text::{
    fonts::{self, Choice, EMOJI, Fonts, Named, NoChoice},
    svg_text,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value, json};
use typst::{
    Library, LibraryExt, World,
    comemo::Track,
    diag::{FileError, FileResult, SourceDiagnostic},
    foundations::{Bytes, Datetime, Duration, Label, Smart},
    introspection::Introspector,
    layout::{Abs, Paper},
    model::LateLinkResolver,
    syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot, is_newline},
    text::{Font, FontBook},
    utils::{LazyHash, PicoStr},
};
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;
use unicode_segmentation::UnicodeSegmentation;

use crate::{image, word};

pub(crate) type Assets = BTreeMap<String, Asset>;

const DEFAULT_FONT: &str = "Libertinus Serif";
const TEMPLATE: &str = include_str!("page.typ");

/// The same as in the template.
const TAB_SIZE: usize = 4;
const SPACES: &str = "    ";

/// In bytes. Shorter words fit on any line but those of narrow cells.
const LONG_WORD: usize = 8;

/// The least width and height that margins may leave, in millimetres.
const LEAST_SPACE: f64 = 10.0;
/// The least margin that page numbers fit in, in millimetres.
const LEAST_FOOTER: f64 = 5.0;
/// What an indent of the text must leave of a line, in points.
const LEAST_LINE: f64 = 200.0;
const FONT_SIZES: RangeInclusive<f64> = 1.0..=100.0;

#[derive(Deserialize)]
pub(crate) struct Options {
    pub(crate) paper: String,
    margin: String,
    pub(crate) font: String,
    font_size: String,
    page_numbers: bool,
    /// Only of images, as is `scale`.
    #[serde(default)]
    pages: String,
    scale: Option<Number>,
    pub(crate) code_theme: String,
    contents_depth: Number,
}

impl Options {
    /// What the template reads, with lengths in points. With `is_whole`, there is one page, as tall as what is in it.
    pub(crate) fn view(&self, is_whole: bool, request: &RenderRequest) -> Result<Value, Problem> {
        let design = request.design.as_ref();
        let paper = Paper::from_str(&self.paper)
            .map_err(|_| wrong("paper", format!("unknown paper {:?}", self.paper)))?;
        let margin = length("margin", &self.margin)?;
        let space = paper.width().min(paper.height()) - margin * 2.0;
        if margin < Abs::zero() {
            return Err(wrong("margin", "must not be negative"));
        }
        if self.page_numbers && !is_whole && margin < Abs::mm(LEAST_FOOTER) {
            let message =
                format!("needs {LEAST_FOOTER}mm for page numbers, unless `page_numbers` is false");
            return Err(wrong("margin", message));
        }
        if space < Abs::mm(LEAST_SPACE) {
            let message = format!(
                "{:?} does not leave {LEAST_SPACE}mm of the paper",
                self.margin
            );
            return Err(wrong("margin", message));
        }
        let size = length("font_size", &self.font_size)?.to_pt();
        if !FONT_SIZES.contains(&size) {
            return Err(wrong("font_size", "must be from 1pt to 100pt"));
        }
        let line = (paper.width() - margin * 2.0).to_pt();
        let indent = design.and_then(|design| design.body.as_ref()?.indent);
        // Paper as narrow as that has no room for it.
        let indent = indent
            .map(|indent| indent * size)
            .filter(|indent| line - indent >= LEAST_LINE);
        let has_numbers = self.page_numbers && !is_whole && request.footer.is_none();
        let [top, bottom] = [&request.header, &request.footer].map(|band| {
            let room = band.as_ref().map(|band| Room::of(band, size, line));
            room.unwrap_or_default().within(margin.to_pt())
        });
        let is_dark = is_dark("code_theme", &self.code_theme)?;
        Ok(json!({
            "paper": self.paper.to_lowercase(),
            "width": paper.width().to_pt(),
            "margin": margin.to_pt(),
            "line": line,
            "indent": indent.unwrap_or_default(),
            "height": (paper.height() - Abs::pt(top.margin + bottom.margin)).to_pt(),
            "top": top,
            "bottom": bottom,
            "is_whole": is_whole,
            "font": self.font,
            "font_size": size,
            "page_numbers": has_numbers,
            // For Word, as the core makes the list.
            "contents_depth": contents_depth(&self.contents_depth)?,
            "dark_code": is_dark,
            "code_colours": code::theme(is_dark),
        }))
    }
}

/// Around what is in a header or footer, in points.
const AROUND_BAND: f64 = 11.0;
/// Between it and its line.
const TO_LINE: f64 = 5.0;
/// Of an average character, of the size of text.
const CHARACTER: f64 = 0.5;

/// What a header or footer takes, in points.
#[derive(Clone, Copy, Default, Serialize)]
pub(crate) struct Room {
    /// Of the page on that side, which is more than the usual one if it has to be.
    margin: f64,
    /// From the edge of the paper.
    start: f64,
    /// Of what is in it, without the line.
    height: f64,
    #[serde(skip)]
    bar: f64,
    #[serde(skip)]
    line: f64,
}

impl Room {
    fn of(band: &Band, size: f64, width: f64) -> Self {
        let own = band.size * size;
        let pieces = || {
            [&band.left, &band.middle, &band.right]
                .into_iter()
                .flatten()
        };
        let characters: usize = texts_of(band).map(|text| text.chars().count()).sum();
        let characters = f64::from(u32::try_from(characters).unwrap_or(u32::MAX));
        let is_long = characters * CHARACTER * own > width;
        let text = if is_long { 2.4 * own } else { 1.2 * own };
        let heights = pieces().map(|piece| match piece {
            Piece::Image { image } => image.height,
            _ => text,
        });
        let thickness =
            |line: &Option<Line<_, f64>>| line.as_ref().map(|line| line.width.unwrap_or(0.75));
        Self {
            height: heights.fold(0.0, f64::max),
            bar: thickness(&band.bar).unwrap_or_default(),
            line: thickness(&band.line).map_or(0.0, |line| line + TO_LINE),
            ..Self::default()
        }
    }

    /// In the middle of the margin, or of a larger one.
    fn within(self, usual: f64) -> Self {
        let height = self.height + self.line;
        let least = self.bar
            + if height > 0.0 {
                height + 2.0 * AROUND_BAND
            } else {
                0.0
            };
        let margin = usual.max(least);
        Self {
            margin,
            start: self.bar + (margin - self.bar - height) / 2.0,
            ..self
        }
    }
}

/// A header or footer whose text is in pieces.
fn band(band: &Band) -> Value {
    let mut view = json!(band);
    for side in ["left", "middle", "right"] {
        let pieces = view.get_mut(side).and_then(Value::as_array_mut);
        for piece in pieces.into_iter().flatten() {
            if let Some(text) = piece["text"].as_str() {
                piece["pieces"] = apart(text, 0);
            }
        }
    }
    view
}

fn texts_of(band: &Band) -> impl Iterator<Item = &str> {
    let pieces = [&band.left, &band.middle, &band.right]
        .into_iter()
        .flatten();
    pieces.filter_map(|piece| match piece {
        Piece::Text { text } => Some(text.as_str()),
        _ => None,
    })
}

type ToLength = fn(f64) -> Abs;

fn length(option: &str, text: &str) -> Result<Abs, Problem> {
    let units: [(&str, ToLength); 4] = [
        ("mm", Abs::mm),
        ("cm", Abs::cm),
        ("in", Abs::inches),
        ("pt", Abs::pt),
    ];
    let read = |(unit, to_length): &(&str, ToLength)| {
        let number: f64 = text.strip_suffix(unit)?.trim_end().parse().ok()?;
        number.is_finite().then(|| to_length(number))
    };
    units.iter().find_map(read).ok_or_else(|| {
        let message = format!("{text:?} is not a length in mm, cm, in or pt, such as \"20mm\"");
        wrong(option, message)
    })
}

/// Draws the document as a PDF or an image.
pub(crate) fn render(
    request: &RenderRequest,
    warnings: &mut Vec<Problem>,
) -> Result<Drawn, Problem> {
    let date = request.date.parse().map_err(|_| problem("bad date"))?;
    let mut options =
        Options::deserialize(&request.options).map_err(|error| problem(error.to_string()))?;
    if is_only_named(&options.font, &request.fonts) {
        // There is nothing to draw, as only the options are checked.
        options.font = DEFAULT_FONT.into();
    }
    let image = match request.format.as_str() {
        "docx" => return word::prepare(request, &options, warnings).map(Drawn::File),
        "png" => {
            let is_separate = image::is_separate(&options.pages)?;
            Some((image::scale(options.scale.as_ref())?, is_separate))
        }
        _ => None,
    };
    let mut view = options.view(image.is_some_and(|(_, is_separate)| !is_separate), request)?;
    let mut texts = vec![];
    collect_text(&request.document, &HashMap::new(), &mut texts);
    let bands = [&request.header, &request.footer].into_iter().flatten();
    texts.extend(bands.flat_map(texts_of));
    let Choice {
        fonts, fallbacks, ..
    } = choose_fonts(
        &options.font,
        &other_fonts(request.design.as_ref()),
        &texts,
        request,
        warnings,
    )?;
    view["fallbacks"] = fallbacks.into();

    let inline = inline_images(request);
    let Tree {
        mut root,
        mut notes,
        leads,
        names,
    } = Tree::of(request, warnings);
    place_text(&mut root);
    notes.values_mut().for_each(place_text);
    let input = json!({
        "root": root,
        "notes": notes,
        "leads": leads,
        "title": request.metadata.title,
        "file_title": title_of(request, &inline),
        "drawn_title": request.metadata.title.as_deref().map(|title| placed(title, LONG_WORD)),
        "authors": request.metadata.authors,
        "lang": request.metadata.lang,
        "options": view,
        "design": request.design.clone().unwrap_or_default(),
        "header": request.header.as_ref().map(band),
        "footer": request.footer.as_ref().map(band),
        "inline": inline,
        "sides": sides(&request.assets),
    });
    let document = compile(&Sources::new(&input, &request.assets, fonts), warnings)?;
    match image {
        Some((scale, is_separate)) => image::draw(&document, scale, is_separate),
        None => pdf(&document, &names, date).map(Drawn::File),
    }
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

/// Whether the config names the font, but it is not installed.
fn is_only_named(family: &str, fonts: &[FontFile]) -> bool {
    let mut fonts = fonts.iter();
    fonts.any(|font| font.path.is_none() && font.family.eq_ignore_ascii_case(family))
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
        let mut links = Links {
            places: Places::default(),
            names: vec![],
        };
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

/// The fonts of a design besides that of the text, by the settings that name them.
pub(crate) fn other_fonts(design: Option<&Design>) -> Vec<(&str, &str)> {
    let fonts = design.into_iter().flat_map(|design| {
        [
            ("heading_font", &design.heading_font),
            ("code_font", &design.code_font),
        ]
    });
    fonts
        .filter_map(|(setting, font)| Some((setting, font.as_deref()?)))
        .collect()
}

/// The fonts for `texts`, some of which may be in `others`, and for those in the drawings of the document.
pub(crate) fn choose_fonts(
    family: &str,
    others: &[(&str, &str)],
    texts: &[&str],
    request: &RenderRequest,
    warnings: &mut Vec<Problem>,
) -> Result<Choice, Problem> {
    let drawings: Vec<_> = request
        .assets
        .values()
        .filter(|asset| asset.format == ImageFormat::Svg)
        .map(|asset| svg_text(&asset.data))
        .collect();
    let named = request.fonts.iter().filter_map(|font| {
        Some(Named {
            family: font.family.clone(),
            weight: font.weight,
            is_italic: font.style == FontStyle::Italic,
            path: font.path.as_ref()?.into(),
        })
    });
    let named: Vec<_> = named.collect();
    let wanted: Vec<_> = others.iter().map(|(_, name)| *name).collect();
    let choice = fonts::choose_for(family, &wanted, &named, texts, &drawings);
    let choice = choice.map_err(|error| match error {
        NoChoice::Unknown(name) => {
            let message = format!(
                "no font named {name:?} here; one from Google Fonts must be in `fonts` in the config"
            );
            let setting = others.iter().find(|(_, other)| *other == name);
            wrong(setting.map_or("font", |(setting, _)| setting), message)
        }
        NoChoice::Broken(message) => problem(message),
    })?;
    for (characters, cause) in [
        (&choice.from_system, "drawn with fonts from this computer"),
        (&choice.missing, "drawn as boxes, as no font has them"),
    ] {
        if !characters.is_empty() {
            warnings.push(problem(format!("{cause}: {characters}")));
        }
    }
    Ok(choice)
}

fn compile(world: &Sources, warnings: &mut Vec<Problem>) -> Result<PagedDocument, Problem> {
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
) -> Result<Vec<u8>, Problem> {
    let options = PdfOptions {
        creator: Smart::Custom(Some("md-export".into())),
        timestamp: datetime(date).map(typst_pdf::Timestamp::new_utc),
        tagged: true,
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
    typst_pdf::pdf_in_bundle(document, &options, &places, links.track())
        .map_err(|errors| failure(&errors))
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
        warnings.push(Problem {
            line: node.position.map(|position| position.start.line),
            file: node.file().map(Into::into),
            ..problem(message)
        });
    }
    for child in node.children() {
        warn_of_titles(child, warnings);
    }
}

/// Finds where links lead.
struct Links {
    places: Places,
    names: Vec<(String, String)>,
}

impl Links {
    /// Finds where each link leads, among what is drawn.
    fn follow(
        &mut self,
        root: &mut Value,
        notes: &mut BTreeMap<String, Value>,
        warnings: &mut Vec<Problem>,
    ) {
        self.add_ids(root);
        for note in notes.values_mut() {
            self.add_ids(note);
        }
        let mut missing = self.missing(root);
        for note in notes.values_mut() {
            missing.extend(self.missing(note));
        }
        missing.sort_by_key(|problem| problem.line);
        warnings.extend(missing);
    }

    fn add_ids(&mut self, view: &mut Value) {
        let mut names = take_names(view, "names");
        if view["type"] == "table"
            && view["data"]["headless"] != true
            && let Some(header) = view.pointer_mut("/children/0")
        {
            // It may be drawn again on each page, but a link must lead to one place.
            take_all_names(header, &mut names);
        }
        let mut id = view["id"].as_str().map(|id| self.places.add_heading(id));
        if let Some(id) = &id {
            view["id"] = id.as_str().into();
        }
        if self.name(names, &mut id) {
            view["place"] = id.into();
        }
        let mut end = None;
        if self.name(take_names(view, "endNames"), &mut end) {
            view["end"] = end.into();
        }
        for child in view
            .get_mut("children")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            self.add_ids(child);
        }
    }

    /// Lets links lead to a place by these names, and says whether it is a new one, which had no `id`.
    fn name(&mut self, names: Vec<String>, id: &mut Option<String>) -> bool {
        let had_id = id.is_some();
        for name in names {
            let is_new = if let Some(id) = &*id {
                self.places.add_name(&name, id)
            } else {
                *id = self.places.add(&name);
                id.is_some()
            };
            if let Some(id) = id.as_ref().filter(|_| is_new) {
                self.names.push((name, id.clone()));
            }
        }
        !had_id && id.is_some()
    }

    /// Turns links that lead nowhere into plain text, and gives a warning for each.
    fn missing(&self, view: &mut Value) -> Vec<Problem> {
        let mut missing = vec![];
        if view["type"] == "link" {
            match self.places.target(view["url"].as_str().unwrap_or_default()) {
                Ok(target) => view["target"] = target.into(),
                Err(message) => {
                    view["type"] = "span".into();
                    missing.push(Problem {
                        line: view["line"].as_u64().and_then(|line| line.try_into().ok()),
                        file: view["file"].as_str().map(Into::into),
                        ..problem(message)
                    });
                }
            }
        }
        if let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) {
            for child in children {
                missing.extend(self.missing(child));
            }
        }
        missing
    }
}

fn take_names(view: &mut Value, key: &str) -> Vec<String> {
    let data = view.get_mut("data");
    let names = data.and_then(|data| data.get_mut(key)).map(Value::take);
    let names = names.and_then(|names| serde_json::from_value(names).ok());
    names.unwrap_or_default()
}

fn take_all_names(view: &mut Value, names: &mut Vec<String>) {
    names.append(&mut take_names(view, "names"));
    for child in view
        .get_mut("children")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        take_all_names(child, names);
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

/// Finds the text that may be too wide to fit. Each paragraph, heading, cell, line of code and title gets its `text`, and
/// each piece of a text in several gets the byte it starts `from` there, so that the template can also break words that are
/// in several styles. Bytes count from 1.
fn place_text(view: &mut Value) {
    let shortest = match view["type"].as_str() {
        Some("paragraph" | "heading") => LONG_WORD,
        Some("tableCell") => 2,
        Some("code") => return place_lines(view),
        _ => {
            if let Some(title) = view.pointer("/attributes/title").and_then(Value::as_str) {
                view["title"] = placed(title, LONG_WORD);
            }
            if let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) {
                children.iter_mut().for_each(place_text);
            }
            return;
        }
    };
    let mut whole = String::new();
    place_pieces(view, &mut whole);
    view["text"] = placed(&whole, shortest);
}

/// The text with the start and end of each part of at least `shortest` bytes that a line cannot break, by Typst's rules.
fn placed(whole: &str, shortest: usize) -> Value {
    let mut words = vec![];
    let mut start = 0;
    let segmenter = LineSegmenter::new_auto(LineBreakOptions::default());
    for end in segmenter.segment_str(whole).skip(1) {
        let length = whole[start..end].trim_end().len();
        if length >= shortest {
            words.push([start + 1, start + length + 1]);
        }
        start = end;
    }
    json!({ "whole": whole, "words": words, "pieces": apart(whole, 1) })
}

/// By the text of the line, as Typst draws it.
fn place_lines(view: &mut Value) {
    let code = view["value"].as_str().unwrap_or_default();
    let mut lines = Map::new();
    for line in code.split(is_newline) {
        let line = expand_tabs(line);
        if line.len() >= LONG_WORD {
            let text = placed(&line, LONG_WORD);
            lines.insert(line, text);
        }
    }
    view["lines"] = lines.into();
}

/// As Typst does.
pub(crate) fn expand_tabs(line: &str) -> String {
    let mut expanded = String::new();
    let mut column = 0;
    for character in line.graphemes(true) {
        let width = if character == "\t" {
            TAB_SIZE - column % TAB_SIZE
        } else {
            1
        };
        expanded.push_str(if character == "\t" {
            &SPACES[..width]
        } else {
            character
        });
        column += width;
    }
    expanded
}

fn place_pieces(view: &mut Value, whole: &mut String) {
    match view["type"].as_str() {
        Some("text" | "inlineCode") => {
            // Typst would draw tabs as several characters.
            let text = view["value"].as_str().unwrap_or_default();
            let text = text.replace(['\n', '\t'], " ");
            view["from"] = (whole.len() + 1).into();
            if view["type"] == "text" {
                view["pieces"] = apart(&text, whole.len() + 1);
            }
            whole.push_str(&text);
            view["value"] = text.into();
        }
        Some("break" | "image") => whole.push(' '),
        _ => {}
    }
    if let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            place_pieces(child, whole);
        }
    }
}

/// Asks for the character before it as an emoji, where many fonts have a black one too, such as for ❤.
const AS_EMOJI: char = '\u{fe0f}';
const JOINER: char = '\u{200d}';

/// The text in pieces, each with its place and whether it is of such emoji, which the font for text must not draw.
fn apart(text: &str, start: usize) -> Value {
    if !text.contains(AS_EMOJI) {
        return json!([[start, text, false]]);
    }
    let clusters: Vec<_> = text
        .grapheme_indices(true)
        .map(|(at, cluster)| (at, cluster, cluster.contains(AS_EMOJI)))
        .collect();
    let pieces = clusters.chunk_by(|(.., one), (.., next)| one == next);
    let pieces = pieces.map(|piece| {
        let (at, _, is_emoji) = piece[0];
        let text: String = piece.iter().map(|(_, cluster, _)| *cluster).collect();
        json!([start + at, text, is_emoji])
    });
    pieces.collect()
}

/// Moves the footnotes out of the tree, and marks the reference that draws each one with `first`. Also gives, for each
/// note the text refers to, those to draw there: itself, then those only it leads to.
///
/// Decided here, as a note that leads back to itself may never settle if Typst has to look for the first, and as Typst
/// can lose a note inside another at the end of a page. Text comes before notes, so that a note is on the page where
/// the text refers to it, and what a note leads to before the next.
fn take_notes(root: &mut Value) -> (BTreeMap<String, Value>, BTreeMap<String, Vec<String>>) {
    let mut notes = BTreeMap::new();
    remove_notes(root, &mut notes);
    let mut references = References::default();
    references.mark(root, true);
    let mut leads = BTreeMap::new();
    for first in std::mem::take(&mut references.found) {
        let mut names = vec![];
        let mut pending = vec![first.clone()];
        while let Some(name) = pending.pop() {
            if let Some(note) = notes.get_mut(&name) {
                references.mark(note, false);
                pending.extend(references.found.drain(..).rev());
            }
            names.push(name);
        }
        leads.insert(first, names);
    }
    notes.retain(|name, _| references.seen.contains(name));
    (notes, leads)
}

/// Of two with the same name, the first counts, as on GitHub.
fn remove_notes(view: &mut Value, notes: &mut BTreeMap<String, Value>) {
    let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) else {
        return;
    };
    for mut child in std::mem::take(children) {
        if child["type"] != "footnoteDefinition" {
            remove_notes(&mut child, notes);
            children.push(child);
            continue;
        }
        let name = child["identifier"].as_str().unwrap_or_default().to_owned();
        if !notes.contains_key(&name) {
            notes.insert(name.clone(), Value::Null);
            remove_notes(&mut child, notes);
            notes.insert(name, child);
        }
    }
}

#[derive(Default)]
struct References {
    seen: HashSet<String>,
    /// Notes whose own references are still to be marked.
    found: Vec<String>,
}

impl References {
    /// `draws` is whether a reference here may draw its note.
    fn mark(&mut self, view: &mut Value, draws: bool) {
        if view["type"] == "footnoteReference" {
            let name = view["identifier"].as_str().unwrap_or_default().to_owned();
            let is_first = self.seen.insert(name.clone());
            view["first"] = (is_first && draws).into();
            if is_first {
                self.found.push(name);
            }
        }
        let is_table = view["type"] == "table";
        let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) else {
            return;
        };
        if let [header, first_row, ..] = children.as_mut_slice()
            && is_table
            && draws
        {
            // Those in the header have then been seen, so none is `first` below.
            self.move_notes(header, first_row);
        }
        for child in children {
            self.mark(child, draws);
        }
    }

    /// The header of a table is drawn again on each page, and notes longer than a page would never let the rows start.
    fn move_notes(&mut self, header: &mut Value, first_row: &mut Value) {
        let Some(cell) = first_row.pointer_mut("/children/0") else {
            return;
        };
        let start = self.found.len();
        self.mark(header, false);
        let names = &self.found[start..];
        if names.is_empty() {
            return;
        }
        let mut inside = vec![json!({ "type": "notes", "names": names })];
        if let Some(children) = cell.get_mut("children").and_then(Value::as_array_mut) {
            inside.append(children);
        }
        cell["children"] = inside.into();
    }
}

/// The only files Typst can see. The document is data, never Typst source.
pub(crate) struct Sources {
    library: LazyHash<Library>,
    fonts: &'static Fonts,
    template: Source,
    files: HashMap<FileId, Bytes>,
}

impl Sources {
    pub(crate) fn new(data: &Value, assets: &Assets, fonts: &'static Fonts) -> Self {
        let id = |name: &str| {
            let path = VirtualPath::new(name).expect("names have no unusual characters");
            RootedPath::new(VirtualRoot::Project, path).intern()
        };
        let mut files: HashMap<_, _> = assets
            .iter()
            .map(|(name, asset)| (id(name), Bytes::new(drawable(asset))))
            .collect();
        files.insert(id("document.json"), Bytes::from_string(data.to_string()));
        Self {
            library: LazyHash::new(Library::default()),
            fonts,
            template: Source::new(id("page.typ"), TEMPLATE.into()),
            files,
        }
    }
}

/// The file. If it is an SVG, without what joins characters to one emoji, as the library that draws it would leave boxes for
/// every emoji on such a line. That does not happen to those with the font for emoji by name, as from Mermaid.
fn drawable(asset: &Asset) -> Vec<u8> {
    let svg = str::from_utf8(&asset.data).ok();
    let svg = svg.filter(|svg| asset.format == ImageFormat::Svg && !svg.contains(EMOJI));
    let Some(svg) = svg.filter(|svg| svg.contains([AS_EMOJI, JOINER])) else {
        return asset.data.clone();
    };
    let mut kept = String::with_capacity(svg.len());
    let mut rest = svg.chars().peekable();
    while let Some(character) = rest.next() {
        // Letters are joined by it too.
        let is_left_out = match character {
            AS_EMOJI => true,
            JOINER => rest.peek().is_some_and(|next| !next.is_alphabetic()),
            _ => false,
        };
        if !is_left_out {
            kept.push(character);
        }
    }
    kept.into()
}

impl World for Sources {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.fonts.book
    }

    fn main(&self) -> FileId {
        self.template.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main() {
            Ok(self.template.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.get(&id).cloned().ok_or(FileError::AccessDenied)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index)
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}
