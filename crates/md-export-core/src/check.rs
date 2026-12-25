//! Tries plugins out without a document of the user's.

use std::path::Path;

use jiff::Timestamp;
use md_export_contract::PluginKind;
use tracing::info_span;

use crate::{
    Assets, Config, Directory, Error, Files, OnError, Warning, config::Step, parse, render, run,
    transform, with_stack,
};

/// How an enabled plugin did.
#[derive(Debug)]
pub struct Checked {
    pub name: String,
    pub sample: Sample,
    /// Its warnings, or what is wrong with it.
    pub result: Result<Vec<Warning>, Error>,
}

/// What became of the Markdown that a plugin comes with to try it on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sample {
    None,
    /// No renderer works, which is no fault of this plugin.
    Skipped(String),
    Tried(String),
}

/// Has each enabled plugin check its options, and gives their warnings.
///
/// # Errors
/// If a plugin refuses an option, or fails.
///
/// # Panics
/// If the conversion does, or no thread can be started for it.
pub fn check(config: &Config) -> Result<Vec<Warning>, Error> {
    with_stack(&info_span!("check"), || {
        let steps = config.transforms.iter().chain(&config.renderers);
        let warnings: Result<Vec<_>, _> = steps.map(check_options).collect();
        Ok(warnings?.concat())
    })
}

/// Has each enabled plugin check its options and convert its sample, going on after one that fails.
///
/// # Panics
/// If the conversion does, or no thread can be started for it.
#[must_use]
pub fn check_plugins(config: &Config) -> Vec<Checked> {
    with_stack(&info_span!("check"), || {
        let steps = config.transforms.iter().chain(&config.renderers);
        let options: Vec<_> = steps.map(|step| (step, check_options(step))).collect();
        // A plugin that does not work must not make the samples of others fail.
        let broken: Vec<_> = options
            .iter()
            .filter(|(_, result)| result.is_err())
            .map(|(step, _)| step.program.manifest.name.clone())
            .collect();
        let mut working = config.clone();
        working.on_error = OnError::Fail;
        let is_working = |step: &Step| !broken.contains(&step.program.manifest.name);
        working.transforms.retain(is_working);
        working.renderers.retain(is_working);
        let checked = options.into_iter();
        checked
            .map(|(step, result)| check_sample(step, result, &working))
            .collect()
    })
}

fn check_sample(step: &Step, options: Result<Vec<Warning>, Error>, config: &Config) -> Checked {
    let manifest = &step.program.manifest;
    let name = manifest.name.clone();
    let checked = |sample, result| Checked {
        name: name.clone(),
        sample,
        result,
    };
    let (mut warnings, sample) = match (options, &manifest.sample) {
        (Ok(warnings), Some(sample)) => (warnings, sample),
        (result, _) => return checked(Sample::None, result),
    };
    let renderer = match manifest.kind {
        PluginKind::Transform => config.renderers.first(),
        PluginKind::Renderer => Some(step),
    };
    let Some(renderer) = renderer else {
        return checked(Sample::Skipped(sample.clone()), Ok(warnings));
    };
    let result = match convert_sample(step, sample, renderer, config) {
        Ok(more) => {
            warnings.extend(more);
            Ok(warnings)
        }
        Err(error @ Error::Config { .. }) => Err(error),
        Err(error) => Err(Error::Plugin {
            message: match error {
                Error::Plugin {
                    name: at_fault,
                    message,
                } if at_fault == name => format!("{sample}: {message}"),
                _ => format!("{sample}: {error}"),
            },
            name: name.clone(),
        }),
    };
    checked(Sample::Tried(sample.clone()), result)
}

fn check_options(step: &Step) -> Result<Vec<Warning>, Error> {
    if step.program.manifest.kind == PluginKind::Transform {
        return transform::try_options(&step.program, &step.options);
    }
    let mut warnings = vec![];
    let document = parse("", &[], &mut warnings)?;
    let date = Timestamp::UNIX_EPOCH;
    render(step, document, Assets::new(), date, &mut warnings)?;
    Ok(warnings)
}

/// Converts it as a document would be, so that the other plugins see what this one makes of it.
fn convert_sample(
    step: &Step,
    sample: &str,
    renderer: &Step,
    config: &Config,
) -> Result<Vec<Warning>, Error> {
    let name = &step.program.manifest.name;
    let failed = |message: String| Error::Plugin {
        name: name.clone(),
        message,
    };
    let folder = &step.program.folder;
    let beside = folder.join(sample);
    let beside = beside.parent().unwrap_or(Path::new(""));
    let open =
        |base: &Path| Directory::new(folder, base).map_err(|error| failed(error.to_string()));
    let text = open(folder)?.read(sample).map_err(|error| match error {
        crate::FileError::Outside => failed("outside the plugin's directory".into()),
        _ => failed(error.to_string()),
    })?;
    let text = String::from_utf8(text).map_err(|_| failed("not UTF-8 text".into()))?;
    let date = Timestamp::UNIX_EPOCH;
    let output = run(&text, renderer, date, &open(beside)?, config)?;
    let is_transform = step.program.manifest.kind == PluginKind::Transform;
    if is_transform && !output.transforms.contains(name) {
        return Err(failed("holds nothing that the plugin matches".into()));
    }
    Ok(output.warnings)
}
