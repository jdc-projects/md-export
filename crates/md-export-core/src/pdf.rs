use std::collections::{HashMap, HashSet};

use comrak::html::Anchorizer;
use jiff::{Timestamp, tz::TimeZone};
use md_export_contract::{ImageFormat, Kind, Node};
use percent_encoding::percent_decode_str;
use serde_json::{Value, json};
use tracing::debug_span;
use typst::{
    Library, LibraryExt, World,
    diag::{FileError, FileResult, SourceDiagnostic},
    foundations::{Bytes, Datetime, Duration, Smart},
    syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot},
    text::{Font, FontBook},
    utils::LazyHash,
};
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;

use crate::{
    Assets, Document, Error, Warning,
    fonts::{self, Fonts},
    svg,
};

const TEMPLATE: &str = include_str!("pdf.typ");
/// Typst refuses longer ones.
const LONGEST_URL: usize = 8000;
const MANIFEST: &str = include_str!("pdf.toml");

/// Draws the document as a PDF, created at `date`.
///
/// # Errors
/// If the document cannot be drawn.
pub fn render(
    document: &Document,
    assets: &Assets,
    date: Timestamp,
    warnings: &mut Vec<Warning>,
) -> Result<Vec<u8>, Error> {
    let mut texts = vec![];
    collect_text(&document.root, &mut texts);
    let drawings: Vec<_> = assets
        .values()
        .filter(|asset| asset.format == ImageFormat::Svg)
        .map(|asset| svg::text(&asset.data))
        .collect();
    texts.extend(drawings.iter().map(String::as_str));
    let choice = fonts::choose(texts.into_iter());
    let mut warn = |message| {
        warnings.push(Warning {
            line: None,
            message,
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
    let mut root = links.view(&document.root);
    let missing = links.missing(&mut root);
    warnings.extend(missing);
    let options = toml::from_str::<Value>(MANIFEST).map_err(|e| Error::Render(e.to_string()))?;
    let metadata = &document.metadata;
    let inline: HashMap<_, _> = assets
        .iter()
        .filter_map(|(name, asset)| Some((format!("asset:{name}"), asset.inline?)))
        .collect();
    let input = json!({
        "root": root,
        "title": metadata.title,
        "authors": metadata.authors,
        "lang": metadata.lang,
        "options": options["defaults"],
        "inline": inline,
    });
    let world = Sources::new(&input, assets, choice.fonts);
    let compiled = debug_span!("layout").in_scope(|| typst::compile::<PagedDocument>(&world));
    warnings.extend(compiled.warnings.iter().map(|diagnostic| Warning {
        line: None,
        message: diagnostic.message.to_string(),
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
    Error::Render(messages.join("; "))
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
