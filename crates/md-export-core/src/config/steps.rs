//! The enabled plugins, and how to run each.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashSet},
    sync::Arc,
    time::Duration,
};

use jiff::SignedDuration;
use md_export_contract::{Design, FontFile, FromDesign, PluginKind};
use serde_json::{Map, Value};

use super::{
    Plugin, Table, default_options,
    programs::{is_added, plugins},
    wrong,
};
use crate::{
    Error, OnError, designs,
    format::join,
    program::Program,
    resolution::{Pictures, Resolution},
    variables::Given,
};

const LONGEST_TIMEOUT: Duration = Duration::from_hours(24);

/// The enabled plugins, and what to do when one finds a mistake.
#[derive(Clone, Debug)]
pub(crate) struct Steps {
    pub(crate) on_error: OnError,
    pub(crate) pictures: Pictures,
    /// In the order they run.
    pub(crate) transforms: Vec<Step>,
    /// Those with the highest priority first.
    pub(crate) renderers: Vec<Step>,
    pub(crate) design: Option<Arc<designs::Whole>>,
    pub(crate) variables: Given,
}

impl Steps {
    pub(crate) fn look(&self) -> Option<&Design> {
        self.design.as_ref()?.look()
    }

    pub(super) fn new(
        on_error: OnError,
        resolution: Resolution,
        mut steps: Vec<Step>,
    ) -> Result<Self, Error> {
        steps.sort_by_key(|step| Reverse(step.priority)); // those with the same one stay in order of name
        let (transforms, renderers): (Vec<_>, _) = steps
            .into_iter()
            .partition(|step| step.program.manifest.kind == PluginKind::Transform);
        check_priorities(&transforms)?;
        check_priorities(&renderers)?;
        Ok(Self {
            on_error,
            pictures: Pictures::new(resolution),
            transforms,
            renderers,
            design: None,
            variables: Given::default(),
        })
    }

    /// Says that so many more documents will be converted to `format`, as so many files.
    pub(crate) fn expect(&self, format: &str, documents: usize, files: usize) {
        for step in &self.transforms {
            step.program.expect(documents);
        }
        // Converting says it if there is none.
        if let Ok(renderer) = self.renderer(format) {
            renderer.program.expect(files);
        }
    }

    pub(super) fn formats(&self) -> Vec<&str> {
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
    pub(super) fn name(&self) -> &str {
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
    pub(super) fn follow<'a>(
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

/// The enabled plugins, and what to list of all of them.
pub(super) fn find_steps(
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

/// The options that a config sets of a plugin.
fn set_options(given: &Table, name: &str) -> HashSet<String> {
    let options = given
        .get("plugins")
        .and_then(|plugins| plugins.get(name)?.get("options")?.as_object());
    options.into_iter().flat_map(Map::keys).cloned().collect()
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
