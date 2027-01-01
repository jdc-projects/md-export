//! Jobs, each of which converts a set of files.

use std::{
    collections::{BTreeMap, HashMap},
    io::{self, Cursor, Write},
    iter, mem,
    path::{Path, PathBuf},
    sync::Arc,
};

use jiff::Timestamp;
use md_export_contract::{Kind, Node};
use percent_encoding::{percent_decode_str, utf8_percent_encode};
use serde_json::Value;
use tracing::info_span;
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::{
    Config, Document, Error, Files, Metadata, OnError, Output, Part, Prepared, Source, Warning,
    check_design_text,
    combine::combine,
    config::{Steps, Table, default_options, kind, merge, put_over, read_on_error, wrong},
    controls, convert_source, designs, draw,
    find::{Found, Pattern, find},
    fonts,
    format::join,
    one_line,
    parse::{language, not_a_date, not_a_language, timestamp},
    parts::{UNSAFE, is_relative},
    prepare,
    program::Program,
    resolution::{self, Resolution},
    variables::{self, Given, Values},
    with_stack,
};

/// What a job makes of the outputs of its documents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// One archive of them all.
    Zip,
    /// A directory of them.
    Files,
    /// One document of all their text.
    Combined,
}

/// A set of files to convert, with settings of its own.
#[derive(Clone, Debug)]
pub struct Job {
    pub name: String,
    /// As the config has it, perhaps with variables.
    output: String,
    pub mode: Mode,
    /// Relative to where the job's paths start. By default each document's own directory.
    pub image_root: Option<String>,
    /// Whether a warning is an error.
    pub strict: bool,
    pub format: String,
    files: Vec<String>,
    exclude: Vec<String>,
    /// For documents that do not say, as is `lang`.
    date: Option<Timestamp>,
    lang: Option<String>,
    /// The options it sets, by plugin.
    options: Table,
    on_error: Option<OnError>,
    resolution: Option<Resolution>,
    /// Instead of the config's own.
    design: Option<Chosen>,
    /// Those of a combined document.
    title: Option<String>,
    subtitle: Option<String>,
    authors: Vec<String>,
    variables: Values,
    /// All that hold for it, whatever a document says.
    values: Values,
}

/// A job's own design, which may be to have none.
#[derive(Clone, Debug)]
struct Chosen(Option<Arc<designs::Whole>>);

/// One of a job's documents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobDocument {
    pub path: PathBuf,
    /// Below the folder that all of them are in, with `/` between folders.
    pub(crate) name: String,
    /// The names of others that are the same file.
    pub(crate) others: Vec<String>,
    /// As `name`, with the extension of the format.
    pub output: String,
}

/// Everything a job may set. What has no default is null.
fn defaults() -> Table {
    let none = || Value::Null;
    Table::from_iter([
        ("files".into(), Value::Array(vec![])),
        ("exclude".into(), Value::Array(vec![])),
        ("output".into(), none()),
        ("mode".into(), "zip".into()),
        ("format".into(), none()),
        ("title".into(), none()),
        ("subtitle".into(), none()),
        ("author".into(), none()),
        ("image_root".into(), none()),
        ("lang".into(), none()),
        ("date".into(), none()),
        ("strict".into(), false.into()),
        ("on_error".into(), none()),
        ("picture_resolution".into(), none()),
        ("design".into(), none()),
        ("variables".into(), Table::new().into()),
        ("options".into(), Table::new().into()),
    ])
}

/// Checks the jobs in `settings` against what there is to set, and adds their defaults.
pub(crate) fn read(
    settings: &mut Table,
    programs: &BTreeMap<String, Program>,
) -> Result<Vec<(String, Table)>, Error> {
    let mut read = vec![];
    let jobs = settings["jobs"].as_object_mut();
    for (name, value) in jobs.into_iter().flatten() {
        let at = join("jobs", name);
        let mut job = merge(&defaults(), as_table(value, &at)?.clone(), &at)?;
        for (plugin, value) in as_table(&job["options"], "")? {
            let key = join(&format!("{at}.options"), plugin);
            let given = as_table(value, &key)?.clone();
            let program = programs.get(plugin).ok_or_else(|| {
                let names: Vec<_> = programs.keys().map(String::as_str).collect();
                wrong(&key, format!("no such plugin, only: {}", names.join(", ")))
            })?;
            merge(&default_options(&program.manifest), given, &key)?;
        }
        job.retain(|_, value| !value.is_null());
        *value = job.clone().into();
        read.push((name.clone(), job));
    }
    Ok(read)
}

