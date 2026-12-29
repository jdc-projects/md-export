//! Runs the config's jobs.

use std::{
    collections::HashSet,
    fs, io,
    ops::ControlFlow,
    path::{Path, PathBuf},
};

use jiff::Timestamp;
use md_export_core::{
    Config, Directory, Drawn, Job, JobDocument, Mode, Warning, archive, page_names,
};
use tracing::{error, info_span};

use crate::{
    Failure,
    config::{Source, shown},
    convert::{Earlier, Written, creation_date, failed, warn_of, warn_of_others},
    parallel,
};

pub(crate) fn run(name: &str, design: Option<&str>, config: Option<&Path>) -> Result<(), Failure> {
    let mut source = Source::find(config)?;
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
    Run::new(&source, &config)?.job(job)
}

/// Runs each job, going on after one that fails. Gives whether there are any.
pub(crate) fn run_all(config: Option<&Path>) -> Result<bool, Failure> {
    let mut source = Source::find(config)?;
    let config = source.read_to_convert(None)?;
    let mut run = Run::new(&source, &config)?;
    let jobs = config.jobs();
    if let [job] = jobs {
        return run.job(job).map(|()| true);
    }
    let mut failures = vec![];
    for job in jobs {
        if let Err(failure) = run.job(job) {
            error!("{}", failure.message());
            failures.push(failure);
        }
    }
    match failures.first() {
        Some(first) => Err(first.with(format!("{} of {} jobs failed", failures.len(), jobs.len()))),
        None => Ok(!jobs.is_empty()),
    }
}

struct Run<'a> {
    source: &'a Source,
    config: &'a Config,
    date: Timestamp,
    /// The files that earlier jobs wrote.
    written: HashSet<PathBuf>,
}

impl<'a> Run<'a> {
    fn new(source: &'a Source, config: &'a Config) -> Result<Self, Failure> {
        Ok(Self {
            source,
            config,
            date: creation_date()?,
            written: HashSet::new(),
        })
    }

    /// Converts everything before it writes anything.
    fn job(&mut self, job: &Job) -> Result<(), Failure> {
        let name = shown(job.name.as_ref());
        let _span = info_span!("job", name).entered();
        let base = self.source.base();
        let documents = job.find(&base);
        let documents = documents.map_err(|error| self.source.failure(&error))?;
        let output = base.join(&job.output);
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
        let drawn = match job.mode {
            Mode::Combined => vec![self.combine(job, &name, &documents)?],
            Mode::Zip | Mode::Files => self.convert(job, &name, &documents)?,
        };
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
            return self.write(&outputs, &[zip]);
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
        self.write(&outputs, &files)?;
        for (output, count) in paged {
            warn_of_others(&output, count, |other| {
                other
                    .canonicalize()
                    .is_ok_and(|other| self.written.contains(&other))
            });
        }
        Ok(())
    }

    fn write(&mut self, outputs: &[PathBuf], files: &[Vec<u8>]) -> Result<(), Failure> {
        write_all(outputs, files)?;
        let written = outputs.iter().filter_map(|path| path.canonicalize().ok());
        self.written.extend(written);
        Ok(())
    }

    fn convert(
        &self,
        job: &Job,
        name: &str,
        documents: &[JobDocument],
    ) -> Result<Vec<Drawn>, Failure> {
        each(job, name, documents, |index| {
            let from = Input::open(job, &documents[index], self.source)?;
            let (markdown, files) = (&from.markdown, &from.files);
            let done = job.convert(self.config, documents, index, markdown, files, self.date);
            let done = done.map_err(|error| failed(&from.name, &error, self.source))?;
            Ok((from.name, done.data, done.warnings))
        })
    }

    fn combine(&self, job: &Job, name: &str, documents: &[JobDocument]) -> Result<Drawn, Failure> {
        let parts = each(job, name, documents, |index| {
            let document = &documents[index];
            let from = Input::open(job, document, self.source)?;
            let (markdown, files) = (&from.markdown, &from.files);
            let done = job.prepare(self.config, document, markdown, files, self.date);
            let (part, warnings) = done.map_err(|error| failed(&from.name, &error, self.source))?;
            Ok((from.name, part, warnings))
        })?;
        let whole = job.combine(self.config, parts, self.date);
        let whole = whole.map_err(|error| failed(name, &error, self.source))?;
        warn(name, job, &whole.warnings)?;
        Ok(whole.data)
    }
}

/// Refuses to replace an input, or an output that is as new. `earlier` holds what earlier jobs wrote.
pub(crate) fn check_outputs(
    inputs: &HashSet<PathBuf>,
    earlier: &HashSet<PathBuf>,
    outputs: &[PathBuf],
) -> Result<(), String> {
    let mut seen = HashSet::new();
    for output in outputs {
        let Ok(real) = output.canonicalize() else {
            continue; // not there yet
        };
        let output = shown(output);
        if inputs.contains(&real) {
            return Err(format!("{output} would overwrite itself"));
        }
        if earlier.contains(&real) {
            return Err(format!("{output} is the output of an earlier job"));
        }
        if !seen.insert(real) {
            return Err(format!("{output} is a link to another output"));
        }
    }
    Ok(())
}

