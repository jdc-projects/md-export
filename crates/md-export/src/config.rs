use std::{
    fs,
    io::{self, Write},
    path::Path,
};

use md_export_core::{Config, Error, Trust};
use tracing::warn;

use crate::Failure;

const DISCOVERED: &str = "md-export.toml";

#[derive(clap::Subcommand)]
pub(crate) enum Command {
    /// Checks the config, and shows each value and where it came from
    Check,
}

/// The config file in use, if there is one.
pub(crate) struct Source {
    name: String,
    text: Option<String>,
    trust: Trust,
}

impl Source {
    pub(crate) fn find(named: Option<&Path>) -> Result<Self, Failure> {
        let path = named.unwrap_or(Path::new(DISCOVERED));
        let name = path.display().to_string();
        let text = match fs::read_to_string(path) {
            Ok(text) => Some(text),
            Err(error) if named.is_none() && error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(Failure::Usage(format!("{name}: {error}"))),
        };
        let trust = match named {
            Some(_) => Trust::External,
            None => Trust::BuiltIn,
        };
        Ok(Self { name, text, trust })
    }

    pub(crate) fn read(&self) -> Result<Config, Failure> {
        let Some(text) = &self.text else {
            return Ok(Config::default());
        };
        Config::parse(text, self.trust).map_err(|error| self.failure(&error))
    }

    pub(crate) fn failure(&self, error: &Error) -> Failure {
        let name = &self.name;
        Failure::Usage(match error {
            Error::Untrusted { .. } => {
                format!("{name}: {error}; to allow this, name the file with --config")
            }
            _ => format!("{name}: {error}"),
        })
    }
}

pub(crate) fn check(named: Option<&Path>) -> Result<(), Failure> {
    let source = Source::find(named)?;
    let config = source.read()?;
    let warnings = md_export_core::check(&config).map_err(|error| match error {
        Error::Plugin { .. } => Failure::Plugin(error.to_string()),
        _ => source.failure(&error),
    })?;
    for warning in warnings {
        warn!("{}: {warning}", source.name);
    }
    let mut stdout = io::stdout().lock();
    for setting in config.settings() {
        let origin = if setting.is_default {
            "default"
        } else {
            &source.name
        };
        writeln!(stdout, "{} = {}  # {origin}", setting.key, setting.value)
            .map_err(|error| Failure::Document(format!("stdout: {error}")))?;
    }
    Ok(())
}
