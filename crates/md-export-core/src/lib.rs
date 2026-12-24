//! Converts Markdown documents. Never prints, exits, or reads arguments or the environment, and uses the clock only
//! for time limits.

mod files;
mod fonts;
mod images;
mod mermaid;
mod parse;
mod pdf;
mod svg;
mod transform;

use std::{
    any::Any,
    fmt,
    panic::{self, AssertUnwindSafe},
    thread,
};

use jiff::Timestamp;
use md_export_contract::Node;
use mermaid::Mermaid;
use serde_json::Value;
use tracing::{Span, field::Empty, info_span};

pub use files::{Directory, FileError, Files};
pub use images::{Assets, load as load_images};
pub use parse::{Document, Metadata, parse};
pub use pdf::render as render_pdf;
pub use transform::{OnError, Transform, apply as apply_transform};

/// Enough for the deepest document allowed. The main thread on Windows has only 1 MB.
const STACK: usize = 32 << 20;

/// What a document can become.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Pdf,
}

#[derive(Debug)]
pub struct Output {
    pub data: Vec<u8>,
    pub warnings: Vec<Warning>,
}

/// How to convert a document, whatever its format.
#[derive(Clone, Copy, Debug, Default)]
pub struct Settings {
    pub on_error: OnError,
}

/// Converts Markdown, taking `date` as its creation date unless its front matter has one.
///
/// # Errors
/// If the document, or a file it needs, cannot be read or drawn.
///
/// # Panics
/// If the conversion does, or no thread can be started for it.
pub fn convert(
    markdown: &str,
    format: Format,
    date: Timestamp,
    files: &(dyn Files + Sync),
    settings: Settings,
) -> Result<Output, Error> {
    let span = info_span!("convert", ?format);
    thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, || {
                span.in_scope(|| run(markdown, date, files, settings))
            })
            .expect("a thread can start")
            .join()
            .unwrap_or_else(|panic| panic::resume_unwind(panic))
    })
}

fn run(
    markdown: &str,
    date: Timestamp,
    files: &dyn Files,
    settings: Settings,
) -> Result<Output, Error> {
    let mut warnings = vec![];
    let markdown = markdown.strip_prefix('\u{feff}').unwrap_or(markdown);
    let mut document = info_span!("parse", nodes = Empty).in_scope(|| {
        let document = parse(markdown, &mut warnings)?;
        Span::current().record("nodes", count(&document.root));
        Ok::<_, Error>(document)
    })?;
    images::check_names(&document.root)?;
    let date = document.metadata.date.unwrap_or(date);
    let mut assets = Assets::new();
    let transform = Mermaid::default();
    info_span!("transform", plugin = transform.name(), nodes = Empty).in_scope(|| {
        apply_transform(
            &transform,
            &defaults(mermaid::MANIFEST)?,
            date,
            settings.on_error,
            &mut document.root,
            &mut assets,
            &mut warnings,
        )
    })?;
    info_span!("images")
        .in_scope(|| load_images(&mut document.root, files, &mut assets, &mut warnings))?;
    let bytes = info_span!("render", plugin = "pdf").in_scope(|| {
        let render = || pdf::render(&document, &assets, date, &mut warnings);
        // Typst's SVG library can, for joined emoji among other fonts.
        panic::catch_unwind(AssertUnwindSafe(render)).unwrap_or_else(|panic| Err(crash(&*panic)))
    })?;
    Ok(Output {
        data: bytes,
        warnings,
    })
}

fn crash(panic: &(dyn Any + Send)) -> Error {
    let message = panic.downcast_ref::<String>().map(String::as_str);
    let message = message.or(panic.downcast_ref::<&str>().copied());
    Error::Render(format!("crashed: {}", message.unwrap_or("unknown cause")))
}

/// The options in a built-in plugin's manifest.
fn defaults(manifest: &str) -> Result<Value, Error> {
    let mut manifest: Value = toml::from_str(manifest).map_err(|e| Error::Render(e.to_string()))?;
    Ok(manifest["defaults"].take())
}

fn count(node: &Node) -> usize {
    1 + node.children().iter().map(count).sum::<usize>()
}

/// Something the reader of the output should know about, that did not stop the conversion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub line: Option<usize>,
    pub message: String,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(f, "line {line}: ")?;
        }
        f.write_str(&self.message)
    }
}

/// Why a document could not be converted.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("line {line}: {message}")]
    Document { line: usize, message: String },
    /// The plugin itself, not the document.
    #[error("{name}: {message}")]
    Plugin { name: String, message: String },
    #[error("PDF: {0}")]
    Render(String),
}
