//! Runs the config's jobs.

use std::{
    collections::HashSet,
    fs, mem,
    path::{Path, PathBuf},
    rc::Rc,
    slice,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
};

use jiff::Timestamp;
use md_export_core::{
    Config, Directory, Drawn, Error, FileError, Files, Job, JobDocument, Mode, Output, Part,
    Warning, archive,
};
use tracing::{Span, error, info_span, warn};

use crate::{
    Failure,
    config::{Source, shown},
    convert::{creation_date, failed, read as read_text, warn_of, warn_of_others},
    outputs::{check_outputs, each_file, write_all},
    parallel::{Processors, lock},
    progress::{At, Progress},
    report::{Made, Outputs, Report},
    upgrade::newer,
    watch::{self, Noted, paths},
};

/// `watch` has it run again after each change.
pub(crate) fn run(
    name: &str,
    design: Option<&str>,
    set: &[(String, String)],
    config: Option<&Path>,
    watch: bool,
) -> Result<(), Failure> {
    let run = || run_once(name, design, set, config);
    if watch {
        watch::run(run)
    }
    run()
}

fn run_once(
    name: &str,
    design: Option<&str>,
    set: &[(String, String)],
    config: Option<&Path>,
) -> Result<(), Failure> {
    let mut source = Source::find(config)?.with_variables(set);
    let design = design.map(serde_json::Value::from);
    let config = source.read_to_convert(design.as_ref())?;
    let job = config.jobs().iter().find(|job| job.name == name);
    let job = job.ok_or_else(|| {
        let names: Vec<_> = config
            .jobs()
            .iter()
            .map(|job| shown(job.name.as_ref()))
            .collect();
        Failure::Usage(if names.is_empty() {
            format!("no job {name:?}, as the config has none")
        } else {
            format!("no job {name:?}, only: {}", names.join(", "))
        })
    })?;
    Run::new(&source, &config)?.alone(job)
}

/// Runs each job, going on after one that fails. Gives whether there are any.
pub(crate) fn run_all(set: &[(String, String)], config: Option<&Path>) -> Result<bool, Failure> {
    let mut source = Source::find(config)?.with_variables(set);
    let config = source.read_to_convert(None)?;
    let jobs = config.jobs();
    let mut run = Run::new(&source, &config)?;
    if let [job] = jobs {
        return run.alone(job).map(|()| true);
    }
    let mut failures = vec![];
    run.jobs(jobs, false, |failure| {
        error!("{}", failure.message());
        failures.push(failure);
    });
    run.say(jobs.len());
    match failures.first() {
        Some(first) => Err(first.with(format!("{} of {} jobs failed", failures.len(), jobs.len()))),
        None => Ok(!jobs.is_empty()),
    }
}

/// What every job needs.
#[derive(Clone, Copy)]
struct Setting<'a> {
    source: &'a Source,
    config: &'a Config,
    date: Timestamp,
}

struct Run<'a> {
    setting: Setting<'a>,
    /// The files that earlier jobs wrote.
    written: HashSet<PathBuf>,
    report: Report,
    /// How many documents the jobs have.
    files: usize,
    /// Whether an earlier job wrote files and then took them back, which others may have read meanwhile.
    is_unsure: bool,
    processors: Rc<Processors>,
}

impl<'a> Run<'a> {
    fn new(source: &'a Source, config: &'a Config) -> Result<Self, Failure> {
        let report = Report::new();
        let date = creation_date()?;
        Ok(Self {
            setting: Setting {
                source,
                config,
                date,
            },
            written: HashSet::new(),
            report,
            files: 0,
            is_unsure: false,
            processors: Rc::new(Processors::new()),
        })
    }

    /// Runs the only job.
    fn alone(&mut self, job: &Job) -> Result<(), Failure> {
        let result = self.job(job);
        self.say(1);
        result
    }

    fn say(&self, jobs: usize) {
        self.report.say(self.files, jobs);
    }

    fn job(&mut self, job: &Job) -> Result<(), Failure> {
        let mut result = Ok(());
        self.jobs(slice::from_ref(job), true, |failure| result = Err(failure));
        result
    }

