//! Reads designs, which say how documents look in every format.

mod base;
mod check;
mod layers;
mod look;
mod options;
mod start;

use std::{
    fmt::Display,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use md_export_contract::{DESIGN, Design, DesignFile, DesignOption};
use serde_json::Value;

use crate::{
    Error, SettingsFormat,
    config::{Table, wrong},
    files::Listener,
    fonts,
    format::{check_filled, join},
    frame::Frame,
    git::LocateDesign,
};

pub(crate) use look::{Drawn, SIZES, line, within};
pub(crate) use options::{has, option, setting};

use base::{Base, Place};
use check::{check, check_offered, join_all};
use layers::{lay, place_logo, with_named_colours};
use look::resolve;

/// What a design that names no other starts from, and what applies without one.
const PLAIN: &str = "plain";
const FILE: &str = "design.yaml";
const LARGEST: u64 = 1 << 20;
/// Of designs that extend each other.
const DEEPEST: usize = 20;

/// All that a design says.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Whole {
    /// What plugins get.
    pub(crate) design: Design,
    pub(crate) frame: Frame,
    /// Those from Google Fonts that it needs.
    pub(crate) fonts: Vec<String>,
}

impl Whole {
    /// What plugins get, if it says anything of what they draw.
    pub(crate) fn look(&self) -> Option<&Design> {
        Some(&self.design).filter(|design| **design != Design::default())
    }
}

/// Where designs are.
#[derive(Clone, Debug)]
pub(crate) struct Designs {
    /// Of those that came with md-export, each in a folder with its name.
    pub(crate) installed: PathBuf,
    /// Of the user's own, each in a folder with its name too, if there is a place for them.
    pub(crate) own: Option<PathBuf>,
    /// Of those from Git repositories.
    pub(crate) git: LocateDesign,
    pub(crate) listener: Listener,
}

/// A design that a config can name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedDesign {
    pub name: String,
    pub folder: PathBuf,
    /// Whether it came with md-export.
    pub is_ours: bool,
    /// What can be changed in it, or what is wrong with it.
    pub options: Result<Vec<&'static str>, String>,
}

/// The settings of a design and of all that it extends.
#[derive(Default)]
struct Layers {
    settings: Table,
    offered: Vec<DesignOption>,
    /// From Google Fonts.
    fonts: Vec<String>,
}

impl Designs {
    /// The design that `given` names or changes. Relative paths start in `folder`. There is none for one that sets nothing.
    pub(crate) fn read(
        &self,
        given: &Value,
        key: &str,
        folder: &Path,
    ) -> Result<Option<Whole>, Error> {
        let fail = |message: String| wrong(key, message);
        let (base, changes) = match given {
            Value::Object(changes) if !changes.contains_key("git") => {
                let mut changes = changes.clone();
                let base = match changes.shift_remove("extends") {
                    Some(base) => Base::read(&base, &join(key, "extends"))?,
                    None => Base::plain(),
                };
                (base, changes)
            }
            given => (Base::read(given, key)?, Table::new()),
        };
        let around = Place::new(folder);
        let place = self.locate(&base, &around).map_err(fail)?;
        let Layers {
            settings,
            offered,
            fonts,
        } = self.layers(&place, &mut vec![]).map_err(fail)?;
        check_offered(&changes, &offered, &base.to_string(), key)?;
        check(&changes).map_err(|(at, message)| wrong(&join_all(key, &at), message))?;
        let mut changes = changes;
        place_logo(&mut changes, folder, &self.listener)
            .map_err(|message| wrong(&join(key, "logo"), message))?;
        let settings = with_named_colours(lay(settings, changes));
        let file: DesignFile =
            serde_json::from_value(settings.into()).map_err(|error| fail(error.to_string()))?;
        let whole = Whole {
            fonts,
            ..resolve(&file).map_err(fail)?
        };
        Ok((whole != Whole::default()).then_some(whole))
    }