fn as_table<'a>(value: &'a Value, key: &str) -> Result<&'a Table, Error> {
    let message = || format!("expected a table, not {}", kind(value));
    value.as_object().ok_or_else(|| wrong(key, message()))
}

/// Reads the settings of one job.
struct Settings<'a> {
    name: &'a str,
    table: &'a Table,
}

impl Settings<'_> {
    fn date(&self) -> Result<Option<Timestamp>, Error> {
        let date = self.text("date")?;
        let date =
            date.map(|date| timestamp(&date).ok_or_else(|| self.wrong("date", not_a_date(&date))));
        date.transpose()
    }

    fn lang(&self) -> Result<Option<String>, Error> {
        let lang = self.text("lang")?;
        let lang = lang
            .map(|lang| language(&lang).ok_or_else(|| self.wrong("lang", not_a_language(&lang))));
        lang.transpose()
    }

    fn on_error(&self) -> Result<Option<OnError>, Error> {
        let value = self.table.get("on_error");
        let read = value.map(|value| read_on_error(value, &self.key("on_error")));
        read.transpose()
    }

    fn resolution(&self) -> Result<Option<Resolution>, Error> {
        let value = self.table.get("picture_resolution");
        let read = value.map(|value| resolution::read(value, &self.key("picture_resolution")));
        read.transpose()
    }

    fn output(&self) -> Result<(Mode, String), Error> {
        let output = self.text("output")?;
        let output = output.ok_or_else(|| self.wrong("output", "needed: where to write"))?;
        let extension = Path::new(&output).extension();
        let is_zip = extension.is_some_and(|name| name.eq_ignore_ascii_case("zip"));
        match self.table["mode"].as_str() {
            Some("files") => Ok((Mode::Files, output)),
            Some("combined") => Ok((Mode::Combined, output)),
            Some("zip") if is_zip => Ok((Mode::Zip, output)),
            Some("zip") => Err(self.wrong(
                "output",
                "must end in .zip, unless `mode` is \"files\" or \"combined\"",
            )),
            _ => Err(self.wrong("mode", "must be \"zip\", \"files\" or \"combined\"")),
        }
    }

    fn format(&self, mode: Mode, output: &str, config: &Config) -> Result<String, Error> {
        let given = self.text("format")?;
        let extension = Path::new(output).extension();
        let extension = extension.filter(|_| mode == Mode::Combined);
        let format = match (&given, extension) {
            (Some(wanted), _) => config
                .format(wanted)
                .map_err(|message| self.wrong("format", message))?,
            (None, Some(extension)) => {
                let extension = extension.to_string_lossy();
                config
                    .format(&extension)
                    .map_err(|message| self.wrong("output", message))?
            }
            (None, None) => config
                .default_format()
                .ok_or_else(|| self.wrong("format", "no plugin writes any"))?,
        };
        let renderer = &config.steps.renderer(format)?.program.manifest;
        if mode == Mode::Combined && !renderer.combined {
            let message = format!("{} cannot combine documents", renderer.name);
            return Err(self.wrong("mode", message));
        }
        Ok(format.into())
    }

    fn only_combined<T>(&self, mode: Mode, name: &str, value: T) -> Result<T, Error> {
        if mode != Mode::Combined && self.table.contains_key(name) {
            return Err(self.wrong(name, "only for `mode` \"combined\""));
        }
        Ok(value)
    }

    fn authors(&self) -> Result<Vec<String>, Error> {
        match self.table.get("author") {
            Some(Value::Array(authors)) => {
                let texts = authors.iter().map(|author| author.as_str().map(Into::into));
                let texts: Option<_> = texts.collect();
                texts.ok_or_else(|| self.wrong("author", "expected strings"))
            }
            _ => Ok(self.text("author")?.into_iter().collect()),
        }
    }

    fn text(&self, name: &str) -> Result<Option<String>, Error> {
        match self.table.get(name) {
            None => Ok(None),
            Some(Value::String(text)) if !text.is_empty() => Ok(Some(text.clone())),
            Some(Value::String(_)) => Err(self.wrong(name, "must not be empty")),
            Some(other) => Err(self.wrong(name, format!("expected a string, not {}", kind(other)))),
        }
    }

    fn patterns(&self, name: &str) -> Result<Vec<String>, Error> {
        let given = self.table[name].as_array().into_iter().flatten();
        let read = given.map(|value| {
            let message = || format!("expected strings, not {}", kind(value));
            let pattern = value.as_str().ok_or_else(|| self.wrong(name, message()))?;
            Pattern::new(Path::new(""), pattern)
                .map_err(|message| self.wrong(name, format!("{pattern:?}: {message}")))?;
            Ok(pattern.to_owned())
        });
        read.collect()
    }

    fn wrong(&self, name: &str, message: impl Into<String>) -> Error {
        wrong(&self.key(name), message)
    }

    fn key(&self, name: &str) -> String {
        format!("{}.{name}", join("jobs", self.name))
    }
}

