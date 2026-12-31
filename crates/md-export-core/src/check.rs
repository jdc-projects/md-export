//! Tries plugins out without a document of the user's.

use std::{path::Path, sync::Arc};

use jiff::Timestamp;
use md_export_contract::PluginKind;
use tracing::info_span;

use crate::{
    Assets, Config, Directory, Error, FileError, Files, OnError, Prepared, Source, Warning,
    config::{Step, Steps},
    designs, draw, fonts, one_line, parse, prepare,
    resolution::Pictures,
    transform,
    variables::{Given, Values},
    with_stack,
};

/// How an enabled plugin did.
#[derive(Debug)]
pub struct Checked {
    pub name: String,
    pub sample: Sample,
    pub warnings: Vec<Warning>,
    pub result: Result<(), Error>,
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
        let steps = config
            .steps
            .transforms
            .iter()
            .chain(&config.steps.renderers);
        let design = config.steps.design.as_deref();
        let warnings: Result<Vec<_>, _> = steps.map(|step| check_options(step, design)).collect();
        let mut warnings = warnings?.concat();
        for job in config.jobs() {
            let steps = job.steps(config);
            let design = steps.design.as_deref();
            let steps = steps.transforms.iter().chain(&steps.renderers);
            for step in steps.filter(|step| job.changes(&step.program.manifest.name)) {
                let found = check_options(step, design).map_err(|error| job.own(error))?;
                warnings.extend(found);
            }
        }
        let mut seen = vec![];
        warnings.retain(|warning| {
            let is_new = !seen.contains(warning);
            seen.push(warning.clone());
            is_new
        });
        Ok(warnings)
    })
}

/// Has each enabled plugin check its options and convert its sample, going on after one that fails.
///
/// # Panics
/// If the conversion does, or no thread can be started for it.
#[must_use]
pub fn check_plugins(config: &Config) -> Vec<Checked> {
    with_stack(&info_span!("check"), || {
        let design = config.steps.design.as_ref();
        let renderers = config.steps.renderers.iter();
        let renderers: Vec<_> = renderers
            .map(|step| check_plugin(step, Some(step), design))
            .collect();
        // A broken one would make every transform's sample fail.
        let mut working = config.steps.renderers.iter().zip(&renderers);
        let working = working.find(|(_, checked)| checked.result.is_ok());
        let working = working.map(|(step, _)| step);
        let transforms = config.steps.transforms.iter();
        let transforms = transforms.map(|step| check_plugin(step, working, design));
        transforms
            .collect::<Vec<_>>()
            .into_iter()
            .chain(renderers)
            .collect()
    })
}

fn check_plugin(
    step: &Step,
    renderer: Option<&Step>,
    design: Option<&Arc<designs::Whole>>,
) -> Checked {
    let manifest = &step.program.manifest;
    let name = &manifest.name;
    let mut checked = Checked {
        name: name.clone(),
        sample: Sample::None,
        warnings: vec![],
        result: Ok(()),
    };
    match check_options(step, design.map(|design| &**design)) {
        Ok(warnings) => checked.warnings = warnings,
        Err(error) => {
            checked.result = Err(error);
            return checked;
        }
    }
    let Some(sample) = &manifest.sample else {
        return checked;
    };
    let shown = one_line(sample);
    let Some(renderer) = renderer else {
        checked.sample = Sample::Skipped(shown);
        return checked;
    };
    let mut found = vec![];
    let result = convert_sample(step, sample, renderer, design, &mut found);
    checked.result = result.map_err(|error| match error {
        Error::Config { .. } => error,
        Error::Plugin {
            name: at_fault,
            message,
        } if at_fault == *name => Error::Plugin {
            message: format!("{shown}: {message}"),
            name: at_fault,
        },
        _ => Error::Plugin {
            name: name.clone(),
            message: format!("{shown}: {error}"),
        },
    });
    checked.sample = Sample::Tried(shown);
    // Those about options come again.
    found.retain(|warning| !checked.warnings.contains(warning));
    checked.warnings.extend(found);
    checked
}

fn check_options(step: &Step, design: Option<&designs::Whole>) -> Result<Vec<Warning>, Error> {
    if step.program.manifest.kind == PluginKind::Transform {
        let design = design.and_then(designs::Whole::look);
        return transform::try_options(&step.program, &step.options_in(design), design);
    }
    let mut warnings = vec![];
    let document = parse("", &[], &mut warnings)?;
    let date = Timestamp::UNIX_EPOCH;
    let empty = Prepared {
        document,
        assets: Assets::new(),
        date,
        transforms: vec![],
        variables: Values::new(),
    };
    draw(
        step,
        &Pictures::default(),
        empty,
        vec![],
        design,
        &mut warnings,
    )?;
    Ok(warnings)
}

/// Converts it without the other transforms, as they could fail, or take what this one matches.
fn convert_sample(
    step: &Step,
    sample: &str,
    renderer: &Step,
    design: Option<&Arc<designs::Whole>>,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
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
        FileError::Outside => failed("outside the plugin's directory".into()),
        _ => failed(error.to_string()),
    })?;
    let text = String::from_utf8(text).map_err(|_| failed("not UTF-8 text".into()))?;
    let is_transform = step.program.manifest.kind == PluginKind::Transform;
    let alone = Steps {
        pictures: Pictures::default(),
        on_error: OnError::Fail,
        transforms: is_transform.then(|| step.clone()).into_iter().collect(),
        renderers: vec![],
        design: design.cloned(),
        variables: Given::default(),
    };
    let source = Source {
        markdown: &text,
        date: Timestamp::UNIX_EPOCH,
        stated: None,
        lang: None,
        files: &open(beside)?,
        links: None,
    };
    let prepared = prepare(&source, &alone, renderer, warnings)?;
    let has_work = !prepared.transforms.is_empty();
    fonts::check_located(renderer)?;
    draw(
        renderer,
        &alone.pictures,
        prepared,
        vec![],
        alone.design.as_deref(),
        warnings,
    )?;
    if is_transform && !has_work {
        return Err(failed("holds nothing that the plugin matches".into()));
    }
    Ok(())
}