    /// Reads the design in a folder. `seen` has the folders of those that led here.
    fn layers(&self, place: &Place, seen: &mut Vec<PathBuf>) -> Result<Layers, String> {
        let folder = &place.folder;
        let path = folder.join(FILE);
        self.listener.tell(&path);
        let fail = |message: &dyn Display| format!("{}: {message}", path.display());
        let real = folder.canonicalize().map_err(|error| fail(&error))?;
        if seen.contains(&real) {
            return Err(fail(&"extends itself"));
        }
        if seen.len() > DEEPEST {
            return Err(fail(&format!(
                "more than {DEEPEST} designs extend each other"
            )));
        }
        seen.push(real);
        let mut own = read_file(&path).map_err(|message| fail(&message))?;
        place_logo(&mut own, folder, &self.listener)
            .map_err(|message| fail(&format!("logo: {message}")))?;
        let base = own.get("extends");
        let base = base.map(|base| Base::read(base, "extends")).transpose();
        let base = base.map_err(|error| fail(&error))?;
        let file: DesignFile =
            serde_json::from_value(own.clone().into()).map_err(|error| fail(&error))?;
        own.shift_remove("extends");
        let own_fonts = own.shift_remove("fonts");
        let own_fonts = own_fonts.map_or(Ok(vec![]), |fonts| fonts::names(&fonts));
        let own_fonts = own_fonts.map_err(|error| fail(&error))?;
        // The one that all others start from.
        let is_first = base.is_none() && *folder == self.installed.join(PLAIN);
        let mut base = if is_first {
            Layers::default()
        } else {
            let base = base.unwrap_or_else(Base::plain);
            let place = self.locate(&base, place);
            let place = place.map_err(|message| fail(&format!("extends: {message}")))?;
            self.layers(&place, seen)?
        };
        fonts::add(&mut base.fonts, &own_fonts);
        let merged = lay(base.settings, own);
        // Also here, as a mistake may only show with what it extends, and this file is then the one to change.
        let whole: DesignFile =
            serde_json::from_value(merged.clone().into()).map_err(|error| fail(&error))?;
        resolve(&whole).map_err(|message| fail(&message))?;
        Ok(Layers {
            settings: merged,
            offered: file.options.unwrap_or(base.offered),
            fonts: base.fonts,
        })
    }

    fn own_names(&self) -> Result<Vec<String>, String> {
        let Some(own) = &self.own else {
            return Ok(vec![]);
        };
        match names(own) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(format!("{}: {error}", own.display()))
            }
            names => Ok(names.unwrap_or_default()),
        }
    }

    /// The name of ours that is the same but for capital letters.
    pub(crate) fn ours_like(&self, name: &str) -> Option<String> {
        let ours = names(&self.installed).unwrap_or_default();
        ours.into_iter()
            .find(|ours| ours.to_lowercase() == name.to_lowercase())
    }

    /// Ours, and then the user's own.
    pub(crate) fn list(&self) -> Result<Vec<NamedDesign>, String> {
        let entry = |name: String, place: &Path, is_ours| NamedDesign {
            folder: place.join(&name),
            is_ours,
            options: self.options(&name),
            name,
        };
        let ours = names(&self.installed).unwrap_or_default();
        let ours = ours
            .into_iter()
            .map(|name| entry(name, &self.installed, true));
        let place = self.own.as_deref().unwrap_or(Path::new(""));
        let own = self.own_names()?;
        let own = own.into_iter().map(|name| entry(name, place, false));
        Ok(ours.chain(own).collect())
    }

    /// What can be changed in a design. Fails if anything in it is wrong.
    pub(crate) fn options(&self, name: &str) -> Result<Vec<&'static str>, String> {
        let Layers { offered, .. } = self.named(name)?;
        Ok(offered.into_iter().map(DesignOption::name).collect())
    }

    /// The text of a new design that extends the one called `base`, which it names as `extends`.
    pub(crate) fn start(&self, base: &str, extends: &str) -> Result<String, String> {
        let Layers { settings, .. } = self.named(base)?;
        Ok(start::text(base, extends, &settings))
    }

    /// The one with a name or path, which starts in the current directory.
    fn named(&self, name: &str) -> Result<Layers, String> {
        let place = self.locate(&Base::Named(name.into()), &Place::new(""))?;
        self.layers(&place, &mut vec![])
    }

    /// The folder of the design that `given` names or changes.
    pub(crate) fn place(&self, given: &Value, folder: &Path) -> Option<PathBuf> {
        let base = match given.get("extends") {
            Some(base) => Base::read(base, ""),
            None if given.is_object() && given.get("git").is_none() => Ok(Base::plain()),
            None => Base::read(given, ""),
        };
        let place = self.locate(&base.ok()?, &Place::new(folder)).ok()?;
        Some(place.folder)
    }
}

/// The designs in a folder.
fn names(folder: &Path) -> io::Result<Vec<String>> {
    let entries = fs::read_dir(folder)?.flatten();
    let mut names: Vec<_> = entries
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !is_path(name))
        .collect();
    names.sort_unstable();
    Ok(names)
}

fn taken(name: &str, own: &Path) -> String {
    let own = own.display();
    format!("{own} has the name of a design of md-export, {name:?}; give it another")
}

/// Whether it says where a design is, instead of naming one.
#[must_use]
pub fn is_path(name: &str) -> bool {
    name.starts_with('.') || name.contains(['/', '\\'])
}