impl Job {
    /// Reads one that `config` has, whose keys and types are right.
    pub(crate) fn new(
        name: String,
        table: &Table,
        config: &Config,
        folder: &Path,
    ) -> Result<Self, Error> {
        let settings = Settings { name: &name, table };
        let files = settings.patterns("files")?;
        if files.is_empty() {
            return Err(settings.wrong("files", "needed: the files to convert"));
        }
        let (mode, output) = settings.output()?;
        let format = settings.format(mode, &output, config)?;
        let variables = variables::read(&table["variables"], &settings.key("variables"))?;
        let given = Given {
            job: variables.clone(),
            ..config.steps.variables.clone()
        };
        Ok(Self {
            output,
            mode,
            image_root: settings.text("image_root")?,
            strict: table["strict"] == true,
            format,
            title: settings.only_combined(mode, "title", settings.text("title")?)?,
            subtitle: settings.only_combined(mode, "subtitle", settings.text("subtitle")?)?,
            authors: settings.only_combined(mode, "author", settings.authors()?)?,
            files,
            exclude: settings.patterns("exclude")?,
            date: settings.date()?,
            lang: settings.lang()?,
            options: as_table(&table["options"], "")?.clone(),
            on_error: settings.on_error()?,
            resolution: settings.resolution()?,
            design: match table.get("design") {
                Some(given) => {
                    let design = config.read_design(given, &settings.key("design"), folder)?;
                    Some(Chosen(design))
                }
                None => None,
            },
            variables,
            values: given.alone(),
            name,
        })
    }

    /// Where to write, relative to where the job's paths start.
    ///
    /// # Errors
    /// If it has a variable without a value, or with one that is not part of a name.
    pub fn output(&self) -> Result<String, Error> {
        variables::fill_path(&self.output, &self.values).map_err(|it| self.wrong("output", it))
    }

    /// Whether each variable in its settings has a value.
    ///
    /// # Errors
    /// If a variable has no value, or one that does not fit.
    pub fn check_variables(&self) -> Result<(), Error> {
        self.output()?;
        self.said().map(drop)
    }

    /// What a combined document says of itself.
    fn said(&self) -> Result<Metadata, Error> {
        let fill = |setting: &str, text: &String| {
            variables::fill_text(text, &self.values).map_err(|it| self.wrong(setting, it))
        };
        let title = self.title.as_ref().map(|title| fill("title", title));
        let subtitle = self.subtitle.as_ref().map(|text| fill("subtitle", text));
        let authors = self.authors.iter().map(|author| fill("author", author));
        Ok(Metadata {
            title: title.transpose()?,
            subtitle: subtitle.transpose()?,
            authors: authors.collect::<Result<_, _>>()?,
            variables: Values::new(),
            lang: self.lang.clone(),
            date: self.date,
        })
    }

    fn wrong(&self, setting: &str, message: String) -> Error {
        let job = join("jobs", &self.name);
        wrong(&format!("{job}.{setting}"), message)
    }

    /// Its own, if it does not look as the config says.
    pub(crate) fn design(&self) -> Option<&Arc<designs::Whole>> {
        self.design.as_ref()?.0.as_ref()
    }

    /// The plugins of `config`, with the job's settings over their own.
    pub(crate) fn steps(&self, config: &Config) -> Steps {
        let mut steps = config.steps.clone();
        if let Some(on_error) = self.on_error {
            steps.on_error = on_error;
        }
        if let Some(resolution) = self.resolution {
            steps.pictures.resolution = resolution;
        }
        steps.variables.job.clone_from(&self.variables);
        if let Some(Chosen(design)) = &self.design {
            steps.design.clone_from(design);
        }
        for step in steps.transforms.iter_mut().chain(&mut steps.renderers) {
            let given = self.options.get(&step.program.manifest.name);
            if let (Some(Value::Object(given)), Value::Object(options)) = (given, &mut step.options)
            {
                *options = put_over(mem::take(options), given.clone());
                step.set.extend(given.keys().cloned());
            }
        }
        steps
    }

