//! Reads the config file. Knows no plugin, nor what any of their options mean.

mod installed;
mod needs;
mod programs;
mod settings;
mod steps;

use std::{
    cmp::Reverse,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use md_export_contract::PluginKind;
use serde_json::Value;

use crate::{
    Error, SettingsFormat,
    designs::{self, Designs},
    fonts,
    format::join,
    jobs::{self, Job},
    resolution,
    variables::{self, Given, Values},
};

pub use installed::Installed;
pub use needs::{DesignNeeds, design_needs};
pub use programs::{Allowed, GitPlugin, Locate, git_plugins};
pub(crate) use settings::{
    Table, default_options, kind, merge, put_over, read, read_on_error, wrong,
};
pub(crate) use steps::{Step, Steps};

use programs::{find_programs, is_added, plugins};
use settings::{base_for, flatten, merge_all, replace_design};
use steps::find_steps;

/// How to convert a document: the user's config over the default one, over what each plugin suggests.
#[derive(Clone, Debug)]
pub struct Config {
    format: SettingsFormat,
    /// Every setting, in the layout of the file.
    settings: Table,
    given: Table,
    plugins: Vec<Plugin>,
    designs: Designs,
    /// Of the one that the config names.
    design_folder: Option<PathBuf>,
    /// The names of those from Google Fonts.
    pub(crate) fonts: Vec<String>,
    /// With those of its designs.
    pub(crate) needed_fonts: Vec<String>,
    pub(crate) steps: Steps,
    jobs: Vec<Job>,
}

/// What there is to know of a plugin without starting it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plugin {
    pub name: String,
    pub kind: PluginKind,
    pub enabled: bool,
    pub priority: i64,
    /// Such as `replaces mermaid code` or `writes pdf`.
    pub purpose: String,
}

impl Config {
    /// Says that so many more documents will be [converted](crate::convert) to `format`, so that no plugin runs on for nothing. Of a
    /// caller who does not say, they all wait for more.
    pub fn expect(&self, format: &str, documents: usize) {
        self.steps.expect(format, documents, documents);
    }

    /// Reads the text of a config file, whose relative paths start in `folder`. `locate` finds its plugins from Git
    /// repositories.
    ///
    /// # Errors
    /// If it is not in `format`, has a mistake or adds a plugin that is not `allowed`, or a plugin's manifest has a
    /// mistake.
    pub fn parse(
        text: &str,
        format: SettingsFormat,
        folder: &Path,
        allowed: Allowed,
        installed: &Installed,
        locate: Locate,
    ) -> Result<Self, Error> {
        let given = read(text, format)?;
        // Before anything of the plugin is read.
        if allowed == Allowed::Installed
            && let Some((name, _)) =
                plugins(&given).find(|(_, plugin)| is_added(plugin) && plugin.get("git").is_none())
        {
            let key = join("plugins", name);
            return Err(Error::Untrusted { key: key + ".path" });
        }
        Self::build(given, format, folder, installed, locate)
    }

    /// Whether a config file leaves front ends free to look for a newer version of md-export.
    ///
    /// # Errors
    /// If it is not in `format`.
    pub fn allows_upgrade_check(text: &str, format: SettingsFormat) -> Result<bool, Error> {
        let given = read(text, format)?;
        // Anything else is a mistake, and more likely to mean that it should not.
        Ok(given
            .get("upgrade_check")
            .is_none_or(|value| *value == true))
    }

    /// What applies without a config file.
    ///
    /// # Errors
    /// If a plugin that came with md-export is broken.
    pub fn without_file(installed: &Installed) -> Result<Self, Error> {
        let format = SettingsFormat::default();
        let nothing = Table::new();
        let locate = |_: &GitPlugin| Err("no config names it".into());
        Self::build(nothing, format, Path::new(""), installed, &locate)
    }