    /// Converts the documents of all jobs at the same time, but writes, and says what is wrong, in the order of the jobs. Each job
    /// converts everything before it writes anything.
    ///
    /// A job can use what an earlier one wrote. One that had read such a file, or looked for it, before it was there runs again,
    /// unless `is_alone` says that there is none before it.
    fn jobs(&mut self, jobs: &[Job], is_alone: bool, mut failed: impl FnMut(Failure)) {
        let setting = self.setting;
        let running: Vec<_> = jobs.iter().map(|job| Running::new(job, setting)).collect();
        for Running { job, documents, .. } in &running {
            if let Ok(documents) = documents {
                job.expect(setting.config, documents.len());
            }
        }
        let files = running.iter().flat_map(|running| &running.documents);
        let files = files.map(Vec::len).sum();
        if files > 0 {
            newer::look(setting.source);
        }
        let progress = Progress::start(Some(files));
        let tasks = running.iter().flat_map(|running| {
            let documents = running.documents.iter().flatten().enumerate();
            let documents = documents.map(|(index, document)| (Some(index), size(document)));
            let documents: Vec<_> = documents.collect();
            let all = documents.iter().map(|(_, size)| size).sum();
            let whole = if running.job.mode == Mode::Combined {
                all
            } else {
                0
            };
            let tasks = documents.into_iter().chain([(None, whole)]);
            tasks.map(move |(document, size)| (size, running, document))
        });
        let (sizes, tasks): (Vec<_>, Vec<_>) = tasks
            .map(|(size, running, document)| (size, (running, document)))
            .unzip();
        let mut so_far = SoFar::default();
        let work = |index: usize| {
            let (running, document) = tasks[index];
            let done = running.span().in_scope(|| match document {
                Some(index) => Done::Document(running.document(index)),
                None => Done::Job(running.combine()),
            });
            (running, done)
        };
        let processors = Rc::clone(&self.processors);
        processors.each(&sizes, work, |(running, done)| {
            let shows = is_alone || (self.written.is_empty() && !self.is_unsure);
            let whole = match done {
                Done::Document(done) => return so_far.add(running, done, shows),
                Done::Job(whole) => whole,
            };
            let so_far = mem::take(&mut so_far);
            let span = running.span();
            let result = span.in_scope(|| self.end(running, so_far, whole, shows));
            running.end();
            if let Err(failure) = result {
                failed(failure);
            }
        });
        drop(progress);
    }

    fn end(
        &mut self,
        running: &Running,
        so_far: SoFar,
        whole: Whole,
        is_alone: bool,
    ) -> Result<(), Failure> {
        if !is_alone && (self.is_unsure || running.is_outdated(&so_far.read, &self.written)) {
            return self.job(running.job);
        }
        so_far.messages.iter().for_each(Message::show);
        self.finish(running, so_far, whole)
    }

    /// Writes what the job made.
    fn finish(&mut self, running: &Running, so_far: SoFar, whole: Whole) -> Result<(), Failure> {
        let Running { job, name, .. } = running;
        let documents = match &running.documents {
            Ok(documents) => documents,
            Err(error) => return Err(self.setting.source.failure(error)),
        };
        self.files += documents.len();
        let mut warnings = so_far.warnings;
        if let Some(failure) = so_far.usage {
            return Err(failure);
        }
        if let Some(first) = so_far.failures.first() {
            let (failed, all) = (so_far.failures.len(), documents.len());
            return Err(first.with(format!(
                "{name}: nothing written, as {failed} of {all} documents failed"
            )));
        }
        let mut drawn = so_far.drawn;
        if let Some(whole) = whole {
            let whole = whole.map_err(|error| failed(name, &error, self.setting.source))?;
            warn_of(name, &whole.warnings);
            warnings += whole.warnings.len();
            check_strict(name, job, &whole.warnings)?;
            drawn.push(whole.data);
        }
        let (outputs, more) = self.write(job, name, documents, drawn)?;
        self.report.add(Made {
            name: name.clone(),
            first: documents
                .first()
                .map_or(PathBuf::new(), |document| document.path.clone()),
            files: documents.len(),
            outputs,
            warnings: warnings + more,
        });
        Ok(())
    }