/// Each file of what was drawn, and its name, which two cannot share.
fn each_file(
    outputs: impl Iterator<Item = PathBuf>,
    drawn: Vec<Drawn>,
) -> Result<(Vec<PathBuf>, Vec<Vec<u8>>), String> {
    let mut names = vec![];
    let mut files = vec![];
    for (output, drawn) in outputs.zip(drawn) {
        match drawn {
            Drawn::File(file) => {
                names.push(output);
                files.push(file);
            }
            Drawn::Pages(pages) => {
                names.extend(page_names(&output, pages.len()));
                files.extend(pages);
            }
        }
    }
    // Some systems take names in any case as the same.
    let key = |name: &Path| name.to_string_lossy().to_lowercase();
    let mut seen = HashSet::new();
    if let Some(name) = names.iter().find(|name| !seen.insert(key(name))) {
        return Err(format!("two documents would both make {}", shown(name)));
    }
    let folders = names.iter().flat_map(|name| name.ancestors().skip(1));
    match folders
        .into_iter()
        .find(|folder| seen.contains(&key(folder)))
    {
        Some(folder) => Err(format!(
            "{} would be both a file and a directory",
            shown(folder)
        )),
        None => Ok((names, files)),
    }
}

/// Shows the warnings, which fail a strict job.
fn warn(name: &str, job: &Job, warnings: &[Warning]) -> Result<(), Failure> {
    warn_of(name, warnings);
    if job.strict && !warnings.is_empty() {
        let message = "has warnings, which `strict` does not allow";
        return Err(Failure::Document(format!("{name}: {message}")));
    }
    Ok(())
}

/// Does `work` for each document, which gives its name, the result and warnings. Goes on after one that fails, which then
/// fails them all.
fn each<T: Send>(
    job: &Job,
    name: &str,
    documents: &[JobDocument],
    work: impl Fn(usize) -> Result<(String, T, Vec<Warning>), Failure> + Sync,
) -> Result<Vec<T>, Failure> {
    let size = |document: &JobDocument| fs::metadata(&document.path).map_or(0, |file| file.len());
    let sizes: Vec<_> = documents.iter().map(size).collect();
    let mut done = vec![];
    let mut failures = vec![];
    let mut usage = None;
    parallel::each(&sizes, work, |result| {
        let result = result.and_then(|(name, result, warnings)| {
            warn(&name, job, &warnings)?;
            Ok(result)
        });
        match result {
            Ok(result) => done.push(result),
            // It would be the same for the rest.
            Err(failure @ Failure::Usage(_)) => {
                usage = Some(failure);
                return ControlFlow::Break(());
            }
            Err(failure) => {
                error!("{}", failure.message());
                failures.push(failure);
            }
        }
        ControlFlow::Continue(())
    });
    if let Some(failure) = usage {
        return Err(failure);
    }
    if let Some(first) = failures.first() {
        let (failed, all) = (failures.len(), documents.len());
        return Err(first.with(format!(
            "{name}: nothing written, as {failed} of {all} documents failed"
        )));
    }
    Ok(done)
}

/// One document, and what it needs.
struct Input {
    name: String,
    markdown: String,
    files: Directory,
}

impl Input {
    fn open(job: &Job, document: &JobDocument, source: &Source) -> Result<Self, Failure> {
        let path = &document.path;
        let here = std::env::current_dir().unwrap_or_default();
        let name = shown(path.strip_prefix(here).unwrap_or(path));
        let markdown = fs::read_to_string(path)
            .map_err(|error| Failure::Document(format!("{name}: {error}")))?;
        let beside = path.parent().unwrap_or(Path::new(""));
        let root = job.image_root.as_ref();
        let root = root.map(|root| source.base().join(root));
        let root = root.as_deref().unwrap_or(beside);
        let files = Directory::new(root, beside)
            .map_err(|error| Failure::Usage(format!("image root {}: {error}", shown(root))))?;
        Ok(Self {
            name,
            markdown,
            files,
        })
    }
}

/// Replaces no earlier output until all the new ones are on the disk, and puts them back if one cannot be replaced.
pub(crate) fn write_all(outputs: &[PathBuf], data: &[Vec<u8>]) -> Result<(), Failure> {
    let mut made = vec![];
    let mut earlier = vec![];
    let done = replace(outputs, data, &mut made, &mut earlier);
    if done.is_err() {
        earlier.into_iter().rev().for_each(Earlier::restore);
        for folder in made.iter().rev() {
            _ = fs::remove_dir(folder); // unless something else is in it by now
        }
    }
    done
}

fn replace(
    outputs: &[PathBuf],
    data: &[Vec<u8>],
    made: &mut Vec<PathBuf>,
    earlier: &mut Vec<Earlier>,
) -> Result<(), Failure> {
    let fail =
        |output: &Path, error: io::Error| Failure::Document(format!("{}: {error}", shown(output)));
    let mut written = vec![];
    for (output, data) in outputs.iter().zip(data) {
        let folder = output.parent().unwrap_or(Path::new(""));
        let missing = folder.ancestors().take_while(|folder| !folder.exists());
        let missing: Vec<_> = missing.map(Path::to_owned).collect();
        made.extend(missing.into_iter().rev());
        let new = fs::create_dir_all(folder).and_then(|()| Written::new(output, data));
        written.push(new.map_err(|error| fail(output, error))?);
    }
    for (output, written) in outputs.iter().zip(written) {
        let kept = written.earlier().map_err(|error| fail(output, error))?;
        written.finish().map_err(|error| fail(output, error))?;
        earlier.extend(kept);
    }
    Ok(())
}
