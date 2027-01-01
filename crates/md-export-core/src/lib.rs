//! Converts Markdown documents. Never prints, exits or reads arguments. Uses the environment only to pass it on to
//! plugins, and the clock only for time limits.

mod boxes;
mod captions;
mod check;
mod code;
mod colours;
mod combine;
mod config;
mod contents;
mod controls;
mod counts;
mod designs;
mod files;
mod find;
mod fonts;
mod format;
mod frame;
mod git;
mod headings;
mod html;
mod images;
mod jobs;
mod limits;
mod notes;
mod numbers;
mod pages;
mod parse;
mod parts;
mod program;
mod raster;
mod resolution;
mod running;
mod series;
mod svg;
mod transform;
mod variables;
mod worker;

use std::{
    fmt, panic,
    path::{Path, PathBuf},
    thread,
};

use jiff::Timestamp;
use md_export_contract::{Design, Node, Problem, RenderRequest, Syntax};
use tracing::{Span, field::Empty, info_span};

use config::Steps;
use variables::{Filler, Values, mark_escapes};

pub use check::{Checked, Sample, check, check_plugins};
pub use combine::Part;
pub use config::{
    Allowed, Config, DesignNeeds, GitPlugin, Installed, Locate, Plugin, design_needs, git_plugins,
};
pub use designs::{NamedDesign, is_path as is_design_path};
pub use files::{Directory, FileError, Files, Listener};
pub use fonts::{LocateFont, fonts};
pub use format::SettingsFormat;
pub use git::{GitFolder, GitSource, LocateDesign};
pub use images::{Assets, load as load_images};
pub use jobs::{Job, JobDocument, Mode, archive};
pub use md_export_contract::{Drawn, FontFile, FontStyle, PluginKind};
pub use parse::{Document, Metadata, parse};
pub use program::{MANIFESTS, read_manifest};
pub use running::lead_if_asked;
pub use transform::{Context, OnError, Transform, apply as apply_transform};

/// Enough for the deepest document allowed. The main thread on Windows has only 1 MB.
const STACK: usize = 32 << 20;

/// A document that is ready to be drawn.
struct Prepared {
    document: Document,
    assets: Assets,
    date: Timestamp,
    /// The transforms that had something to do.
    transforms: Vec<String>,
    variables: Values,
}

#[derive(Debug)]
pub struct Output {
    pub data: Drawn,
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
    let source = Source {
        markdown,
        date,
        stated: None,
        lang: None,
        files,
        links: None,
    };
    convert_source(&source, format, &config.steps)
}

/// A document to convert, and what it needs from outside.
struct Source<'a> {
    markdown: &'a str,
    /// For a document that does not say, as is `lang`.
    date: Timestamp,
    /// That of the job, if it has one.
    stated: Option<Timestamp>,
    lang: Option<&'a str>,
    files: &'a (dyn Files + Sync),
    /// Where links to other documents of the same job lead.
    links: Option<jobs::Links<'a>>,
}

