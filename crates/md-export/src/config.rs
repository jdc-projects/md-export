use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use md_export_core::{Config, Error, Installed, SettingsFormat, Trust};
use tracing::warn;

use crate::Failure;

const DISCOVERED: [&str; 3] = ["md-export.yaml", "md-export.yml", "md-export.toml"];
const LARGEST: u64 = 1 << 20;

#[derive(clap::Subcommand)]
pub(crate) enum Command {
    /// Checks the config, and shows each value and where it came from
    Check,
}

/// The config file in use, if there is one.
pub(crate) struct Source {
    name: String,
    text: Option<(String, SettingsFormat)>,
    trust: Trust,
    folder: PathBuf,
}

impl Source {
    pub(crate) fn find(named: Option<&Path>) -> Result<Self, Failure> {
        let variable = env::var_os("MD_EXPORT_CONFIG").filter(|value| !value.is_empty());
        let named = named.map(PathBuf::from).or(variable.map(PathBuf::from));
        let trust = match named {
            Some(_) => Trust::External,
            None => Trust::BuiltIn,
        };
        let Some(path) = named.map_or_else(discover, |path| Ok(Some(path)))? else {
            let name = String::new();
            return Ok(Self {
                name,
                text: None,
                trust,
                folder: PathBuf::new(),
            });
        };
        let name = path.display().to_string().replace(char::is_control, "?");
        let wrong = |message: String| Failure::Usage(format!("{name}: {message}"));
        let format = SettingsFormat::of(&path)
            .ok_or_else(|| wrong("must end in .yaml, .yml or .toml".into()))?;
        let text = read(&path, trust).map_err(|error| wrong(error.to_string()))?;
        Ok(Self {
            name,
            text: Some((text, format)),
            trust,
            folder: path.parent().map_or_else(PathBuf::new, PathBuf::from),
        })
    }

    pub(crate) fn read(&self) -> Result<Config, Failure> {
        let installed = installed()?;
        let Some((text, format)) = &self.text else {
            return Config::without_file(&installed)
                .map_err(|error| Failure::Usage(error.to_string()));
        };
        Config::parse(text, *format, self.trust, &self.folder, &installed)
            .map_err(|error| self.failure(&error))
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

/// What is beside the real program, never what a link to it, the current folder or `PATH` has.
fn installed() -> Result<Installed, Failure> {
    let program = env::current_exe().and_then(fs::canonicalize);
    let program = program.map_err(|error| Failure::Usage(format!("installation: {error}")))?;
    let folder = program.parent().unwrap_or(Path::new("/"));
    Installed::read(folder).map_err(|error| Failure::Usage(error.to_string()))
}

fn discover() -> Result<Option<PathBuf>, Failure> {
    let mut found = DISCOVERED.into_iter().filter(|name| {
        let missing = fs::metadata(name).err();
        missing.is_none_or(|error| error.kind() != io::ErrorKind::NotFound)
    });
    match (found.next(), found.next()) {
        (Some(one), Some(other)) => Err(Failure::Usage(format!(
            "{one} and {other} are both here; remove one, or name one with --config"
        ))),
        (one, _) => Ok(one.map(PathBuf::from)),
    }
}

/// Only a file the user named may be a device or pipe, as reading one can wait for ever.
fn read(path: &Path, trust: Trust) -> io::Result<String> {
    if trust == Trust::BuiltIn && !fs::metadata(path)?.is_file() {
        return Err(io::Error::other("not an ordinary file"));
    }
    let mut data = vec![];
    File::open(path)?.take(LARGEST + 1).read_to_end(&mut data)?;
    if data.len() as u64 > LARGEST {
        return Err(io::Error::other("larger than 1 MB"));
    }
    String::from_utf8(data).map_err(|_| io::Error::other("not UTF-8 text"))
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
    let text = config.describe(&source.name);
    let written = io::stdout().lock().write_all(text.as_bytes());
    written.map_err(|error| Failure::Document(format!("stdout: {error}")))
}
