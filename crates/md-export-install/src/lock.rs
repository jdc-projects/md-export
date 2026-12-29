use std::collections::BTreeMap;

use md_export_core::{FontStyle, GitPlugin, GitSource};
use serde::{Deserialize, Serialize};

use crate::{Wanted, WantedDesign, git::is_commit, google::Face};

const VERSION: u32 = 1;

/// What the `ref` of each plugin and design led to when it was installed, and the files of each font, so that installing again gives the
/// same.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    version: u32,
    plugins: BTreeMap<String, Locked>,
    /// Left out without any, as versions before 2.1 do not know it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    fonts: BTreeMap<String, LockedFont>,
    /// The same for versions before 2.5.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    designs: Vec<LockedDesign>,
}

/// What a design's `ref` led to. Several may be in one repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LockedDesign {
    git: String,
    #[serde(rename = "ref")]
    reference: String,
    pub(crate) commit: String,
}

impl LockedDesign {
    pub(crate) fn new(wanted: &WantedDesign) -> Self {
        Self {
            git: wanted.source.git.clone(),
            reference: wanted.source.reference.clone(),
            commit: wanted.commit.clone(),
        }
    }

    fn is_of(&self, source: &GitSource) -> bool {
        is_of(source, &self.git, &self.reference, &self.commit)
    }
}

