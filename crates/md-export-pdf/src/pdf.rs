use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ops::RangeInclusive,
    str::FromStr,
};

use comrak::html::Anchorizer;
use jiff::{Timestamp, tz::TimeZone};
use md_export_contract::{Asset, ImageFormat, Kind, Node, Problem, RenderRequest};
use md_export_text::{
    fonts::{self, Fonts},
    svg_text,
};
use percent_encoding::percent_decode_str;
use serde::Deserialize;
use serde_json::{Value, json};
use tracing::debug_span;
use typst::{
    Library, LibraryExt, World,
    diag::{FileError, FileResult, SourceDiagnostic},
    foundations::{Bytes, Datetime, Duration, Smart},
    layout::{Abs, Paper},
    syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot},
    text::{Font, FontBook},
    utils::LazyHash,
};
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;

type Assets = BTreeMap<String, Asset>;
type Error = Problem;
type Warning = Problem;

const TEMPLATE: &str = include_str!("pdf.typ");
/// Typst refuses longer ones.
const LONGEST_URL: usize = 8000;

/// The least width and height that margins may leave, in millimetres.
const LEAST_SPACE: f64 = 10.0;
/// The least margin that page numbers fit in, in millimetres.
const LEAST_FOOTER: f64 = 5.0;
const FONT_SIZES: RangeInclusive<f64> = 1.0..=100.0;

#[derive(Deserialize)]
struct Options {
    paper: String,
    margin: String,
    font: String,
    font_size: String,
    page_numbers: bool,
    code_theme: String,
}

fn wrong(option: &str, message: impl Into<String>) -> Error {
    Problem {
        option: Some(option.into()),
        message: message.into(),
        ..Problem::default()
    }
}

