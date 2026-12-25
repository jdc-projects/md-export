//! Converts Markdown documents. Never prints, exits or reads arguments. Uses the environment only to pass it on to
//! plugins, and the clock only for time limits.

mod config;
mod files;
mod format;
mod images;
mod limits;
mod parse;
mod parts;
mod program;
mod svg;
mod transform;

use std::{fmt, panic, thread};

use jiff::Timestamp;
use md_export_contract::{Node, Problem, RenderRequest};
use tracing::{Span, field::Empty, info_span};

pub use config::{Allowed, Config, Installed};
pub use files::{Directory, FileError, Files};
pub use format::SettingsFormat;
pub use images::{Assets, load as load_images};
pub use parse::{Document, Metadata, parse};
pub use transform::{Context, OnError, Transform, apply as apply_transform};

/// Enough for the deepest document allowed. The main thread on Windows has only 1 MB.
const STACK: usize = 32 << 20;

#[derive(Debug)]
pub struct Output {
    pub data: Vec<u8>,
    pub warnings: Vec<Warning>,
}

/// Converts Markdown, taking `date` as its creation date unless its front matter has one.
///
/// # Errors
/// If the document, or a file it needs, cannot be read or drawn, or a plugin refuses an option.
///
/// # Panics
/// If the conversion does, or no thread can be started for it.
pub fn convert(
    markdown: &str,
    format: &str,
    date: Timestamp,
    files: &(dyn Files + Sync),
    config: &Config,
) -> Result<Output, Error> {
    with_stack(&info_span!("convert", ?format), || {
        run(markdown, format, date, files, config)
    })
}

/// Has each enabled plugin check its options, and gives their warnings.
///
/// # Errors
/// If a plugin refuses an option, or fails.
///
/// # Panics
/// If a plugin does, or no thread can be started for them.
pub fn check(config: &Config) -> Result<Vec<Warning>, Error> {
    with_stack(&info_span!("check"), || {
        let mut warnings = vec![];
        for step in &config.transforms {
            warnings.extend(transform::try_options(&step.program, &step.options)?);
        }
        for step in &config.renderers {
            let document = parse("", &[], &mut warnings)?;
            let date = Timestamp::UNIX_EPOCH;
            render(step, document, Assets::new(), date, &mut warnings)?;
        }
        Ok(warnings)
    })
}

fn with_stack<T: Send>(span: &Span, work: impl FnOnce() -> T + Send) -> T {
    thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, || span.in_scope(work))
            .expect("a thread can start")
            .join()
            .unwrap_or_else(|panic| panic::resume_unwind(panic))
    })
}

fn run(
    markdown: &str,
    format: &str,
    date: Timestamp,
    files: &dyn Files,
    config: &Config,
) -> Result<Output, Error> {
    let output = config.renderer(format).ok_or_else(|| {
        let formats = config.formats().join(", ");
        config::wrong("plugins", format!("none writes {format}, only: {formats}"))
    })?;
    let syntax: Vec<_> = config
        .transforms
        .iter()
        .flat_map(|step| &step.program.manifest.syntax)
        .copied()
        .collect();
    let mut warnings = vec![];
    let markdown = markdown.strip_prefix('\u{feff}').unwrap_or(markdown);
    let mut document = info_span!("parse", nodes = Empty).in_scope(|| {
        let document = parse(markdown, &syntax, &mut warnings)?;
        Span::current().record("nodes", count(&document.root));
        Ok::<_, Error>(document)
    })?;
    images::check_names(&document.root)?;
    let created = document.metadata.date.unwrap_or(date);
    let context = Context {
        date: created,
        on_error: config.on_error,
        files,
        syntax: &syntax,
    };
    let mut assets = Assets::new();
    for step in &config.transforms {
        let transform = &step.program;
        info_span!("transform", plugin = transform.name(), nodes = Empty).in_scope(|| {
            apply_transform(
                transform,
                &step.options,
                &context,
                &mut document.root,
                &mut assets,
                &mut warnings,
            )
        })?;
    }
    parse::remove_optional(&mut document.root);
    info_span!("images")
        .in_scope(|| load_images(&mut document.root, files, &mut assets, &mut warnings))?;
    let name = output.program.name();
    let bytes = info_span!("render", plugin = name)
        .in_scope(|| render(output, document, assets, created, &mut warnings))?;
    Ok(Output {
        data: bytes,
        warnings,
    })
}

