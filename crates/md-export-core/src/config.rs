//! Reads the config file. Knows no plugin, nor what any of their options mean.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use jiff::SignedDuration;
use md_export_contract::{Design, FontFile, FromDesign, Manifest, PluginKind};
use serde_json::{Map, Value};

use crate::{
    Error, OnError, SettingsFormat,
    designs::{self, Designs, NamedDesign},
    fonts,
    format::{Shown, check_filled, join},
    git::{GitSource, LocateDesign},
    jobs::{self, Job},
    program::Program,
    variables::{self, Given, Values},
};

pub(crate) type Table = Map<String, Value>;

const VERSION: i64 = 1;
const TIMEOUT: &str = "60s";
const LONGEST_TIMEOUT: Duration = Duration::from_hours(24);

/// What came with md-export: a config that lists its plugins, and the runtimes some need.
#[derive(Clone, Debug)]
pub struct Installed {
    runtimes: PathBuf,
    /// Where the default config is.
    folder: PathBuf,
    settings: Table,
    designs: Designs,
    /// In place of what a config says.
    design: Option<Value>,
    /// Those that win over all others.
    variables: Values,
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

/// The plugins that the text of a config file takes from Git repositories.
///
/// # Errors
/// If it is not in `format`, or does not say where such a plugin is.
pub fn git_plugins(text: &str, format: SettingsFormat) -> Result<Vec<GitPlugin>, Error> {
    let given = read(text, format)?;
    let found = plugins(&given).map(|(name, plugin)| GitPlugin::read(name, plugin));
    found.filter_map(Result::transpose).collect()
}

/// What a config needs to look right, with the designs that it and its jobs name.
#[derive(Debug, Default)]
pub struct DesignNeeds {
    /// The config's own come first.
    pub fonts: Vec<String>,
    /// Those of the designs that cannot be read, such as those not installed yet.
    pub errors: Vec<Error>,
}

/// Reads the designs that the text of a config file names, whose relative paths start in `folder`.
///
/// # Errors
/// If it is not in `format`, or one of its fonts cannot be the name of one.
pub fn design_needs(
    text: &str,
    format: SettingsFormat,
    folder: &Path,
    installed: &Installed,
) -> Result<DesignNeeds, Error> {
    let given = read(text, format)?;
    let jobs = given.get("jobs").and_then(Value::as_object);
    let of_jobs = jobs.into_iter().flatten().filter_map(|(name, job)| {
        let key = join(&join("jobs", name), "design");
        Some((key, job.get("design")?))
    });
    let own = given.get("design").map(|design| ("design".into(), design));
    let mut needs = DesignNeeds {
        fonts: given.get("fonts").map_or(Ok(vec![]), fonts::names)?,
        errors: vec![],
    };
    for (key, design) in own.into_iter().chain(of_jobs) {
        match installed.designs.read(design, &key, folder) {
            Ok(design) => {
                let fonts = design.map_or(vec![], |design| design.fonts);
                fonts::add(&mut needs.fonts, &fonts);
            }
            Err(error) => needs.errors.push(error),
        }
    }
    Ok(needs)
}

/// The default config, without the plugins that `given` replaces.
fn base_for(given: &Table, installed: &Installed) -> Table {
    let mut base = installed.settings.clone();
    for (name, plugin) in plugins(given) {
        if is_added(plugin)
            && let Some(plugins) = base.get_mut("plugins").and_then(Value::as_object_mut)
        {
            plugins.shift_remove(name);
        }
    }
    base
}

/// Has a config and its jobs all look as they are asked to, if they are. Gives where the path of the design starts.
fn replace_design<'a>(given: &mut Table, installed: &Installed, folder: &'a Path) -> &'a Path {
    let Some(design) = &installed.design else {
        return folder;
    };
    given.insert("design".into(), design.clone());
    let jobs = given.get_mut("jobs").and_then(Value::as_object_mut);
    for job in jobs.into_iter().flat_map(Map::values_mut) {
        if let Some(job) = job.as_object_mut() {
            job.shift_remove("design");
        }
    }
    Path::new("")
}

fn merge_all(
    programs: &BTreeMap<String, Program>,
    base: Table,
    mut given: Table,
) -> Result<Table, Error> {
    // It is a name or a table, which no default says.
    let design = given.shift_remove("design");
    let mut settings = merge(&defaults(programs), put_over(base, given), "")?;
    if let Some(design) = design {
        settings["design"] = design;
    }
    Ok(settings)
}

/// The options that a config sets of a plugin.
fn set_options(given: &Table, name: &str) -> HashSet<String> {
    let options = given
        .get("plugins")
        .and_then(|plugins| plugins.get(name)?.get("options")?.as_object());
    options.into_iter().flat_map(Map::keys).cloned().collect()
}

