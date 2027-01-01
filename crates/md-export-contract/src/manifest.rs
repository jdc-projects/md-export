use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::{CONTRACT, ImageFormat, Match, Syntax};

/// What `downloads` may be for: these computers, or all of them.
const PLATFORMS: [&str; 7] = [
    "any",
    "linux-arm64",
    "linux-x64",
    "macos-arm64",
    "macos-x64",
    "windows-arm64",
    "windows-x64",
];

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
    /// For a renderer: the types of image it takes besides SVG, PNG and JPEG. Without them, GIF and WebP images become PNG.
    #[serde(default)]
    pub images: Vec<ImageFormat>,
    /// For a renderer: what it draws besides the nodes of Markdown. The core turns the rest into those. By default boxes.
    /// One that says so gets lists of contents from the core.
    #[serde(default)]
    #[schemars(with = "Option<Vec<String>>")]
    pub draws: Option<Vec<Part>>,
    /// A program and its arguments, unless there is a `runtime`. One with a path separator is relative to the plugin's
    /// directory.
    #[serde(default)]
    pub command: Vec<String>,
    /// What runs `main`, instead of a `command`. It comes with md-export.
    pub runtime: Option<Runtime>,
    /// The script for `runtime`, in the plugin's directory.
    pub main: Option<String>,
    /// Whether it can answer several requests, each a line, until its input ends. Otherwise it gets one.
    #[serde(default)]
    pub reuse: bool,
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
    /// Options that a design sets unless the user does, each with what it takes from the design.
    #[serde(default)]
    pub design: BTreeMap<String, FromDesign>,
    /// Options without a default.
    #[serde(default)]
    pub required: Vec<String>,
    /// Archives to unpack over the plugin's directory when it is installed from a Git repository, for each platform, such
    /// as `macos-arm64`, or for `any` other.
    #[serde(default)]
    pub downloads: BTreeMap<String, Download>,
}

/// What an option can take from a design. Lengths are such as `20mm`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FromDesign {
    BodyFont,
    HeadingFont,
    CodeFont,
    /// The size of text.
    Size,
    Paper,
    Margin,
}

/// A `.zip`, `.tar.gz` or `.tgz` from the same trusted place as the plugin's repository.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Download {
    pub url: String,
    /// Of the archive, in hexadecimal. Without it, the first one downloaded is taken on trust.
    #[schemars(regex(pattern = "^[0-9a-fA-F]{64}$"))]
    pub sha256: Option<String>,
}

/// What a document can hold that Markdown has no node for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// A `containerDirective`.
    Box,
    /// One with `columns`.
    Columns,
    /// The number of the page that a link leads to, and dots before it.
    Page,
    /// The numbers of headings, which others get as text.
    Numbers,
    /// A paragraph with `caption`, in a `containerDirective` that has nothing else to draw.
    Captions,
    /// The colours of code. Others get it without.
    Code,
    /// One that a later version of md-export knows.
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Runtime {
    Bun,
}

/// What `downloads` calls the kind of computer this runs on, such as `macos-arm64`.
#[must_use]
pub fn platform() -> String {
    let processor = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        other => other,
    };
    format!("{}-{processor}", std::env::consts::OS)
}

fn yes() -> bool {
    true
}

impl Manifest {
    /// Whether a renderer draws this. Every one had to draw boxes before it could say what it draws.
    #[must_use]
    pub fn is_drawing(&self, part: Part) -> bool {
        self.draws
            .as_ref()
            .map_or(part == Part::Box, |draws| draws.contains(&part))
    }

    /// Checks what the types cannot.
    ///
    /// # Errors
    /// If its settings do not go together.
    pub fn check(&self) -> Result<(), String> {
        match (self.kind, self.matches.is_empty(), &self.format) {
            (PluginKind::Transform, ..) if !self.images.is_empty() => {
                return Err("only a renderer can have `images`".into());
            }
            (PluginKind::Transform, ..) if self.draws.is_some() => {
                return Err("only a renderer can have `draws`".into());
            }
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
        if let Some(option) = self
            .design
            .keys()
            .find(|key| !self.defaults.contains_key(*key))
        {
            return Err(format!("design.{option}: not one of `defaults`"));
        }
        self.check_downloads()?;
        match (self.command.is_empty(), self.runtime, &self.main) {
            (false, None, None) | (true, Some(_), Some(_)) => Ok(()),
            _ => Err("needs either `command`, or `runtime` and `main`".into()),
        }
    }

    fn check_downloads(&self) -> Result<(), String> {
        for (platform, download) in &self.downloads {
            if !PLATFORMS.contains(&platform.as_str()) {
                let known = PLATFORMS.join(", ");
                return Err(format!(
                    "downloads.{platform}: unknown; expected one of: {known}"
                ));
            }
            let is_sum =
                |sum: &String| sum.len() == 64 && sum.chars().all(|c| c.is_ascii_hexdigit());
            if !download.sha256.as_ref().is_none_or(is_sum) {
                return Err(format!(
                    "downloads.{platform}.sha256: must be 64 hexadecimal digits"
                ));
            }
        }
        Ok(())
    }

    /// The archive for this computer and the name it is under, if the plugin has any.
    ///
    /// # Errors
    /// If it has some, but none for this computer.
    pub fn download(&self) -> Result<Option<(&str, &Download)>, String> {
        let platform = platform();
        let found = self.downloads.get_key_value(&platform);
        let found = found.or_else(|| self.downloads.get_key_value("any"));
        if found.is_none() && !self.downloads.is_empty() {
            let names: Vec<_> = self.downloads.keys().map(String::as_str).collect();
            let names = names.join(", ");
            return Err(format!("has no download for {platform}, only: {names}"));
        }
        Ok(found.map(|(name, download)| (name.as_str(), download)))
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
