use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::{CONTRACT, Match, Syntax};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PluginKind {
    Transform,
    Renderer,
}

/// Describes a plugin, in `md-export-plugin.yaml`, `.yml` or `.toml` in its directory.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// The version of the plugin contract it follows.
    #[schemars(extend("const" = CONTRACT))]
    pub contract: u32,
    /// What a config calls it.
    pub name: String,
    pub kind: PluginKind,
    /// For a transform: the nodes it wants.
    #[serde(default, rename = "match")]
    pub matches: Vec<Match>,
    /// Syntax to read documents with, for it to match.
    #[serde(default)]
    pub syntax: Vec<Syntax>,
    /// For a renderer: what it writes, which is also the extension, in lowercase letters and digits.
    #[schemars(regex(pattern = "^[a-z0-9]+$"))]
    pub format: Option<String>,
    /// For a renderer: whether it can draw several documents as one.
    #[serde(default = "yes")]
    pub combined: bool,
    /// A program and its arguments, unless there is a `runtime`. One with a path separator is relative to the plugin's
    /// directory.
    #[serde(default)]
    pub command: Vec<String>,
    /// What runs `main`, instead of a `command`. It comes with md-export.
    pub runtime: Option<Runtime>,
    /// The script for `runtime`, in the plugin's directory.
    pub main: Option<String>,
    /// Markdown in the plugin's directory that `plugins check` converts.
    pub sample: Option<String>,
    /// Whether it is on unless a config says otherwise.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Higher runs first, unless a config says otherwise.
    #[serde(default)]
    pub priority: i64,
    /// Such as `90s` or `5m`.
    pub timeout: Option<String>,
    /// The options it accepts, with their defaults.
    #[serde(default)]
    pub defaults: Map<String, Value>,
    /// Options without a default.
    #[serde(default)]
    pub required: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Runtime {
    Bun,
}

fn yes() -> bool {
    true
}

impl Manifest {
    /// Checks what the types cannot.
    ///
    /// # Errors
    /// If its settings do not go together.
    pub fn check(&self) -> Result<(), String> {
        match (self.kind, self.matches.is_empty(), &self.format) {
            (PluginKind::Transform, false, None) => {}
            (PluginKind::Transform, ..) => {
                return Err("a transform needs `match`, not `format`".into());
            }
            (PluginKind::Renderer, ..) if !self.syntax.is_empty() => {
                return Err("only a transform can have `syntax`".into());
            }
            (PluginKind::Renderer, true, Some(format)) if is_extension(format) => {}
            (PluginKind::Renderer, true, Some(format)) => {
                return Err(format!("{format:?} is not lowercase letters and digits"));
            }
            (PluginKind::Renderer, ..) => {
                return Err("a renderer needs `format`, not `match`".into());
            }
        }
        self.matches.iter().try_for_each(Match::check)?;
        match (self.command.is_empty(), self.runtime, &self.main) {
            (false, None, None) | (true, Some(_), Some(_)) => Ok(()),
            _ => Err("needs either `command`, or `runtime` and `main`".into()),
        }
    }

    /// What both plugins do, of the things that only one can do first.
    #[must_use]
    pub fn shares(&self, other: &Self) -> Option<String> {
        if self.kind == PluginKind::Renderer && self.format == other.format {
            let format = self.format.as_deref().unwrap_or_default();
            return Some(format!("write {format}"));
        }
        let mut languages = self.languages();
        let shared = languages.find(|language| {
            let mut others = other.languages();
            others.any(|other| other.eq_ignore_ascii_case(language))
        })?;
        Some(format!("match {shared} code"))
    }

    /// What the plugin is for, in a few words.
    #[must_use]
    pub fn purpose(&self) -> String {
        if let Some(format) = &self.format {
            return format!("writes {format}");
        }
        let wanted = self.matches.iter().map(|wanted| match &wanted.lang {
            Some(lang) => format!("{lang} code"),
            None => wanted.kind.clone(),
        });
        format!("replaces {}", wanted.collect::<Vec<_>>().join(", "))
    }

    fn languages(&self) -> impl Iterator<Item = &str> {
        let matches = self.matches.iter();
        matches.filter_map(|wanted| wanted.lang.as_deref())
    }
}

fn is_extension(format: &str) -> bool {
    let is_right = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    !format.is_empty() && format.chars().all(is_right)
}