/// Whether an entry is still that of `source`, whose config may have changed since. A commit in the config always wins.
fn is_of(source: &GitSource, git: &str, reference: &str, commit: &str) -> bool {
    let is_right = !is_commit(&source.reference) || source.reference.eq_ignore_ascii_case(commit);
    git == source.git && reference == source.reference && is_right
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Locked {
    git: String,
    #[serde(rename = "ref")]
    reference: String,
    pub(crate) commit: String,
    /// Those for which the manifest has no checksum, by platform.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) downloads: BTreeMap<String, Downloaded>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Downloaded {
    pub(crate) url: String,
    pub(crate) sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LockedFont {
    /// Its SPDX identifier, if it is a known one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) licence: Option<String>,
    pub(crate) files: Vec<LockedFontFile>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LockedFontFile {
    pub(crate) weight: u16,
    pub(crate) style: FontStyle,
    url: String,
    pub(crate) sha256: String,
}

impl LockedFontFile {
    pub(crate) fn new(face: &Face, sha256: String) -> Self {
        let Face { weight, style, url } = face.clone();
        Self {
            weight,
            style,
            url,
            sha256,
        }
    }

    pub(crate) fn face(&self) -> Face {
        Face {
            weight: self.weight,
            style: self.style,
            url: self.url.clone(),
        }
    }

    /// That of the file where it is installed.
    pub(crate) fn name(&self) -> String {
        let style = match self.style {
            FontStyle::Normal => "normal",
            FontStyle::Italic => "italic",
        };
        format!("{}-{style}.ttf", self.weight)
    }
}

impl Locked {
    /// That of the download for this computer.
    pub(crate) fn sum(&self) -> Option<&str> {
        let platform = md_export_contract::platform();
        let found = self.downloads.get(&platform);
        let found = found.or_else(|| self.downloads.get("any"));
        found.map(|download| download.sha256.as_str())
    }
}

impl Default for Lock {
    fn default() -> Self {
        Self {
            version: VERSION,
            plugins: BTreeMap::new(),
            fonts: BTreeMap::new(),
            designs: vec![],
        }
    }
}

impl Lock {
    /// # Errors
    /// If it is not a lock file, or one of a later version.
    pub fn parse(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Version {
            version: u32,
        }
        let Version { version } = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if version != VERSION {
            return Err(format!(
                "version {version} is not supported, only {VERSION}"
            ));
        }
        let lock: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        for (name, locked) in &lock.plugins {
            if !is_commit(&locked.commit) {
                return Err(format!("the commit of {name} is not 40 hexadecimal digits"));
            }
        }
        for design in &lock.designs {
            if !is_commit(&design.commit) {
                let git = &design.git;
                return Err(format!("the commit of {git} is not 40 hexadecimal digits"));
            }
        }
        for (name, font) in &lock.fonts {
            if font.files.is_empty() {
                return Err(format!("{name} has no files"));
            }
            if let Some(file) = font
                .files
                .iter()
                .find(|file| !(1..=1000).contains(&file.weight))
            {
                let weight = file.weight;
                return Err(format!(
                    "{name} has the weight {weight}, not one from 1 to 1000"
                ));
            }
        }
        Ok(lock)
    }

    /// # Panics
    /// Never, as every name is text.
    #[must_use]
    pub fn text(&self) -> String {
        let text = serde_json::to_string_pretty(self).expect("every name is text");
        text + "\n"
    }

    /// Forgets the plugins that a config no longer has.
    pub fn keep_only(&mut self, plugins: &[GitPlugin]) {
        let is_used = |name: &String| plugins.iter().any(|plugin| plugin.name == *name);
        self.plugins.retain(|name, _| is_used(name));
    }

    /// The same for fonts.
    pub fn keep_only_fonts(&mut self, families: &[String]) {
        self.fonts.retain(|family, _| families.contains(family));
    }

    /// The same for designs.
    pub fn keep_only_designs(&mut self, sources: &[GitSource]) {
        self.designs
            .retain(|design| sources.iter().any(|source| design.is_of(source)));
    }

    pub(crate) fn design(&self, source: &GitSource) -> Option<&LockedDesign> {
        self.designs.iter().find(|design| design.is_of(source))
    }

    /// Notes the commit of a design that is installed.
    pub fn note_design(&mut self, wanted: &WantedDesign) {
        self.put_design(LockedDesign::new(wanted));
    }

    /// So that nothing leads to one that an update no longer has.
    pub fn forget_designs(&mut self) {
        self.designs.clear();
    }

    fn put_design(&mut self, design: LockedDesign) {
        let is_same =
            |known: &LockedDesign| known.git == design.git && known.reference == design.reference;
        self.designs.retain(|known| !is_same(known));
        self.designs.push(design);
        // So that the file does not depend on what was installed first.
        self.designs
            .sort_by(|one, other| (&one.git, &one.reference).cmp(&(&other.git, &other.reference)));
    }

    pub(crate) fn font(&self, family: &str) -> Option<&LockedFont> {
        self.fonts.get(family)
    }

    pub(crate) fn put_font(&mut self, family: &str, font: LockedFont) {
        self.fonts.insert(family.into(), font);
    }

    /// Whether installing this adds nothing here, apart from a checksum for another kind of computer.
    #[must_use]
    pub fn has(&self, wanted: &Wanted) -> bool {
        let locked = self.of(&wanted.plugin);
        locked.is_some_and(|locked| locked.commit == wanted.commit)
    }

    /// What there is for a plugin, unless its config has changed since.
    pub(crate) fn of(&self, plugin: &GitPlugin) -> Option<&Locked> {
        let locked = self.plugins.get(&plugin.name)?;
        is_of(
            &plugin.source,
            &locked.git,
            &locked.reference,
            &locked.commit,
        )
        .then_some(locked)
    }

    /// The entry for a plugin about to be installed, with the checksums already known for that commit.
    pub(crate) fn start(&self, wanted: &Wanted) -> Locked {
        let plugin = &wanted.plugin;
        let known = self.of(plugin);
        let known = known.filter(|locked| locked.commit == wanted.commit);
        Locked {
            git: plugin.source.git.clone(),
            reference: plugin.source.reference.clone(),
            commit: wanted.commit.clone(),
            downloads: known.map_or_else(BTreeMap::new, |locked| locked.downloads.clone()),
        }
    }

    pub(crate) fn put(&mut self, name: &str, locked: Locked) {
        self.plugins.insert(name.into(), locked);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = r#"{
  "version": 1,
  "plugins": {
    "a": {
      "git": "https://github.com/someone/a",
      "ref": "main",
      "commit": "0123456789abcdef0123456789abcdef01234567"
    }
  }
}
"#;

    #[test]
    fn it_reads_what_it_writes() {
        assert_eq!(Lock::parse(TEXT).unwrap().text(), TEXT);
    }

    #[test]
    fn one_it_cannot_use_is_an_error() {
        for (from, to) in [
            ("\"version\": 1", "\"version\": 2"),
            (
                "0123456789abcdef0123456789abcdef01234567",
                "../../elsewhere",
            ),
            ("\"ref\"", "\"branch\""),
            ("{", ""),
        ] {
            assert!(Lock::parse(&TEXT.replacen(from, to, 1)).is_err(), "{to}");
        }
    }

    #[test]
    fn a_change_to_the_config_asks_again() {
        let lock = Lock::parse(TEXT).unwrap();
        let mut plugin = GitPlugin {
            name: "a".into(),
            source: GitSource {
                git: "https://github.com/someone/a".into(),
                reference: "main".into(),
                path: None,
            },
        };
        assert!(lock.of(&plugin).is_some());
        plugin.source.reference = "other".into();
        assert!(lock.of(&plugin).is_none());

        let [commit, other] = ["0123456789abcdef", "f123456789abcdef"]
            .map(|start| format!("{start}0123456789abcdef01234567"));
        for (locked, is_right) in [(&commit, true), (&other, false)] {
            let text = TEXT.replace("main", locked);
            plugin.source.reference.clone_from(locked);
            assert_eq!(Lock::parse(&text).unwrap().of(&plugin).is_some(), is_right);
        }
    }
}
