//! Which design another starts from, and where it is.

use std::{
    fmt,
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::{Designs, PLAIN, is_path, names, taken};
use crate::{
    Error,
    config::{kind, wrong},
    files::Listener,
    format::join,
    git::GitSource,
    parts::is_relative,
};

/// What `extends` can have.
#[derive(Clone, Debug)]
pub(crate) enum Base {
    /// A name, or a path.
    Named(String),
    Git(GitSource),
}

impl Base {
    pub(super) fn plain() -> Self {
        Self::Named(PLAIN.into())
    }

    /// Reads what is at `key`.
    pub(super) fn read(given: &Value, key: &str) -> Result<Self, Error> {
        let expected = "expected a name, a path or a table with `git`";
        let table = match given {
            Value::String(name) => return Ok(Self::Named(name.clone())),
            Value::Object(table) => table,
            other => return Err(wrong(key, format!("{expected}, not {}", kind(other)))),
        };
        let known = ["git", "ref", "path"];
        if let Some(other) = table.keys().find(|name| !known.contains(&name.as_str())) {
            let message = "not something to have beside `git`, only `ref` and `path`; to change the design, have those three in `extends`";
            return Err(wrong(&join(key, other), message));
        }
        let source = GitSource::read(key, given)?.map(Self::Git);
        source.ok_or_else(|| wrong(key, expected))
    }
}

impl fmt::Display for Base {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Named(name) => formatter.write_str(name),
            Self::Git(source) => formatter.write_str(&source.git),
        }
    }
}

/// A folder that a design is in, or a config.
#[derive(Clone, Debug)]
pub(crate) struct Place {
    pub(super) folder: PathBuf,
    /// The Git repository that it is from, which it may not lead out of.
    repository: Option<PathBuf>,
}

impl Place {
    pub(super) fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            repository: None,
        }
    }
}

impl Designs {
    /// Finds what something in the folder `around` extends.
    pub(super) fn locate(&self, base: &Base, around: &Place) -> Result<Place, String> {
        match base {
            Base::Named(name) if is_path(name) || Path::new(name).is_absolute() => {
                locate_path(name, around, &self.listener)
            }
            Base::Named(name) if around.repository.is_some() => self.locate_ours(name),
            Base::Named(name) => self.locate_name(name).map(Place::new),
            Base::Git(source) => {
                let found = self.git.locate(source);
                let found = found.map_err(|message| format!("{}: {message}", source.git))?;
                Ok(Place {
                    folder: found.folder,
                    repository: Some(found.repository),
                })
            }
        }
    }

    /// For a design from Git, which has to look the same for everyone.
    fn locate_ours(&self, name: &str) -> Result<Place, String> {
        let ours = names(&self.installed).unwrap_or_default();
        if ours.iter().any(|ours| ours == name) {
            return Ok(Place::new(self.installed.join(name)));
        }
        let ours = ours.join(", ");
        Err(format!(
            "no design is called {name:?} for one from a Git repository, only: {ours}; for a folder there, write ./{name}"
        ))
    }

    fn locate_name(&self, name: &str) -> Result<PathBuf, String> {
        let in_own = |own: &PathBuf| own.join(name);
        if let Some(own) = self.own.as_ref().map(in_own) {
            self.listener.tell(&own); // as it may come
        }
        let is_in = |own: &[String]| own.iter().any(|own| own == name);
        // Some computers do not tell `Modern` from `modern`.
        if let Some(ours) = self.ours_like(name) {
            return match self.own.as_ref().map(in_own) {
                Some(place) if self.own_names().is_ok_and(|own| is_in(&own)) => {
                    Err(taken(&ours, &place))
                }
                _ if ours == name => Ok(self.installed.join(name)),
                _ => Err(format!("no design is called {name:?}, but one is {ours:?}")),
            };
        }
        let own = self.own_names()?;
        if let Some(place) = self.own.as_ref().filter(|_| is_in(&own)) {
            return Ok(in_own(place));
        }
        let own = if own.is_empty() {
            String::new()
        } else {
            format!(", and your own: {}", own.join(", "))
        };
        let ours = names(&self.installed).unwrap_or_default().join(", ");
        Err(format!(
            "no design is called {name:?}, only: {ours}{own}; for a folder, write ./{name}, which is best in a project that others use too"
        ))
    }
}

fn locate_path(path: &str, around: &Place, listener: &Listener) -> Result<Place, String> {
    let folder = around.folder.join(path);
    let shown = folder.display();
    if let Some(repository) = &around.repository {
        // First, as even looking for one on another computer could tell that who is asking.
        let real = is_relative(path).then_some(&folder);
        let real = real.and_then(|folder| folder.canonicalize().ok());
        let inside = repository.canonicalize().ok();
        let is_inside = real
            .zip(inside)
            .is_some_and(|(real, inside)| real.starts_with(inside));
        if !is_inside {
            return Err(format!("{path}: no such directory in the repository"));
        }
    }
    listener.tell(&folder); // as it may come
    if !folder.is_dir() {
        return Err(format!("{shown}: no such directory"));
    }
    Ok(Place {
        folder,
        repository: around.repository.clone(),
    })
}
