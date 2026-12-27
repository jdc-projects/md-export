use std::{
    io::{self, Write},
    path::Path,
};

use md_export_core::{Checked, GitPlugin, Plugin, PluginKind, Sample, check_plugins};
use tracing::{error, warn};

use crate::{Failure, config::Source};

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
    let source = Source::find(config)?;
    match command {
        Command::List => print(&list(source.read()?.plugins())),
        Command::Check => report(&source, &check_plugins(&source.read()?)),
        Command::Install { yes } => install(&source, *yes, false),
        Command::Update { yes } => install(&source, *yes, true),
    }
}

/// All that the config uses, which is only plugins so far.
pub(crate) fn install_all(config: Option<&Path>, is_agreed: bool) -> Result<(), Failure> {
    install(&Source::find(config)?, is_agreed, false)
}

pub(crate) fn update_all(config: Option<&Path>, is_agreed: bool) -> Result<(), Failure> {
    // First, for those who know it from before 2.0.
    print("This updates what your config uses. For md-export itself, run `md-export upgrade`\n")?;
    install(&Source::find(config)?, is_agreed, true)
}

fn install(source: &Source, is_agreed: bool, is_update: bool) -> Result<(), Failure> {
    let plugins = source.git_plugins()?;
    if plugins.is_empty() {
        return print("The config takes no plugins from Git repositories\n");
    }
    let mut installs = source.installs()?;
    installs.check(&plugins).map_err(Failure::Usage)?;
    let wanted = installs.plan(&plugins, is_update);
    let wanted = wanted.map_err(Failure::Document)?;
    if !wanted.is_empty() {
        let lines = wanted.iter().map(|wanted| {
            let GitPlugin {
                name,
                git,
                reference,
                ..
            } = &wanted.plugin;
            let commit = &wanted.commit;
            plain(&format!("  {name}: {git}, {reference}, commit {commit}")) + "\n"
        });
        let lines: String = lines.collect();
        print(&format!(
            "To install, as programs that can do whatever you can:\n{lines}"
        ))?;
        if !is_agreed && !agrees()? {
            return Err(Failure::Document("nothing was installed".into()));
        }
    }
    let mut saved = installs.lock.clone();
    installs.lock.keep_only(&plugins);
    if installs.lock != saved || !wanted.iter().all(|wanted| installs.lock.has(wanted)) {
        source.check_lock_file()?;
    }
    for wanted in &wanted {
        let name = plain(&wanted.plugin.name);
        print(&format!("Downloading {name}\n"))?;
        installs.install(wanted).map_err(Failure::Document)?;
        // Each time, as the next one may fail.
        source.save_lock(&installs.lock, &mut saved)?;
        print(&format!("Installed {name}\n"))?;
    }
    source.save_lock(&installs.lock, &mut saved)?;
    if wanted.is_empty() {
        print("Every plugin is installed\n")?;
    }
    Ok(())
}

/// No answer, such as in a script, is a no.
fn agrees() -> Result<bool, Failure> {
    print("Install? [y/N] ")?;
    let mut answer = String::new();
    let read = io::stdin().read_line(&mut answer);
    read.map_err(|error| Failure::Document(format!("stdin: {error}")))?;
    if answer.is_empty() {
        print("\n")?;
        return Err(Failure::Usage(
            "nothing was installed, as there was no answer; use --yes to install without asking"
                .into(),
        ));
    }
    let answer = answer.trim().to_ascii_lowercase();
    Ok(answer == "y" || answer == "yes")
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