fn convert_source(source: &Source, format: &str, steps: &Steps) -> Result<Output, Error> {
    with_stack(&info_span!("convert", ?format), || {
        let renderer = steps.renderer(format)?;
        let mut warnings = vec![];
        let prepared = prepare(source, steps, renderer, &mut warnings)?;
        check_design_text(steps, &prepared.variables, &mut warnings)?;
        fonts::check_located(renderer)?;
        let data = draw(
            renderer,
            &steps.pictures,
            prepared,
            vec![],
            steps.design.as_deref(),
            &mut warnings,
        )?;
        Ok(Output { data, warnings })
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

/// Whether all variables in the headers and footers have a value.
fn check_design_text(
    steps: &Steps,
    values: &Values,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    let names = steps.design.iter().flat_map(|it| it.frame.variables());
    for name in names.filter(|name| !values.contains_key(*name)) {
        let message = variables::no_value(name, values);
        let message = if frame::has_field(name) {
            format!("{message}; the document's own is {{{name}}}")
        } else {
            message
        };
        if steps.on_error == OnError::Fail {
            return Err(config::wrong("design", message));
        }
        warnings.push(Warning {
            at: At::default(),
            message: format!("design: {message}"),
        });
    }
    Ok(())
}

/// Does all but draw the document, with images as `renderer` takes them.
fn prepare(
    source: &Source,
    steps: &Steps,
    renderer: &config::Step,
    warnings: &mut Vec<Warning>,
) -> Result<Prepared, Error> {
    let (markdown, files) = (source.markdown, source.files);
    let syntax: Vec<_> = steps
        .transforms
        .iter()
        .flat_map(|step| &step.program.manifest.syntax)
        .copied()
        .collect();
    let markdown = markdown.strip_prefix('\u{feff}').unwrap_or(markdown);
    let markdown = &markdown.replace('\0', "\u{fffd}"); // as CommonMark asks for
    let (mut document, mut variables) = info_span!("parse", nodes = Empty).in_scope(|| {
        let read = read_filled(markdown, &syntax, steps, warnings)?;
        Span::current().record("nodes", count(&read.0.root));
        Ok::<_, Error>(read)
    })?;
    // Also after each transform, and in `draw` for what the config says.
    document = controls::cleaned(document);
    controls::clean_all(variables.values_mut()); // for headers
    images::check_names(&document.root)?;
    let created = document.metadata.date.unwrap_or(source.date);
    document.metadata.date = document.metadata.date.or(source.stated);
    if document.metadata.lang.is_none() {
        document.metadata.lang = source.lang.map(Into::into);
    }
    let context = Context {
        date: created,
        on_error: steps.on_error,
        files,
        syntax: &syntax,
        variables: &variables,
        design: steps.look(),
    };
    let (mut assets, transforms) = transform_all(steps, &context, &mut document.root, warnings)?;
    parse::remove_optional(&mut document.root);
    // Those of pictures that transforms made.
    captions::find(&mut document.root, &[], warnings);
    limits::check(&document.root, limits::TRANSFORMED_DEPTH)
        .map_err(|(at, message)| Error::Document { at, message })?;
    pages::settle(&mut document.root, warnings);
    captions::settle(&mut document.root, steps.look());
    boxes::follow_names(&mut document.root, steps.look());
    boxes::settle_flow(&mut document.root);
    boxes::separate_columns(&mut document.root);
    let manifest = &renderer.program.manifest;
    captions::simplify(&mut document.root, manifest);
    boxes::simplify(&mut document.root, manifest);
    if !manifest.is_drawing(md_export_contract::Part::Page) {
        contents::without_pages(&mut document.root);
    }
    if let Some(links) = &source.links {
        links.follow(&mut document.root);
    }
    let takes = &renderer.program.manifest.images;
    info_span!("images")
        .in_scope(|| load_images(&mut document.root, files, takes, &mut assets, warnings))?;
    Ok(Prepared {
        document,
        assets,
        date: created,
        transforms,
        variables,
    })
}

/// Gives the document with the values of variables in it, and those.
fn read_filled(
    markdown: &str,
    syntax: &[Syntax],
    steps: &Steps,
    warnings: &mut Vec<Warning>,
) -> Result<(Document, Values), Error> {
    let may_have_own = markdown.starts_with("---") && markdown.contains("variables");
    let has_some = may_have_own || !steps.variables.alone().is_empty();
    let marked = has_some.then(|| mark_escapes(markdown));
    let (markdown, mark) = marked
        .as_ref()
        .map_or((markdown, None), |(text, mark)| (text, Some(*mark)));
    let mut document = parse::parse_marked(markdown, syntax, mark, warnings)?;
    let own = std::mem::take(&mut document.metadata.variables);
    let values = steps.variables.with(own);
    if let Some(mark) = mark {
        let known = warnings.len();
        let mut filler = Filler {
            values: Some(&values).filter(|values| !values.is_empty()),
            on_error: steps.on_error,
            mark,
            warnings,
        };
        let metadata = &mut document.metadata;
        let titles = metadata.title.iter_mut().chain(&mut metadata.subtitle);
        for text in titles.chain(&mut metadata.authors) {
            filler.metadata(text)?;
        }
        filler.fill(&mut document.root)?;
        warnings[known..].sort_by_key(|warning| warning.at.line);
    }
    Ok((document, values))
}

/// Gives the pictures, and the names of the transforms that had something to do.
fn transform_all(
    steps: &Steps,
    context: &Context<'_>,
    root: &mut Node,
    warnings: &mut Vec<Warning>,
) -> Result<(Assets, Vec<String>), Error> {
    let mut assets = Assets::new();
    let mut names = headings::Names::default();
    names.give(root, &assets);
    let mut transforms = vec![];
    let under_way = steps.transforms.iter().map(|step| step.program.start());
    let under_way: Vec<_> = under_way.collect(); // each until the document is past it
    for (step, _under_way) in steps.transforms.iter().zip(under_way) {
        let transform = &step.program;
        let had_work =
            info_span!("transform", plugin = transform.name(), nodes = Empty).in_scope(|| {
                apply_transform(
                    transform,
                    &step.options_in(context.design),
                    context,
                    root,
                    &mut assets,
                    warnings,
                )
            })?;
        if had_work {
            controls::clean(root);
            names.give(root, &assets);
            counts::fill(root); // for the transforms after it
            transforms.push(transform.name().into());
        }
    }
    headings::follow_texts(root, &assets);
    Ok((assets, transforms))
}

/// `parts` is where each document starts, if it is several combined.
fn draw(
    step: &config::Step,
    pictures: &resolution::Pictures,
    prepared: Prepared,
    mut parts: Vec<usize>,
    whole: Option<&designs::Whole>,
    warnings: &mut Vec<Warning>,
) -> Result<Drawn, Error> {
    let name = step.program.name();
    let _span = info_span!("render", plugin = name).entered();
    let design = whole.and_then(designs::Whole::look);
    let Document { mut root, metadata } = controls::cleaned(prepared.document);
    let mut assets = prepared.assets;
    counts::fill(&mut root);
    counts::check(&root, warnings);
    contents::add(step, &mut root, &assets, &mut parts);
    let manifest = &step.program.manifest;
    numbers::settle(&mut root, &assets, design, manifest);
    let options = step.options_in(design);
    // Last, so that neither the list of contents nor the numbers have what is around the document.
    let mut document = frame::Whole {
        root: &mut root,
        parts: &mut parts,
        assets: &mut assets,
        metadata: &metadata,
        variables: &prepared.variables,
    };
    let plain = frame::Frame::default(); // a subtitle needs no design
    let frame = whole.map_or(&plain, |whole| &whole.frame);
    let [header, footer] = frame.put_around(&mut document, manifest, &options);
    notes::arrange(&mut root, &mut parts);
    pages::settle_first(&mut root, &parts);
    info_span!("resolution").in_scope(|| {
        pictures.limit(&mut root, [header.as_ref(), footer.as_ref()], &mut assets);
    });
    let code_colours = code::colour(&mut root, manifest);
    let request = RenderRequest {
        date: prepared.date.to_string(),
        format: step.program.manifest.format.clone().unwrap_or_default(),
        options,
        document: root,
        parts,
        metadata: md_export_contract::Metadata {
            title: metadata.title,
            authors: metadata.authors,
            lang: metadata.lang,
        },
        assets,
        fonts: step.fonts.clone(),
        design: design.cloned(),
        header,
        code_colours,
        footer,
    };
    let failed = |message| Error::Plugin {
        name: name.into(),
        message,
    };
    let response = step.program.render(request).map_err(failed)?;
    warnings.extend(response.warnings.iter().map(|problem| Warning {
        at: place(problem),
        message: one_line(&problem.message),
    }));
    match response.errors.first() {
        Some(problem) => Err(drawing_failed(step, problem, design)),
        None => response.drawn().map_err(failed),
    }
}

fn drawing_failed(step: &config::Step, problem: &Problem, design: Option<&Design>) -> Error {
    let name = step.program.name();
    let message = one_line(&problem.message);
    let at = place(problem);
    if let Some(option) = &problem.option {
        step.wrong_option(option, message, design)
    } else if at != At::default() {
        Error::Document {
            at,
            message: format!("{name}: {message}"),
        }
    } else {
        Error::Render {
            name: name.into(),
            message,
        }
    }
}

fn place(problem: &Problem) -> At {
    At {
        file: problem.file.clone(),
        line: problem.line,
    }
}

/// The file of each page of what would be `output`, such as `report-01.png` of ten.
#[must_use]
pub fn page_names(output: &Path, count: usize) -> Vec<PathBuf> {
    let digits = count.to_string().len();
    (1..=count)
        .map(|page| page_name(output, page, digits))
        .collect()
}

/// `page` is written with at least so many `digits`.
#[must_use]
pub fn page_name(output: &Path, page: usize, digits: usize) -> PathBuf {
    let mut name = output.with_extension("").into_os_string();
    name.push(format!("-{page:0digits$}"));
    if let Some(extension) = output.extension() {
        name.push(".");
        name.push(extension);
    }
    name.into()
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
