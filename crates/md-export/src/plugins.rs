use std::{
    io::{self, Write},
    path::Path,
};

use md_export_core::{Checked, Plugin, PluginKind, Sample, check_plugins};
use tracing::{error, warn};

use crate::{
    Failure,
    config::Source,
    install::{How, What, run as install},
};

#[derive(clap::Subcommand)]
pub(crate) enum Command {
    /// Lists every plugin, without starting any
    List,
    /// Starts each enabled plugin, and converts its sample if it has one
    Check,
    /// Downloads the plugins that the config takes from Git repositories, as they are in the lock file beside it
    Install {
        /// Do not ask first
        #[arg(long)]
        yes: bool,
    },
    /// Downloads what each tag and branch in the config leads to now, and changes the lock file
    Update {
        /// Do not ask first
        #[arg(long)]
        yes: bool,
    },
}

pub(crate) fn run(command: &Command, config: Option<&Path>) -> Result<(), Failure> {
    let mut source = Source::find(config)?;
    match command {
        Command::List => print(&list(source.read()?.plugins())),
        Command::Check => {
            let config = source.read_to_convert(None)?;
            report(&source, &check_plugins(&config))
        }
        Command::Install { yes } | Command::Update { yes } => {
            let how = How {
                is_agreed: *yes,
                is_update: matches!(command, Command::Update { .. }),
            };
            install(&source, What::Plugins, how)
        }
    }
}

pub(crate) fn print(text: &str) -> Result<(), Failure> {
    let written = io::stdout().lock().write_all(text.as_bytes());
    let written = written.and_then(|()| io::stdout().flush());
    written.map_err(|error| Failure::Document(format!("stdout: {error}")))
}

fn list(plugins: &[Plugin]) -> String {
    let heading = ["NAME", "KIND", "ENABLED", "PRIORITY", "PURPOSE"].map(String::from);
    let rows = plugins.iter().map(|plugin| {
        let kind = match plugin.kind {
            PluginKind::Transform => "transform",
            PluginKind::Renderer => "renderer",
        };
        let is_enabled = if plugin.enabled { "yes" } else { "no" };
        [
            plugin.name.clone(),
            kind.into(),
            is_enabled.into(),
            plugin.priority.to_string(),
            plugin.purpose.clone(),
        ]
    });
    let rows: Vec<_> = [heading]
        .into_iter()
        .chain(rows)
        .map(|row| row.map(|cell| plain(&cell)))
        .collect();
    let width = |column: usize| rows.iter().map(|row| row[column].chars().count()).max();
    let widths = [0, 1, 2, 3].map(|column| width(column).unwrap_or_default());
    let line = |[name, kind, enabled, priority, purpose]: &[String; 5]| {
        let [a, b, c, d] = widths;
        format!("{name:a$}  {kind:b$}  {enabled:c$}  {priority:d$}  {purpose}\n")
    };
    rows.iter().map(line).collect()
}

/// Text from elsewhere, such as the names of plugins, must not control the terminal.
pub(crate) fn plain(text: &str) -> String {
    text.replace(char::is_control, "?")
}

fn report(source: &Source, plugins: &[Checked]) -> Result<(), Failure> {
    let mut passed = vec![];
    let mut failures = vec![];
    for Checked {
        name,
        sample,
        warnings,
        result,
    } in plugins
    {
        let name = plain(name);
        match (result, sample) {
            (Err(error), _) => failures.push(source.failure(error)),
            (Ok(()), Sample::Tried(sample)) => {
                passed.push(format!("{name}: ok, and converted {}\n", plain(sample)));
            }
            (Ok(()), Sample::Skipped(sample)) => {
                let sample = plain(sample);
                passed.push(format!(
                    "{name}: ok, but {sample} needs a renderer that works\n"
                ));
            }
            (Ok(()), Sample::None) => {
                passed.push(format!("{name}: ok, but has no sample to convert\n"));
            }
        }
        for warning in warnings {
            warn!("{name}: {warning}");
        }
    }
    print(&passed.concat())?;
    let Some(is_config) = failures
        .iter()
        .map(|failure| matches!(failure, Failure::Usage(_)))
        .reduce(|a, b| a && b)
    else {
        return Ok(());
    };
    for failure in &failures {
        error!("{}", failure.message());
    }
    let message = format!(
        "{} of {} enabled plugins failed",
        failures.len(),
        plugins.len()
    );
    Err(if is_config {
        Failure::Usage(message)
    } else {
        Failure::Plugin(message)
    })
}