fn render(
    step: &config::Step,
    Document { root, metadata }: Document,
    assets: Assets,
    date: Timestamp,
    warnings: &mut Vec<Warning>,
) -> Result<Vec<u8>, Error> {
    let name = step.program.name();
    let request = RenderRequest {
        date: date.to_string(),
        format: step.program.manifest.format.clone().unwrap_or_default(),
        options: step.options.clone(),
        document: root,
        metadata: md_export_contract::Metadata {
            title: metadata.title,
            authors: metadata.authors,
            lang: metadata.lang,
        },
        assets,
    };
    let failed = |message| Error::Plugin {
        name: name.into(),
        message,
    };
    let response = step.program.render(&request).map_err(failed)?;
    warnings.extend(response.warnings.into_iter().map(|problem| Warning {
        at: At {
            file: problem.file,
            line: problem.line,
        },
        message: one_line(&problem.message),
    }));
    match response.errors.into_iter().next() {
        Some(Problem {
            option: Some(option),
            message,
            ..
        }) => Err(Error::option(name, &option, one_line(&message))),
        Some(problem) => Err(Error::Render {
            name: name.into(),
            message: one_line(&problem.message),
        }),
        None if response.output.is_empty() => Err(failed("gave neither output nor errors".into())),
        None => Ok(response.output),
    }
}

/// What a plugin says, in one line so that it cannot pass for a message of md-export's own.
fn one_line(message: &str) -> String {
    message.replace(char::is_control, " ")
}

fn count(node: &Node) -> usize {
    1 + node.children().iter().map(count).sum::<usize>()
}

/// Something the reader of the output should know about, that did not stop the conversion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub at: At,
    pub message: String,
}

/// A place in the main document, or in a file that is part of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct At {
    /// `None` for the main document.
    pub file: Option<String>,
    pub line: Option<usize>,
}

impl At {
    pub(crate) fn line(line: usize) -> Self {
        Self {
            file: None,
            line: Some(line),
        }
    }

    pub(crate) fn node(node: &Node) -> Self {
        Self {
            file: node.file().map(Into::into),
            line: Some(node.position.map_or(1, |position| position.start.line)),
        }
    }
}

/// Such as `parts/a.md line 3`, or nothing for the main document as a whole.
impl fmt::Display for At {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let file = self.file.as_deref().map(one_line);
        let line = self.line.map(|line| format!("line {line}"));
        let parts: Vec<_> = file.into_iter().chain(line).collect();
        f.write_str(&parts.join(" "))
    }
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.at != At::default() {
            write!(f, "{}: ", self.at)?;
        }
        f.write_str(&self.message)
    }
}

/// Why a document could not be converted, or a config not used.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{at}: {message}")]
    Document { at: At, message: String },
    /// The plugin itself, not the document.
    #[error("{name}: {message}")]
    Plugin { name: String, message: String },
    /// The renderer could not draw the document.
    #[error("{name}: {message}")]
    Render { name: String, message: String },
    /// The config is not in the format its name says.
    #[error("line {line}: {message}")]
    Syntax { line: usize, message: String },
    #[error("{key}: {message}")]
    Config { key: String, message: String },
    /// Only a trusted config may add plugins, or replace those that came with md-export.
    #[error("{key}: adds a program")]
    Untrusted { key: String },
}

impl Error {
    fn option(plugin: &str, option: &str, message: impl Into<String>) -> Self {
        Self::Config {
            key: format!("plugins.{plugin}.options.{option}"),
            message: message.into(),
        }
    }
}
