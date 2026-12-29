//! What a config takes from Git repositories. Fetching it is up to others, so nothing here uses the network.

use std::{fmt, path::PathBuf, sync::Arc};

use serde_json::Value;

use crate::{
    Error,
    config::{kind, wrong},
    format::join,
};

/// Where a plugin or design is in a Git repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitSource {
    /// The address of the repository.
    pub git: String,
    /// The tag, branch or commit.
    pub reference: String,
    /// The directory in the repository, if not its root.
    pub path: Option<String>,
}

impl GitSource {
    /// What the table at `key` says, or `None` for something that is not from Git.
    pub(crate) fn read(key: &str, given: &Value) -> Result<Option<Self>, Error> {
        let text = |setting: &str| match given.get(setting) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.clone())),
            Some(other) => {
                let message = format!("expected a string, not {}", kind(other));
                Err(wrong(&join(key, setting), message))
            }
        };
        let (git, reference) = (text("git")?, text("ref")?);
        match (git, reference) {
            (None, None) => Ok(None),
            (None, Some(_)) => Err(wrong(&join(key, "ref"), "only for a plugin with `git`")),
            (Some(_), None) => {
                let message = "needs a `ref` too: a commit, tag or branch";
                Err(wrong(&join(key, "git"), message))
            }
            (Some(git), Some(reference)) => Ok(Some(Self {
                git,
                reference,
                path: text("path")?,
            })),
        }
    }
}

/// Where the design of a [`GitSource`] is on this computer.
#[derive(Clone, Debug)]
pub struct GitFolder {
    pub folder: PathBuf,
    /// The one that holds all of the repository.
    pub repository: PathBuf,
}

/// Gives where a design from a Git repository is, or why it is nowhere.
#[derive(Clone)]
pub struct LocateDesign(Arc<Locator>);

type Locator = dyn Fn(&GitSource) -> Result<GitFolder, String> + Send + Sync;

impl LocateDesign {
    pub fn new(
        locate: impl Fn(&GitSource) -> Result<GitFolder, String> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(locate))
    }

    pub(crate) fn locate(&self, source: &GitSource) -> Result<GitFolder, String> {
        self.0(source)
    }
}

impl Default for LocateDesign {
    fn default() -> Self {
        Self::new(|_| Err("not installed".into()))
    }
}

impl fmt::Debug for LocateDesign {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("LocateDesign")
    }
}