    /// Where they are now, and how many warnings there were.
    fn write(
        &mut self,
        job: &Job,
        name: &str,
        documents: &[JobDocument],
        drawn: Vec<Drawn>,
    ) -> Result<(Outputs, usize), Failure> {
        let source = self.setting.source;
        let output = job.output().map_err(|error| source.failure(&error))?;
        let output = source.base().join(output);
        let folder = match job.mode {
            Mode::Files => output.clone(),
            Mode::Zip | Mode::Combined => output.parent().unwrap_or(Path::new("")).into(),
        };
        let outputs: Vec<PathBuf> = match job.mode {
            Mode::Zip | Mode::Combined => vec![output],
            Mode::Files => documents
                .iter()
                .map(|document| output.join(&document.output))
                .collect(),
        };
        let usage = |message| Failure::Usage(format!("{name}: {message}"));
        let inputs = documents.iter();
        let inputs = inputs
            .filter_map(|document| document.path.canonicalize().ok())
            .collect();
        if job.mode == Mode::Zip {
            check_outputs(&inputs, &self.written, &outputs).map_err(usage)?;
            let names = documents
                .iter()
                .map(|document| document.output.clone().into());
            let (names, files) = each_file(names, drawn).map_err(usage)?;
            let names = names.iter().map(|name| name.to_str().unwrap_or_default());
            let zip = archive(names.zip(files.iter().map(Vec::as_slice)));
            let output = shown(&outputs[0]);
            let zip = zip.map_err(|error| Failure::Document(format!("{output}: {error}")))?;
            self.write_files(&outputs, &[zip])?;
            return Ok((Outputs::of(&outputs, &folder), 0));
        }
        let paged: Vec<_> = drawn
            .iter()
            .zip(&outputs)
            .filter_map(|(drawn, output)| match drawn {
                Drawn::File(_) => None,
                Drawn::Pages(pages) => Some((output.clone(), pages.len())),
            })
            .collect();
        let (outputs, files) = each_file(outputs.into_iter(), drawn).map_err(usage)?;
        check_outputs(&inputs, &self.written, &outputs).map_err(usage)?;
        self.write_files(&outputs, &files)?;
        let is_ours = |other: &Path| {
            let other = other.canonicalize();
            other.is_ok_and(|other| self.written.contains(&other))
        };
        let warnings = paged.iter();
        let warnings = warnings.filter(|(output, count)| warn_of_others(output, *count, is_ours));
        Ok((Outputs::of(&outputs, &folder), warnings.count()))
    }

    fn write_files(&mut self, outputs: &[PathBuf], files: &[Vec<u8>]) -> Result<(), Failure> {
        write_all(outputs, files).inspect_err(|_| self.is_unsure = true)?;
        let written = outputs.iter().filter_map(|path| path.canonicalize().ok());
        self.written.extend(written);
        Ok(())
    }
}

fn name_of(document: &JobDocument) -> String {
    let here = std::env::current_dir().unwrap_or_default();
    let path = &document.path;
    shown(path.strip_prefix(here).unwrap_or(path))
}

/// The bytes of its Markdown.
fn size(document: &JobDocument) -> u64 {
    fs::metadata(&document.path).map_or(0, |file| file.len())
}

/// The combined document, if the job makes one and each part of it worked.
type Whole = Option<Result<Output, Error>>;

type PartSender = Sender<(usize, Part)>;

enum Done {
    Document(Converted),
    Job(Whole),
}

/// What came of a document.
#[derive(Default)]
struct Converted {
    result: Option<Result<Document, Failure>>,
    /// The files that it read or looked for.
    read: Vec<PathBuf>,
}

struct Document {
    name: String,
    /// Unless it is part of a combined one.
    drawn: Option<Drawn>,
    warnings: Vec<Warning>,
}