fn read_file(path: &Path) -> Result<Table, String> {
    if !fs::metadata(path)
        .map_err(|error| error.to_string())?
        .is_file()
    {
        return Err("not an ordinary file".into());
    }
    let mut text = String::new();
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    let length = file
        .take(LARGEST + 1)
        .read_to_string(&mut text)
        .map_err(|error| error.to_string())?;
    if length as u64 > LARGEST {
        return Err("larger than 1 MB".into());
    }
    let settings = SettingsFormat::Yaml
        .read(&text)
        .map_err(|error| error.to_string())?;
    // First, as nothing else can be judged without it.
    match settings.get("version") {
        Some(version) if *version == DESIGN => {}
        Some(other) => {
            return Err(format!(
                "version: {:.20} is not supported, only {DESIGN}",
                other.to_string()
            ));
        }
        None => return Err(format!("version: missing; add `version: {DESIGN}`")),
    }
    check_filled(&settings, "").map_err(|error| error.to_string())?;
    check(&settings).map_err(|(at, message)| format!("{}: {message}", join_all("", &at)))?;
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::colours::{contrast, contrast_in_box, title_ink};

    fn ours() -> Designs {
        Designs {
            installed: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../designs"),
            own: None,
            git: LocateDesign::default(),
            listener: Listener::default(),
        }
    }

    fn check_contrast(design: &Design, name: &str) {
        let text = design.colours.text.as_ref();
        let mut pairs = vec![
            ("text", text, None),
            ("text on soft", text, design.colours.soft.as_ref()),
            ("link", design.colours.link.as_ref(), None),
            ("quiet", design.colours.quiet.as_ref(), None),
        ];
        let levels = design.headings.iter();
        let levels = levels.flat_map(|it| [&it.h1, &it.h2, &it.h3, &it.h4, &it.h5, &it.h6]);
        pairs.extend(
            levels
                .flatten()
                .map(|look| ("heading", look.colour.as_ref(), look.fill.as_ref())),
        );
        if let Some(tables) = &design.tables {
            pairs.push(("stripes", text, tables.stripes.as_ref()));
            let link = design.colours.link.as_ref();
            pairs.push(("link on stripes", link, tables.stripes.as_ref()));
            let header = tables.header.iter();
            pairs.extend(header.map(|it| ("header", it.colour.as_ref(), it.fill.as_ref())));
        }
        if let Some(quotes) = &design.quotes {
            pairs.push(("quote", quotes.colour.as_ref(), None));
        }
        if let Some(subtitle) = &design.subtitle {
            pairs.push(("subtitle", subtitle.colour.as_ref(), None));
        }
        if let Some(captions) = &design.captions {
            pairs.push(("caption", captions.colour.as_ref(), None));
        }
        if let Some(code) = &design.code {
            pairs.push(("code", text, code.fill.as_ref()));
        }
        for (part, ink, back) in pairs {
            // What a design leaves out, formats draw as they do without one.
            if let Some(ink) = ink {
                let contrast = contrast(ink, back);
                assert!(contrast >= 4.5, "{name}: {part}: {contrast:.2}");
            }
        }
        let is_tinted = design
            .boxes
            .as_ref()
            .is_none_or(|boxes| boxes.tint != Some(false));
        if let Some(link) = design.colours.link.as_ref().filter(|_| is_tinted) {
            let contrast = contrast_in_box(link);
            assert!(contrast >= 4.5, "{name}: link in a box: {contrast:.2}");
        }
        if let Some(boxes) = &design.boxes
            && let Some(colour) = &boxes.colour
            && boxes.title_fill == Some(true)
        {
            let ink = title_ink(colour, &design.colours, true);
            let contrast = contrast(ink.as_ref().unwrap_or(colour), Some(colour));
            assert!(contrast >= 4.5, "{name}: title of a box: {contrast:.2}");
        }
    }

    #[test]
    fn text_is_readable_in_every_design_and_colour() {
        let designs = ours();
        let names = names(&designs.installed).unwrap();
        assert_eq!(names.len(), 7);
        let hard = ["#ffff00", "#ffffff", "#000000", "#808080", "#0000ff"];
        let read = |given: &Value| designs.read(given, "design", Path::new("")).unwrap();
        let pairs = hard.iter().flat_map(|one| hard.map(|other| (*one, other)));
        let pairs: Vec<_> = pairs.collect();
        for name in names {
            if let Some(own) = read(&json!(name)) {
                check_contrast(&own.design, &name);
            }
            for (primary, secondary) in &pairs {
                let given = json!({ "extends": name, "primary": primary, "secondary": secondary, "text": secondary });
                check_contrast(&read(&given).unwrap().design, &given.to_string());
                let mut striped = given;
                striped["table_style"] = "striped".into();
                check_contrast(&read(&striped).unwrap().design, &striped.to_string());
            }
        }
    }

    #[test]
    fn plain_changes_nothing() {
        let design = ours().read(&json!("plain"), "design", Path::new(""));
        assert_eq!(design.unwrap(), None);
    }
}