impl Options {
    /// What the template reads, with lengths in points.
    fn view(&self) -> Result<Value, Error> {
        let paper = Paper::from_str(&self.paper)
            .map_err(|_| wrong("paper", format!("unknown paper {:?}", self.paper)))?;
        let margin = length("margin", &self.margin)?;
        let space = paper.width().min(paper.height()) - margin * 2.0;
        if margin < Abs::zero() {
            return Err(wrong("margin", "must not be negative"));
        }
        if self.page_numbers && margin < Abs::mm(LEAST_FOOTER) {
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
        let is_dark = match self.code_theme.as_str() {
            "light" => false,
            "dark" => true,
            _ => return Err(wrong("code_theme", "must be \"light\" or \"dark\"")),
        };
        Ok(json!({
            "paper": self.paper.to_lowercase(),
            "margin": margin.to_pt(),
            "font": self.font,
            "font_size": size,
            "page_numbers": self.page_numbers,
            "dark_code": is_dark,
        }))
    }
}

type ToLength = fn(f64) -> Abs;

fn length(option: &str, text: &str) -> Result<Abs, Error> {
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

/// Draws the document as a PDF.
#[expect(clippy::too_many_lines, reason = "a trial")]
pub(crate) fn render(
    request: &RenderRequest,
    warnings: &mut Vec<Warning>,
) -> Result<Vec<u8>, Error> {
    let RenderRequest {
        document,
        metadata,
        assets,
        options,
        ..
    } = request;
    let date: Timestamp = request
        .date
        .parse()
        .map_err(|_| failed("bad date".into()))?;
    let options = Options::deserialize(options).map_err(|e| failed(e.to_string()))?;
    let view = options.view()?;
    let mut texts = vec![];
    collect_text(document, &mut texts);
    let drawings: Vec<_> = assets
        .values()
        .filter(|asset| asset.format == ImageFormat::Svg)
        .map(|asset| svg_text(&asset.data))
        .collect();
    texts.extend(drawings.iter().map(String::as_str));
    let choice = fonts::choose_for(&options.font, texts.into_iter())
        .ok_or_else(|| wrong("font", format!("no font named {:?} here", options.font)))?;
    let mut warn = |message| {
        warnings.push(Warning {
            message,
            ..Problem::default()
        });
    };
    if !choice.from_system.is_empty() {
        let characters = &choice.from_system;
        warn(format!("drawn with fonts from this computer: {characters}"));
    }
    if !choice.missing.is_empty() {
        let characters = &choice.missing;
        warn(format!("drawn as boxes, as no font has them: {characters}"));
    }

    let mut links = Links::default();
    let mut root = links.view(document);
    let missing = links.missing(&mut root);
    warnings.extend(missing);
    let inline: HashMap<_, _> = assets
        .iter()
        .filter_map(|(name, asset)| Some((format!("asset:{name}"), asset.inline?)))
        .collect();
    let input = json!({
        "root": root,
        "title": metadata.title,
        "authors": metadata.authors,
        "lang": metadata.lang,
        "options": view,
        "inline": inline,
    });
    let world = Sources::new(&input, assets, choice.fonts);
    let compiled = debug_span!("layout").in_scope(|| typst::compile::<PagedDocument>(&world));
    warnings.extend(compiled.warnings.iter().map(|diagnostic| Warning {
        message: diagnostic.message.to_string(),
        ..Problem::default()
    }));
    let pages = compiled.output.map_err(|errors| failure(&errors))?;
    let options = PdfOptions {
        creator: Smart::Custom(Some("md-export".into())),
        timestamp: datetime(date).map(typst_pdf::Timestamp::new_utc),
        tagged: true,
        ..PdfOptions::default()
    };
    debug_span!("export")
        .in_scope(|| typst_pdf::pdf(&pages, &options))
        .map_err(|errors| failure(&errors))
}

fn failure(errors: &[SourceDiagnostic]) -> Error {
    let messages: Vec<_> = errors.iter().map(|error| error.message.as_str()).collect();
    failed(messages.join("; "))
}

fn failed(message: String) -> Problem {
    Problem {
        message,
        ..Problem::default()
    }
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

fn collect_text<'a>(node: &'a Node, texts: &mut Vec<&'a str>) {
    if let Kind::Text { value } | Kind::InlineCode { value } | Kind::Code { value, .. } = &node.kind
    {
        texts.push(value);
    }
    if let Kind::ContainerDirective { attributes, .. } = &node.kind {
        texts.extend(attributes.title.as_deref());
    }
    for child in node.children() {
        collect_text(child, texts);
    }
}

/// Turns the tree into what the template reads: the same nodes, with an `id` on each heading.
#[derive(Default)]
struct Links {
    anchors: Anchorizer,
    ids: HashSet<String>,
}

impl Links {
    fn view(&mut self, node: &Node) -> Value {
        let mut view = json!(Node {
            kind: match &node.kind {
                Kind::Root { .. } => Kind::Root { children: vec![] },
                other => other.clone(),
            },
            position: None,
        });
        if let Kind::Heading { .. } = node.kind {
            let mut texts = vec![];
            collect_text(node, &mut texts);
            let id = self.anchors.anchorize(&texts.concat());
            self.ids.insert(id.clone());
            view["id"] = id.into();
        }
        if let (Kind::Link { .. }, Some(position)) = (&node.kind, node.position) {
            view["line"] = position.start.line.into();
        }
        if !node.children().is_empty() {
            view["children"] = node
                .children()
                .iter()
                .map(|child| self.view(child))
                .collect();
        }
        view
    }

    /// Turns links that lead nowhere into plain text, and warns of them.
    fn missing(&self, view: &mut Value) -> Vec<Warning> {
        let mut missing = vec![];
        if view["type"] == "link" {
            match self.target(view["url"].as_str().unwrap_or_default()) {
                Ok(target) => view["target"] = target.into(),
                Err(message) => {
                    view["type"] = "span".into();
                    missing.push(Warning {
                        line: view["line"].as_u64().and_then(|line| line.try_into().ok()),
                        message,
                        ..Problem::default()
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

    /// The heading a link leads to, if it is not to somewhere else.
    fn target(&self, url: &str) -> Result<Option<String>, String> {
        if url.is_empty() {
            return Err("link without an address".into());
        }
        if url.len() > LONGEST_URL {
            return Err(format!("link longer than {LONGEST_URL} bytes"));
        }
        let Some(id) = url.strip_prefix('#') else {
            return Ok(None);
        };
        let id = percent_decode_str(id).decode_utf8_lossy();
        if self.ids.contains(&*id) {
            Ok(Some(id.into_owned()))
        } else {
            Err(format!("link to a heading that does not exist: #{id}"))
        }
    }
}

/// The only files Typst can see. The document is data, never Typst source.
struct Sources {
    library: LazyHash<Library>,
    fonts: &'static Fonts,
    template: Source,
    files: HashMap<FileId, Bytes>,
}

impl Sources {
    fn new(data: &Value, assets: &Assets, fonts: &'static Fonts) -> Self {
        let id = |name: &str| {
            let path = VirtualPath::new(name).expect("names have no unusual characters");
            RootedPath::new(VirtualRoot::Project, path).intern()
        };
        let mut files: HashMap<_, _> = assets
            .iter()
            .map(|(name, asset)| (id(name), Bytes::new(asset.data.clone())))
            .collect();
        files.insert(id("document.json"), Bytes::from_string(data.to_string()));
        Self {
            library: LazyHash::new(Library::default()),
            fonts,
            template: Source::new(id("pdf.typ"), TEMPLATE.into()),
            files,
        }
    }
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
