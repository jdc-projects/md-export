use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::{Table, read, wrong};
use crate::{
    Error, SettingsFormat,
    designs::{Designs, NamedDesign},
    files::Listener,
    git::LocateDesign,
    variables::{self, Values},
};

/// What came with md-export: a config that lists its plugins, and the runtimes some need.
#[derive(Clone, Debug)]
pub struct Installed {
    pub(super) runtimes: PathBuf,
    /// Where the default config is.
    pub(super) folder: PathBuf,
    pub(super) settings: Table,
    pub(super) designs: Designs,
    /// In place of what a config says.
    pub(super) design: Option<Value>,
    /// Those that win over all others.
    pub(super) variables: Values,
}

impl Installed {
    /// Reads `plugins/defaults.yaml` in the directory of the installation.
    ///
    /// # Errors
    /// If it is missing or wrong, as the installation is then broken.
    pub fn read(root: &Path) -> Result<Self, Error> {
        let folder = root.join("plugins");
        let path = folder.join("defaults.yaml");
        let broken = |message: String| {
            let message = format!("{}: {message}", path.display());
            wrong("installation", message)
        };
        let text = fs::read_to_string(&path).map_err(|error| broken(error.to_string()))?;
        let settings =
            read(&text, SettingsFormat::Yaml).map_err(|error| broken(error.to_string()))?;
        Ok(Self {
            runtimes: root.join("runtimes"),
            folder,
            settings,
            designs: Designs {
                installed: root.join("designs"),
                own: None,
                git: LocateDesign::default(),
                listener: Listener::default(),
            },
            design: None,
            variables: Values::new(),
        })
    }

    /// With values for variables that win over those of a config, its jobs and documents.
    ///
    /// # Errors
    /// If the name of one is not valid.
    pub fn with_variables(
        mut self,
        given: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, String> {
        for (name, value) in given {
            variables::check_name(&name)?;
            self.variables.insert(name, value);
        }
        Ok(self)
    }

    /// With the user's own designs, each in a folder there that has its name.
    #[must_use]
    pub fn with_designs(mut self, folder: Option<PathBuf>) -> Self {
        self.designs.own = folder;
        self
    }

    /// With a way to find the designs that a config, or another design, takes from Git repositories.
    #[must_use]
    pub fn with_git_designs(mut self, locate: LocateDesign) -> Self {
        self.designs.git = locate;
        self
    }

    /// Tells of each file of a design or plugin that is read, or looked for.
    #[must_use]
    pub fn with_listener(mut self, listener: Listener) -> Self {
        self.designs.listener = listener;
        self
    }

    /// Has every document look so, whatever a config and its jobs say. It is a name or path, or a table as in a config. A
    /// relative path starts in the current directory.
    #[must_use]
    pub fn looking_as(mut self, design: Value) -> Self {
        self.design = Some(design);
        self
    }

    /// Every design with a name.
    ///
    /// # Errors
    /// If the folder of the user's own cannot be read.
    pub fn designs(&self) -> Result<Vec<NamedDesign>, String> {
        self.designs.list()
    }

    /// Whether a name is taken by a design that came with md-export, in capital letters or not.
    #[must_use]
    pub fn has_design(&self, name: &str) -> bool {
        self.designs.ours_like(name).is_some()
    }

    /// What can be changed in a design, given by its name or a path.
    ///
    /// # Errors
    /// If there is no such design, or it has a mistake.
    pub fn check_design(&self, name: &str) -> Result<Vec<&'static str>, String> {
        self.designs.options(name)
    }

    /// The text of a `design.yaml` to start from, which extends the design called `base` and explains what else it can have.
    /// It names that as `extends`, as a relative path starts in its own folder.
    ///
    /// # Errors
    /// If there is no such design, or it has a mistake.
    pub fn start_design(&self, base: &str, extends: &str) -> Result<String, String> {
        self.designs.start(base, extends)
    }
}
