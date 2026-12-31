//! Finds the plugins that a config names.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::{Installed, Table, kind, read, wrong};
use crate::{Error, SettingsFormat, format::join, git::GitSource, program::Program};

/// Which plugins in directories a config may use. Those from Git repositories are up to [`Locate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allowed {
    /// Only those that came with md-export, for a config nobody said to trust.
    Installed,
    /// Also others, whose programs can do anything.
    Any,
}

/// A plugin that a config takes from a Git repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitPlugin {
    pub name: String,
    pub source: GitSource,
}

impl GitPlugin {
    fn read(name: &str, plugin: &Value) -> Result<Option<Self>, Error> {
        let source = GitSource::read(&join("plugins", name), plugin)?;
        Ok(source.map(|source| Self {
            name: name.into(),
            source,
        }))
    }
}

/// Gives the directory of a plugin from a Git repository, or why there is none.
pub type Locate<'a> = &'a dyn Fn(&GitPlugin) -> Result<PathBuf, String>;

/// The plugins that the text of a config file takes from Git repositories.
///
/// # Errors
/// If it is not in `format`, or does not say where such a plugin is.
pub fn git_plugins(text: &str, format: SettingsFormat) -> Result<Vec<GitPlugin>, Error> {
    let given = read(text, format)?;
    let found = plugins(&given).map(|(name, plugin)| GitPlugin::read(name, plugin));
    found.filter_map(Result::transpose).collect()
}

pub(super) fn plugins(config: &Table) -> impl Iterator<Item = (&String, &Value)> {
    let plugins = config.get("plugins").and_then(Value::as_object);
    plugins.into_iter().flatten()
}

/// Whether a config says where a plugin is, and so adds or replaces it.
pub(super) fn is_added(plugin: &Value) -> bool {
    plugin.get("path").is_some() || plugin.get("git").is_some()
}

/// Reads the manifest of every plugin in these configs, each of which comes with its directory.
pub(super) fn find_programs(
    configs: &[(&Table, &Path)],
    installed: &Installed,
    locate: Locate,
) -> Result<BTreeMap<String, Program>, Error> {
    let mut programs = BTreeMap::new();
    let all = configs
        .iter()
        .flat_map(|(config, folder)| plugins(config).map(move |plugin| (folder, plugin)));
    for (folder, (name, plugin)) in all {
        let key = join("plugins", name);
        if let Some(plugin) = GitPlugin::read(name, plugin)? {
            let folder = locate(&plugin).map_err(|message| wrong(&join(&key, "git"), message))?;
            programs.insert(name.clone(), find_program(name, &folder, installed)?);
            continue;
        }
        let Some(path) = plugin.get("path") else {
            if programs.contains_key(name) {
                continue;
            }
            let names: Vec<_> = programs.keys().map(String::as_str).collect();
            let names = names.join(", ");
            let message = format!("needs a `path` or `git`, as md-export comes only with: {names}");
            return Err(wrong(&key, message));
        };
        let key = format!("{key}.path");
        let path = path.as_str().ok_or_else(|| {
            let message = format!("expected a string, not {}", kind(path));
            wrong(&key, message)
        })?;
        let program = find_program(name, &folder.join(path), installed)?;
        programs.insert(name.clone(), program);
    }
    Ok(programs)
}

fn find_program(name: &str, folder: &Path, installed: &Installed) -> Result<Program, Error> {
    let found = Program::find(
        name,
        folder,
        &installed.runtimes,
        &installed.designs.listener,
    );
    found.map_err(|message| Error::Plugin {
        name: name.into(),
        message,
    })
}