/// A job whose documents are being converted.
struct Running<'a> {
    job: &'a Job,
    name: String,
    documents: Result<Vec<JobDocument>, Error>,
    setting: Setting<'a>,
    /// For each document of a combined one, what takes it to the thread that combines them.
    senders: Vec<Mutex<Option<PartSender>>>,
    parts: Mutex<Receiver<(usize, Part)>>,
    /// Whether the rest is of no use.
    is_over: AtomicBool,
    /// From when its first document starts.
    span: Mutex<Option<Span>>,
}

impl<'a> Running<'a> {
    fn new(job: &'a Job, setting: Setting<'a>) -> Self {
        let base = setting.source.base();
        let documents = job.find(&base);
        watch::note_job(job, &base, &documents);
        let (sender, parts) = mpsc::channel();
        let each = documents.iter().flatten();
        Self {
            job,
            name: shown(job.name.as_ref()),
            senders: each.map(|_| Mutex::new(Some(sender.clone()))).collect(),
            documents,
            setting,
            parts: Mutex::new(parts),
            is_over: AtomicBool::new(false),
            span: Mutex::new(None),
        }
    }

    fn span(&self) -> Span {
        let mut span = lock(&self.span);
        let span = span.get_or_insert_with(|| info_span!("job", name = self.name));
        span.clone()
    }

    fn end(&self) {
        lock(&self.span).take();
    }

    fn document(&self, index: usize) -> Converted {
        // Gone at the end, whatever happens, as the thread that combines them waits for that.
        let sender = lock(&self.senders[index]).take();
        let document = self.documents.iter().flatten().nth(index);
        let _at = document.map(|document| At::file(&name_of(document)));
        let (Ok(documents), false) = (&self.documents, self.is_over.load(Ordering::Relaxed)) else {
            return Converted::default();
        };
        let mut read = vec![];
        let result = self.convert(documents, index, sender, &mut read);
        if matches!(result, Err(Failure::Usage(_))) {
            // It would be the same for the rest.
            self.is_over.store(true, Ordering::Relaxed);
        }
        Converted {
            result: Some(result),
            read,
        }
    }

    fn convert(
        &self,
        documents: &[JobDocument],
        index: usize,
        sender: Option<PartSender>,
        read: &mut Vec<PathBuf>,
    ) -> Result<Document, Failure> {
        let (job, document) = (self.job, &documents[index]);
        let Setting {
            source,
            config,
            date,
        } = self.setting;
        let _span = info_span!("file", name = shown(&document.path)).entered();
        let from = Input::open(job, document, source, read)?;
        let (name, markdown, files) = (from.name, &from.markdown, &from.files);
        let (drawn, warnings) = if job.mode == Mode::Combined {
            let done = job.prepare(config, document, markdown, files, date);
            let done = done.map(|(part, warnings)| {
                let sender = sender.filter(|_| !job.strict || warnings.is_empty());
                sender.map(|sender| sender.send((index, part)).ok());
                (None, warnings)
            });
            read.append(&mut lock(&files.read));
            done
        } else {
            let done = job.convert(config, documents, index, markdown, files, date);
            read.append(&mut lock(&files.read));
            done.map(|done| (Some(done.data), done.warnings))
        }
        .map_err(|error| failed(&name, &error, source))?;
        Ok(Document {
            name,
            drawn,
            warnings,
        })
    }

    /// Makes one document of the parts, once all are there.
    fn combine(&self) -> Whole {
        let documents = self.documents.as_ref().ok()?;
        if self.job.mode != Mode::Combined {
            return None;
        }
        let mut parts: Vec<_> = lock(&self.parts).iter().collect();
        if parts.len() < documents.len() {
            return None;
        }
        let _at = At::other(format!(
            "making {}",
            shown(self.job.output().unwrap_or_default().as_ref())
        ));
        parts.sort_by_key(|(index, _)| *index);
        let parts = parts.into_iter().map(|(_, part)| part).collect();
        let Setting { config, date, .. } = self.setting;
        Some(self.job.combine(config, parts, date))
    }