/// The enabled plugins, and what to list of all of them.
fn find_steps(
    programs: BTreeMap<String, Program>,
    settings: &mut Table,
    given: &Table,
) -> Result<(Vec<Step>, Vec<Plugin>), Error> {
    let mut steps = vec![];
    let mut listed = vec![];
    for (name, program) in programs {
        let added = plugins(given).find(|(key, plugin)| **key == name && is_added(plugin));
        let plugin = &mut settings["plugins"][&name];
        forget_unused_places(plugin, added.map(|(_, added)| added));
        let manifest = &program.manifest;
        let (kind, purpose) = (manifest.kind, manifest.purpose());
        let mut step = prepare(&name, program, plugin)?;
        if let Some(step) = &mut step {
            step.set = set_options(given, &name);
        }
        listed.push(Plugin {
            name,
            kind,
            enabled: step.is_some(),
            priority: plugin["priority"].as_i64().unwrap_or_default(),
            purpose,
        });
        steps.extend(step);
    }
    listed.sort_by_key(Plugin::place);
    Ok((steps, listed))
}

/// Whether a config says where a plugin is, and so adds or replaces it.
fn is_added(plugin: &Value) -> bool {
    plugin.get("path").is_some() || plugin.get("git").is_some()
}

/// Leaves out of a plugin's settings where it could be but is not, and the `path` of one that comes with md-export, as an
/// upgrade may move that.
fn forget_unused_places(plugin: &mut Value, added: Option<&Value>) {
    let is_given = |setting: &str| added.is_some_and(|added| added.get(setting).is_some());
    let unused = ["path", "git", "ref"].into_iter();
    for setting in unused.filter(|setting| !is_given(setting)) {
        if let Some(plugin) = plugin.as_object_mut() {
            plugin.shift_remove(setting);
        }
    }
}

/// Gives the directory of a plugin from a Git repository, or why there is none.
pub type Locate<'a> = &'a dyn Fn(&GitPlugin) -> Result<PathBuf, String>;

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

/// The enabled plugins, and what to do when one finds a mistake.
#[derive(Clone, Debug)]
pub(crate) struct Steps {
    pub(crate) on_error: OnError,
    /// In the order they run.
    pub(crate) transforms: Vec<Step>,
    /// Those with the highest priority first.
    pub(crate) renderers: Vec<Step>,
    pub(crate) design: Option<Arc<designs::Whole>>,
    pub(crate) variables: Given,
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

/// An enabled plugin.
#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub(crate) program: Program,
    pub(crate) options: Value,
    /// The names of those that the user set, which a design does not change.
    pub(crate) set: HashSet<String>,
    /// Only for renderers.
    pub(crate) fonts: Vec<FontFile>,
    priority: i64,
}

impl Step {
    fn name(&self) -> &str {
        &self.program.manifest.name
    }

    /// With what the plugin takes from the design.
    pub(crate) fn options_in(&self, design: Option<&Design>) -> Value {
        let mut options = self.options.clone();
        for (option, from) in self.taken() {
            if let Some(value) = design.and_then(|design| designs::option(design, from)) {
                options[option] = value;
            }
        }
        options
    }

    /// Has these options show what the plugin takes from the design, and gives where each such value is from.
    fn follow<'a>(
        &'a self,
        design: Option<&Design>,
        options: &mut Table,
    ) -> impl Iterator<Item = (&'a str, &'static str)> + use<'a> {
        let origins = self.taken().map(|(option, from)| {
            let own = design.and_then(|design| designs::option(design, from));
            let origin = own.as_ref().map_or("default", |_| "design");
            // Last, so that they do not come between the others.
            if let Some(usual) = options.shift_remove(option) {
                options.insert(option.clone(), own.unwrap_or(usual));
            }
            (option.as_str(), origin)
        });
        origins.collect::<Vec<_>>().into_iter()
    }

    fn taken(&self) -> impl Iterator<Item = (&String, FromDesign)> {
        let design = self.program.manifest.design.iter();
        let design = design.filter(|(option, _)| !self.set.contains(*option));
        design.map(|(option, from)| (option, *from))
    }

    /// Where the value of a wrong option is from. A plugin can also name a setting of the design that is no option of its own.
    pub(crate) fn wrong_option(
        &self,
        option: &str,
        message: String,
        design: Option<&Design>,
    ) -> Error {
        let is_taken = |(name, from): &(&String, FromDesign)| {
            *name == option && design.is_some_and(|design| designs::option(design, *from).is_some())
        };
        match self.taken().find(is_taken) {
            Some((_, from)) => wrong("design", format!("{}: {message}", designs::setting(from))),
            None if !default_options(&self.program.manifest).contains_key(option)
                && design.is_some_and(|design| designs::has(design, option)) =>
            {
                wrong("design", format!("{option}: {message}"))
            }
            None => Error::option(self.name(), option, message),
        }
    }
}