    fn build(
        mut given: Table,
        format: SettingsFormat,
        folder: &Path,
        installed: &Installed,
        locate: Locate,
    ) -> Result<Self, Error> {
        let design_folder = replace_design(&mut given, installed, folder);
        let base = base_for(&given, installed);
        let programs = find_programs(
            &[(&base, &installed.folder), (&given, folder)],
            installed,
            locate,
        )?;
        let mut settings = merge_all(&programs, base, given.clone())?;
        let design = installed
            .designs
            .read(&settings["design"], "design", design_folder)?;

        let on_error = read_on_error(&settings["on_error"], "on_error")?;
        let resolution = resolution::read(&settings["picture_resolution"], "picture_resolution")?;
        let fonts = fonts::names(&settings["fonts"])?;
        let variables = Given {
            config: variables::read(&settings["variables"], "variables")?,
            job: Values::new(),
            set: installed.variables.clone(),
        };
        let jobs = jobs::read(&mut settings, &programs)?;
        let (steps, listed) = find_steps(programs, &mut settings, &given)?;
        let mut config = Self {
            format,
            design_folder: installed.designs.place(&settings["design"], design_folder),
            settings,
            given,
            plugins: listed,
            designs: installed.designs.clone(),
            fonts,
            needed_fonts: vec![],
            steps: Steps {
                design: design.map(Arc::new),
                variables,
                ..Steps::new(on_error, resolution, steps)?
            },
            jobs: vec![],
        };
        let jobs = jobs
            .into_iter()
            .map(|(name, job)| Job::new(name, &job, &config, folder));
        config.jobs = jobs.collect::<Result<_, _>>()?;
        config.gather_fonts();
        Ok(config)
    }

    /// The design that a config or job asks for with `key`.
    pub(crate) fn read_design(
        &self,
        given: &Value,
        key: &str,
        folder: &Path,
    ) -> Result<Option<Arc<designs::Whole>>, Error> {
        Ok(self.designs.read(given, key, folder)?.map(Arc::new))
    }

    /// Where the design is that the config names, if it does.
    #[must_use]
    pub fn design_folder(&self) -> Option<&Path> {
        self.design_folder.as_deref()
    }

    /// In the order they were written.
    #[must_use]
    pub fn jobs(&self) -> &[Job] {
        &self.jobs
    }

    /// The format to write unless something says otherwise, if there is any.
    #[must_use]
    pub fn default_format(&self) -> Option<&str> {
        let formats = self.formats();
        let first = formats.first().copied();
        formats
            .into_iter()
            .find(|format| *format == "pdf")
            .or(first)
    }

    /// The name of a format that a plugin writes, given in any case.
    ///
    /// # Errors
    /// If none writes it.
    pub fn format(&self, wanted: &str) -> Result<&str, String> {
        let formats = self.formats();
        let names = formats.join(", ");
        let mut formats = formats.into_iter();
        let found = formats.find(|format| format.eq_ignore_ascii_case(wanted));
        found.ok_or_else(|| format!("no plugin writes {wanted:?}, only: {names}"))
    }

    /// Every plugin, transforms first, each kind in the order it runs.
    #[must_use]
    pub fn plugins(&self) -> &[Plugin] {
        &self.plugins
    }

    /// Every value in the format of the file, with whether it is from there, the design or a default. An option that follows the
    /// design is a comment, as it would no longer do so if a config had it.
    #[must_use]
    pub fn describe(&self, file: &str) -> String {
        let mut settings = self.settings.clone();
        let mut followed = HashMap::new();
        for step in self.steps.transforms.iter().chain(&self.steps.renderers) {
            let options = &mut settings["plugins"][step.name()]["options"];
            if let Some(options) = options.as_object_mut() {
                let origins = step.follow(self.steps.look(), options);
                followed.extend(origins.map(|(option, origin)| ((step.name(), option), origin)));
            }
        }
        let mut found = vec![];
        flatten(&settings, Some(&self.given), file, &[], &mut found);
        for shown in &mut found {
            let origin = match shown.path[..] {
                ["plugins", plugin, "options", option] => followed.get(&(plugin, option)),
                _ => None,
            };
            if let Some(origin) = origin {
                shown.origin = origin;
                shown.is_comment = true;
            }
        }
        self.format.write(&found)
    }

    /// The formats that the enabled plugins write, which are also their extensions.
    #[must_use]
    pub fn formats(&self) -> Vec<&str> {
        self.steps.formats()
    }
}

impl Plugin {
    /// Transforms come first, each kind in the order it runs.
    fn place(&self) -> (bool, Reverse<i64>) {
        (self.kind == PluginKind::Renderer, Reverse(self.priority))
    }
}
