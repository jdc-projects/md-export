//! Runs the config's jobs.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

use jiff::Timestamp;
use md_export_core::{Config, Directory, Job, JobDocument, Mode, archive};
use tracing::{error, info_span};

use crate::{
    Failure,
    config::{Source, shown},
    convert::{Earlier, Written, creation_date, failed, warn_of},
};

pub(crate) fn run(name: &str, config: Option<&Path>) -> Result<(), Failure> {
    let source = Source::find(config)?;
    let config = source.read()?;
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
    let source = Source::find(config)?;
    let config: Config = source.read()?;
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
            Mode::Zip => vec![output],
            Mode::Files => documents
                .iter()
                .map(|document| output.join(&document.output))
                .collect(),
        };
        self.check_outputs(&documents, &outputs)
            .map_err(|message| Failure::Usage(format!("{name}: {message}")))?;
        let mut converted = self.convert_all(job, &name, &documents)?;
        if job.mode == Mode::Zip {
            let names = documents.iter().map(|document| &*document.output);
            let files = names.zip(converted.iter().map(Vec::as_slice));
            let zip = archive(files)
                .map_err(|error| Failure::Document(format!("{}: {error}", shown(&outputs[0]))))?;
            converted = vec![zip];
        }
        write(&outputs, &converted)?;
        let written = outputs.iter().filter_map(|path| path.canonicalize().ok());
        self.written.extend(written);
        Ok(())
    }

    /// Refuses to replace an input, or an output that is as new.
    fn check_outputs(&self, documents: &[JobDocument], outputs: &[PathBuf]) -> Result<(), String> {
        let inputs = documents.iter();
        let inputs: HashSet<_> = inputs
            .filter_map(|document| document.path.canonicalize().ok())
            .collect();
        let mut seen = HashSet::new();
        for output in outputs {
            let Ok(real) = output.canonicalize() else {
                continue; // not there yet
            };
            let output = shown(output);
            if inputs.contains(&real) {
                return Err(format!("{output} would overwrite itself"));
            }
            if self.written.contains(&real) {
                return Err(format!("{output} is the output of an earlier job"));
            }
            if !seen.insert(real) {
                return Err(format!("{output} is a link to another output"));
            }
        }
        Ok(())
    }

    fn convert_all(
        &self,
        job: &Job,
        name: &str,
        documents: &[JobDocument],
    ) -> Result<Vec<Vec<u8>>, Failure> {
        let mut converted = vec![];
        let mut failures = vec![];
        for index in 0..documents.len() {
            match self.convert(job, documents, index) {
                Ok(output) => converted.push(output),
                // It would be the same for the rest.
                Err(failure @ Failure::Usage(_)) => return Err(failure),
                Err(failure) => {
                    error!("{}", failure.message());
                    failures.push(failure);
                }
            }
        }
        if let Some(first) = failures.first() {
            let (failed, all) = (failures.len(), documents.len());
            return Err(first.with(format!(
                "{name}: nothing written, as {failed} of {all} documents failed"
            )));
        }
        Ok(converted)
    }

    fn convert(
        &self,
        job: &Job,
        documents: &[JobDocument],
        index: usize,
    ) -> Result<Vec<u8>, Failure> {
        let path = &documents[index].path;
        let here = std::env::current_dir().unwrap_or_default();
        let name = shown(path.strip_prefix(here).unwrap_or(path));
        let wrong = |message: String| Failure::Document(format!("{name}: {message}"));
        let markdown = fs::read_to_string(path).map_err(|error| wrong(error.to_string()))?;
        let beside = path.parent().unwrap_or(Path::new(""));
        let root = job
            .image_root
            .as_ref()
            .map(|root| self.source.base().join(root));
        let root = root.as_deref().unwrap_or(beside);
        let files = Directory::new(root, beside)
            .map_err(|error| Failure::Usage(format!("image root {}: {error}", shown(root))))?;
        let converted = job.convert(self.config, documents, index, &markdown, &files, self.date);
        let converted = converted.map_err(|error| failed(&name, &error, self.source))?;
        warn_of(&name, &converted.warnings);
        if job.strict && !converted.warnings.is_empty() {
            return Err(wrong("has warnings, which `strict` does not allow".into()));
        }
        Ok(converted.data)
    }
}

/// Replaces no earlier output until all the new ones are on the disk, and puts them back if one cannot be replaced.
fn write(outputs: &[PathBuf], data: &[Vec<u8>]) -> Result<(), Failure> {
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