    /// Its documents in order, each once. Relative paths start in `base`.
    ///
    /// # Errors
    /// If a pattern matches no file, two documents would have the same output, or as [`output`](Self::output).
    pub fn find(&self, base: &Path) -> Result<Vec<JobDocument>, Error> {
        self.check_variables()?; // sooner than when all is converted
        let key = format!("{}.files", join("jobs", &self.name));
        // Names may hold anything, such as a line that looks like another message.
        let fail = |message: String| wrong(&key, one_line(&message));
        let mut documents: Vec<JobDocument> = vec![];
        let mut outputs = HashMap::new();
        for Found { path, name, others } in find(base, &self.files, &self.exclude).map_err(fail)? {
            if name.contains('\\') {
                return Err(fail(format!("{name}: its name has a backslash")));
            }
            let output = with_extension(&name, &self.format);
            // Many file systems take no notice of case.
            if self.mode == Mode::Combined {
                // It has only the job's own output.
            } else if let Some(other) = outputs.insert(output.to_lowercase(), name.clone()) {
                return Err(fail(format!("{other} and {name} would both be {output}")));
            }
            documents.push(JobDocument {
                path,
                name,
                others,
                output,
            });
        }
        for document in &documents {
            let output = document.output.to_lowercase();
            let mut folders = output.match_indices('/').map(|(end, _)| &output[..end]);
            if let Some(other) = folders.find_map(|folder| outputs.get(folder)) {
                let name = &document.name;
                let message = format!("the output of {other} is a directory of that of {name}");
                return Err(fail(message));
            }
        }
        Ok(documents)
    }

    /// Says that so many of its documents will be converted, before the first is, so that no plugin runs on for nothing. Of a caller
    /// who does not say, they all wait for more.
    pub fn expect(&self, config: &Config, documents: usize) {
        let files = match self.mode {
            Mode::Combined => 1,
            Mode::Files | Mode::Zip => documents,
        };
        config.steps.expect(&self.format, documents, files);
    }

    /// Converts `documents[index]`, whose links to the others lead to their outputs. `date` is for one that has none, if
    /// the job has none either.
    ///
    /// # Errors
    /// As [`convert`](crate::convert).
    ///
    /// # Panics
    /// As [`convert`](crate::convert).
    pub fn convert(
        &self,
        config: &Config,
        documents: &[JobDocument],
        index: usize,
        markdown: &str,
        files: &(dyn Files + Sync),
        date: Timestamp,
    ) -> Result<Output, Error> {
        let source = Source {
            markdown,
            date: self.date.unwrap_or(date),
            stated: self.date,
            lang: self.lang.as_deref(),
            files,
            links: Some(Links::new(documents, &documents[index].name)),
        };
        convert_source(&source, &self.format, &self.steps(config)).map_err(|error| self.own(error))
    }

    /// Does all but draw `document`, for [`combine`](Self::combine), and gives its warnings.
    ///
    /// # Errors
    /// As [`convert`](crate::convert).
    ///
    /// # Panics
    /// As [`convert`](crate::convert).
    pub fn prepare(
        &self,
        config: &Config,
        document: &JobDocument,
        markdown: &str,
        files: &(dyn Files + Sync),
        date: Timestamp,
    ) -> Result<(Part, Vec<Warning>), Error> {
        let source = Source {
            markdown,
            date: self.date.unwrap_or(date),
            stated: self.date,
            lang: self.lang.as_deref(),
            files,
            links: None,
        };
        with_stack(&info_span!("prepare", document = document.name), || {
            let mut warnings = vec![];
            let steps = self.steps(config);
            let renderer = steps.renderer(&self.format)?;
            let prepared = prepare(&source, &steps, renderer, &mut warnings);
            let prepared = prepared.map_err(|error| self.own(error))?;
            let part = Part {
                name: document.name.clone(),
                others: document.others.clone(),
                prepared,
            };
            Ok((part, warnings))
        })
    }

    /// Makes one document of `parts`, whose links to each other lead to their places in it.
    ///
    /// # Errors
    /// As [`convert`](crate::convert).
    ///
    /// # Panics
    /// As [`convert`](crate::convert).
    pub fn combine(
        &self,
        config: &Config,
        parts: Vec<Part>,
        date: Timestamp,
    ) -> Result<Output, Error> {
        with_stack(&info_span!("combine"), || {
            let mut warnings = vec![];
            let steps = self.steps(config);
            let renderer = steps.renderer(&self.format)?;
            let (root, assets, starts) = combine(parts, &mut warnings);
            let metadata = self.said()?;
            check_design_text(&steps, &self.values, &mut warnings)
                .map_err(|error| self.own(error))?;
            let mut variables = self.values.clone();
            controls::clean_all(variables.values_mut());
            let whole = Prepared {
                document: Document { root, metadata },
                assets,
                date: self.date.unwrap_or(date),
                transforms: vec![],
                variables,
            };
            let whole_design = steps.design.as_deref();
            let drawn = fonts::check_located(renderer).and_then(|()| {
                draw(
                    renderer,
                    &steps.pictures,
                    whole,
                    starts,
                    whole_design,
                    &mut warnings,
                )
            });
            Ok(Output {
                data: drawn.map_err(|error| self.own(error))?,
                warnings,
            })
        })
    }