    /// Whether what earlier jobs wrote since it started changes what it converts.
    fn is_outdated(&self, read: &[PathBuf], written: &HashSet<PathBuf>) -> bool {
        let documents = paths(&self.documents);
        let mut read = read.iter().chain(&documents);
        // A folder is among them if it was not there.
        let is_new = |path: &Path| {
            let is_folder = path.is_dir();
            written.contains(path)
                || (is_folder && written.iter().any(|file| file.starts_with(path)))
        };
        read.any(|path| path.canonicalize().is_ok_and(|path| is_new(&path)))
            || paths(&self.job.find(&self.setting.source.base())) != documents
    }
}

/// What the documents of a job have come to until now.
#[derive(Default)]
struct SoFar {
    drawn: Vec<Drawn>,
    failures: Vec<Failure>,
    /// The first that would be the same for every document.
    usage: Option<Failure>,
    warnings: usize,
    /// Those still to be shown.
    messages: Vec<Message>,
    read: Vec<PathBuf>,
}

impl SoFar {
    fn add(&mut self, running: &Running, done: Converted, shows: bool) {
        self.read.extend(done.read);
        let Some(result) = done.result.filter(|_| self.usage.is_none()) else {
            return;
        };
        let mut say = |message: Message| {
            if shows {
                running.span().in_scope(|| message.show());
            } else {
                self.messages.push(message);
            }
        };
        let result = result.and_then(|document| {
            let Document { name, warnings, .. } = &document;
            self.warnings += warnings.len();
            for warning in warnings {
                say(Message::Warning(format!("{name}: {warning}")));
            }
            check_strict(name, running.job, warnings)?;
            Ok(document.drawn)
        });
        match result {
            Ok(drawn) => self.drawn.extend(drawn),
            Err(failure @ Failure::Usage(_)) => self.usage = Some(failure),
            Err(failure) => {
                say(Message::Error(failure.message().into()));
                self.failures.push(failure);
            }
        }
    }
}

enum Message {
    Warning(String),
    Error(String),
}

impl Message {
    fn show(&self) {
        match self {
            Self::Warning(message) => warn!("{message}"),
            Self::Error(message) => error!("{message}"),
        }
    }
}

fn check_strict(name: &str, job: &Job, warnings: &[Warning]) -> Result<(), Failure> {
    if job.strict && !warnings.is_empty() {
        let message = "has warnings, which `strict` does not allow";
        return Err(Failure::Document(format!("{name}: {message}")));
    }
    Ok(())
}

/// The files of a document, and which of them it has read or looked for.
struct Recorded {
    files: Noted,
    beside: PathBuf,
    read: Mutex<Vec<PathBuf>>,
}

impl Files for Recorded {
    fn read(&self, path: &str) -> Result<Vec<u8>, FileError> {
        let file = self.files.read(path);
        // On Windows, even looking for some of those outside would send the user's credentials to a server.
        if !matches!(file, Err(FileError::Outside)) {
            lock(&self.read).push(self.beside.join(path));
        }
        file
    }
}

/// One document, and what it needs.
struct Input {
    name: String,
    markdown: String,
    files: Recorded,
}

impl Input {
    /// Adds to `read` what it looked for and is not there.
    fn open(
        job: &Job,
        document: &JobDocument,
        source: &Source,
        read: &mut Vec<PathBuf>,
    ) -> Result<Self, Failure> {
        let path = &document.path;
        let name = name_of(document);
        let markdown =
            read_text(path).map_err(|error| Failure::Document(format!("{name}: {error}")))?;
        let beside = path.parent().unwrap_or(Path::new(""));
        let root = job.image_root.as_ref();
        let root = root.map(|root| source.base().join(root));
        let root = root.as_deref().unwrap_or(beside);
        watch::note(root);
        let files = Directory::new(root, beside).map(Noted).map_err(|error| {
            read.push(root.into());
            Failure::Usage(format!("image root {}: {error}", shown(root)))
        })?;
        Ok(Self {
            name,
            markdown,
            files: Recorded {
                files,
                beside: beside.into(),
                read: Mutex::default(),
            },
        })
    }
}