impl Config {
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
                ..Steps::new(on_error, steps)?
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

impl Steps {
    pub(crate) fn look(&self) -> Option<&Design> {
        self.design.as_ref()?.look()
    }

    fn new(on_error: OnError, mut steps: Vec<Step>) -> Result<Self, Error> {
        steps.sort_by_key(|step| Reverse(step.priority)); // those with the same one stay in order of name
        let (transforms, renderers): (Vec<_>, _) = steps
            .into_iter()
            .partition(|step| step.program.manifest.kind == PluginKind::Transform);
        check_priorities(&transforms)?;
        check_priorities(&renderers)?;
        Ok(Self {
            on_error,
            transforms,
            renderers,
            design: None,
            variables: Given::default(),
        })
    }

    fn formats(&self) -> Vec<&str> {
        let mut formats: Vec<_> = self
            .renderers
            .iter()
            .filter_map(|step| step.program.manifest.format.as_deref())
            .collect();
        formats.sort_unstable();
        formats.dedup();
        formats
    }

    pub(crate) fn renderer(&self, format: &str) -> Result<&Step, Error> {
        let mut renderers = self.renderers.iter();
        let found = renderers.find(|step| step.program.manifest.format.as_deref() == Some(format));
        found.ok_or_else(|| {
            let formats = self.formats().join(", ");
            wrong("plugins", format!("none writes {format}, only: {formats}"))
        })
    }
}

pub(crate) fn wrong(key: &str, message: impl Into<String>) -> Error {
    Error::Config {
        key: key.into(),
        message: message.into(),
    }
}

/// Reads the settings of a config, of a version this can use and with no empty value.
pub(crate) fn read(text: &str, format: SettingsFormat) -> Result<Table, Error> {
    let mut given = format.read(text)?;
    if format == SettingsFormat::Yaml {
        variables::keep_numbers(&mut given, text);
    }
    // First, as nothing else can be judged without it.
    match given.get("version") {
        Some(version) if version.as_i64() == Some(VERSION) => {
            check_filled(&given, "")?;
            Ok(given)
        }
        Some(other) => Err(wrong(
            "version",
            format!("{:.20} is not supported, only {VERSION}", other.to_string()),
        )),
        None => Err(wrong(
            "version",
            format!("missing; add `{}`", format.line("version", &VERSION.into())),
        )),
    }
}

pub(crate) fn read_on_error(value: &Value, key: &str) -> Result<OnError, Error> {
    match value.as_str() {
        Some("fail") => Ok(OnError::Fail),
        Some("warn") => Ok(OnError::Warn),
        _ => Err(wrong(key, "must be \"fail\" or \"warn\"")),
    }
}

fn plugins(config: &Table) -> impl Iterator<Item = (&String, &Value)> {
    let plugins = config.get("plugins").and_then(Value::as_object);
    plugins.into_iter().flatten()
}

/// Everything a config may hold. What has no default is null.
fn defaults(programs: &BTreeMap<String, Program>) -> Table {
    let plugins = programs.iter().map(|(name, Program { manifest, .. })| {
        let timeout = manifest.timeout.as_deref().unwrap_or(TIMEOUT);
        let plugin = Table::from_iter([
            ("path".into(), "".into()),
            ("git".into(), "".into()),
            ("ref".into(), "".into()),
            ("enabled".into(), manifest.enabled.into()),
            ("options".into(), default_options(manifest).into()),
            ("priority".into(), manifest.priority.into()),
            ("timeout".into(), timeout.into()),
        ]);
        (name.clone(), Value::from(plugin))
    });
    Table::from_iter([
        ("version".into(), VERSION.into()),
        ("on_error".into(), "fail".into()),
        ("design".into(), "plain".into()),
        ("fonts".into(), Value::Array(vec![])),
        ("variables".into(), Table::new().into()),
        ("plugins".into(), plugins.collect::<Table>().into()),
        ("jobs".into(), Table::new().into()),
    ])
}

/// Every option of a plugin, with null for what has no default.
pub(crate) fn default_options(manifest: &Manifest) -> Table {
    let mut options = manifest.defaults.clone();
    for option in &manifest.required {
        options.entry(option).or_insert(Value::Null);
    }
    options
}

/// Reads the manifest of every plugin in these configs, each of which comes with its directory.
fn find_programs(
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
    let found = Program::find(name, folder, &installed.runtimes);
    found.map_err(|message| Error::Plugin {
        name: name.into(),
        message,
    })
}

/// Checks a plugin's settings, and gives how to run it if it is enabled.
fn prepare(name: &str, mut program: Program, plugin: &mut Value) -> Result<Option<Step>, Error> {
    let at = join("plugins", name);
    program.timeout = read_timeout(&plugin["timeout"], &format!("{at}.timeout"))?;
    let priority = plugin["priority"]
        .as_i64()
        .ok_or_else(|| wrong(&format!("{at}.priority"), "must be a whole number"))?;
    let is_enabled = plugin["enabled"] == true;
    let Some(options) = plugin["options"].as_object_mut() else {
        return Ok(None);
    };
    if is_enabled && let Some((option, _)) = options.iter().find(|(_, value)| value.is_null()) {
        let key = join(&format!("{at}.options"), option);
        return Err(wrong(&key, "needed, as it has no default"));
    }
    options.retain(|_, value| !value.is_null());
    let options = Value::from(options.clone());
    Ok(is_enabled.then_some(Step {
        program,
        options,
        set: HashSet::new(),
        fonts: vec![],
        priority,
    }))
}

/// Two plugins that want the same thing need different priorities, as no other order would be meant.
fn check_priorities(steps: &[Step]) -> Result<(), Error> {
    for (index, step) in steps.iter().enumerate() {
        let same = steps[..index]
            .iter()
            .filter(|other| other.priority == step.priority);
        for other in same {
            if let Some(shared) = step.program.manifest.shares(&other.program.manifest) {
                let message = format!(
                    "{} is that of {:?} too, and both {shared}; change one, or disable a plugin",
                    step.priority,
                    other.name()
                );
                let key = join("plugins", step.name());
                return Err(wrong(&format!("{key}.priority"), message));
            }
        }
    }
    Ok(())
}

/// Tables combine; anything else in `upper` replaces what was there.
pub(crate) fn put_over(mut lower: Table, upper: Table) -> Table {
    for (name, value) in upper {
        match (lower.get_mut(&name), value) {
            (Some(Value::Object(lower)), Value::Object(upper)) => {
                *lower = put_over(std::mem::take(lower), upper);
            }
            (_, value) => _ = lower.insert(name, value),
        }
    }
    lower
}

/// Puts what was given over the defaults, which say what there is and of what type.
pub(crate) fn merge(defaults: &Table, given: Table, at: &str) -> Result<Table, Error> {
    let mut merged = defaults.clone();
    for (name, value) in given {
        let key = join(at, &name);
        let Some(current) = merged.get_mut(&name) else {
            let known: Vec<_> = defaults.keys().map(String::as_str).collect();
            let message = format!("unknown; expected one of: {}", known.join(", "));
            return Err(wrong(&key, message));
        };
        *current = match (&*current, value) {
            // One that is empty by default accepts anything.
            (Value::Object(defaults), Value::Object(value)) if !defaults.is_empty() => {
                merge(defaults, value, &key)?.into()
            }
            (default, value) if default.is_null() || kind(default) == kind(&value) => value,
            (default, value) => {
                let message = format!("expected {}, not {}", kind(default), kind(&value));
                return Err(wrong(&key, message));
            }
        };
    }
    Ok(merged)
}

pub(crate) fn kind(value: &Value) -> &'static str {
    match value {
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Bool(_) => "true or false",
        Value::Array(_) => "an array",
        Value::Object(_) => "a table",
        Value::Null => "nothing",
    }
}

fn read_timeout(value: &Value, key: &str) -> Result<Duration, Error> {
    let timeout = value.as_str().and_then(|text| {
        let timeout: SignedDuration = text.parse().ok()?;
        Duration::try_from(timeout).ok()
    });
    let timeout = timeout.filter(|timeout| !timeout.is_zero() && *timeout <= LONGEST_TIMEOUT);
    timeout.ok_or_else(|| {
        let message = format!("{value} is not a time such as \"90s\" or \"5m\", up to 24 hours");
        wrong(key, message)
    })
}

fn flatten<'a>(
    table: &'a Table,
    given: Option<&Table>,
    file: &'a str,
    at: &[&'a str],
    found: &mut Vec<Shown<'a>>,
) {
    for (name, value) in table {
        let path = [at, &[name]].concat();
        let given = given.and_then(|given| given.get(name));
        match value.as_object().filter(|inside| !inside.is_empty()) {
            Some(inside) => {
                let given = given.and_then(Value::as_object);
                flatten(inside, given, file, &path, found);
            }
            None => found.push(Shown {
                path,
                value,
                origin: given.map_or("default", |_| file),
                is_comment: false,
            }),
        }
    }
}