    /// Whether it changes how this plugin is asked.
    pub(crate) fn changes(&self, plugin: &str) -> bool {
        self.options.contains_key(plugin) || self.design.is_some()
    }

    /// Names the job in an error about an option that it sets.
    pub(crate) fn own(&self, error: Error) -> Error {
        let Error::Config { key, message } = &error else {
            return error;
        };
        let at = join("jobs", &self.name);
        if key == "design" && self.design.is_some() {
            return wrong(&format!("{at}.design"), message);
        }
        for (plugin, options) in &self.options {
            let rest = key.strip_prefix(&format!("{}.options.", join("plugins", plugin)));
            if let Some(rest) = rest
                && has(options, rest)
            {
                let key = join(&format!("{at}.options"), plugin);
                return wrong(&format!("{key}.{rest}"), message);
            }
        }
        error
    }
}

/// Whether `key`, which is dotted, is in `options` or is of something in them.
fn has(options: &Value, key: &str) -> bool {
    let mut at = options;
    for name in key.split('.') {
        match at {
            Value::Object(table) => match table.get(name) {
                Some(inside) => at = inside,
                None => return false,
            },
            _ => return true,
        }
    }
    true
}

/// Where the links of one document to others in its job lead.
pub(crate) struct Links<'a> {
    /// Those of the documents, by their names.
    outputs: HashMap<&'a str, &'a str>,
    /// The folder of this document, empty or ending in `/`.
    folder: &'a str,
}

impl<'a> Links<'a> {
    fn new(documents: &'a [JobDocument], name: &'a str) -> Self {
        let outputs = documents.iter();
        Self {
            outputs: outputs
                .flat_map(|document| {
                    let names = iter::once(&document.name).chain(&document.others);
                    names.map(|name| (&**name, &*document.output))
                })
                .collect(),
            folder: folder_of(name),
        }
    }

    pub(crate) fn follow(&self, node: &mut Node) {
        if let Kind::Link { url, .. } = &mut node.kind
            && let Some(changed) = self.output(url)
        {
            *url = changed;
        }
        for child in node.children_mut().into_iter().flatten() {
            self.follow(child);
        }
    }

    fn output(&self, url: &str) -> Option<String> {
        if !is_relative(url) {
            return None;
        }
        let (path, rest) = url.split_at(url.find(['?', '#']).unwrap_or(url.len()));
        let decoded = percent_decode_str(path).decode_utf8().ok()?;
        let name = resolve(self.folder, &decoded)?;
        let output = self.outputs.get(&*name)?;
        let folder = folder_of(&decoded);
        // Outputs keep the folders, so only the name differs, unless this is another name for the document.
        let output = if folder_of(&name) == folder_of(output) {
            format!("{folder}{}", file_name(output))
        } else {
            let up = "../".repeat(self.folder.matches('/').count());
            format!("{up}{output}")
        };
        Some(format!("{}{rest}", utf8_percent_encode(&output, UNSAFE)))
    }
}

pub(crate) fn folder_of(path: &str) -> &str {
    &path[..path.len() - file_name(path).len()]
}

pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn with_extension(name: &str, extension: &str) -> String {
    let folder = folder_of(name);
    let file = Path::new(file_name(name)).with_extension(extension);
    format!("{folder}{}", file.display())
}

/// Follows `path` from `folder`, unless it leaves the folder that all the documents are in.
pub(crate) fn resolve(folder: &str, path: &str) -> Option<String> {
    if path.ends_with('/') {
        return None; // a directory
    }
    let mut parts: Vec<_> = folder.split_terminator('/').collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => _ = parts.pop()?,
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Puts files in a zip archive, which has the same bytes each time.
///
/// # Errors
/// If it would be too large for one.
pub fn archive<'a>(files: impl Iterator<Item = (&'a str, &'a [u8])>) -> io::Result<Vec<u8>> {
    info_span!("archive").in_scope(|| {
        // The time of each file is the earliest there is.
        let options = SimpleFileOptions::default()
            .last_modified_time(zip::DateTime::default())
            .unix_permissions(0o644);
        let mut archive = ZipWriter::new(Cursor::new(vec![]));
        for (name, data) in files {
            archive.start_file(name, options)?;
            archive.write_all(data)?;
        }
        Ok(archive.finish()?.into_inner())
    })
}
