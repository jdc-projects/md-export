//! Reads designs, which say how documents look in every format.

mod base;
mod start;

use std::{
    fmt::Display,
    fs,
    io::{self, Read},
    ops::RangeInclusive,
    path::{Path, PathBuf},
};

use md_export_contract::{
    BodyLook, BoxesLook, CaptionLook, CodeLook, Colour, DESIGN, Design, DesignFile, DesignOption,
    FromDesign, HeadingLook, LeadLook, Length, Levels, Line, LogoPicture, OtherColours, PageLook,
    Palette, QuoteLook, RunningText, Shade, Slots, Spacing, TableHeader, TableLook,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::{
    Error, SettingsFormat,
    colours::{Colours, shade},
    config::{Table, put_over, wrong},
    fonts,
    format::{check_filled, join},
    frame::Frame,
    git::LocateDesign,
    parts::is_relative,
};

use base::{Base, Place};

/// What a design that names no other starts from, and what applies without one.
const PLAIN: &str = "plain";
const FILE: &str = "design.yaml";
const LARGEST: u64 = 1 << 20;
/// Of designs that extend each other.
const DEEPEST: usize = 20;

pub(crate) const SIZES: RangeInclusive<f64> = 0.5..=8.0;
const SPACES: RangeInclusive<f64> = 0.0..=20.0;
const TEXT_SIZES: RangeInclusive<f64> = 4.0..=48.0;
/// In points: 200mm.
const MARGINS: RangeInclusive<f64> = 0.0..=567.0;
const WIDTHS: RangeInclusive<f64> = 0.0..=40.0;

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
        place_logo(&mut changes, folder).map_err(|message| wrong(&join(key, "logo"), message))?;
        let settings = lay(settings, changes);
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
        place_logo(&mut own, folder).map_err(|message| fail(&format!("logo: {message}")))?;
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

/// Puts a design over the one that it extends. Colours that go by another then go by the new one.
fn lay(mut lower: Table, upper: Table) -> Table {
    let sets = |name: &str| upper.contains_key(name);
    if sets("primary") && !sets("secondary") {
        lower.shift_remove("secondary");
    }
    if (sets("primary") || sets("secondary")) && !sets("accent") {
        lower.shift_remove("accent");
    }
    let mut upper = upper;
    let options = ["corners", "align", "table_style"];
    let options = options.map(|option| (option, upper.shift_remove(option)));
    for (option, choice) in options {
        if let Some(choice) = choice.as_ref().and_then(Value::as_str) {
            let has_soft = [&lower, &upper].iter().any(|it| has_soft(it));
            lower = put_over(
                without_old(lower, choice),
                details(option, choice, has_soft),
            );
        }
    }
    put_over(lower, upper)
}

/// Gives the file of a logo its whole path, as another design or a config may take it from this one. It must be in `folder`.
fn place_logo(settings: &mut Table, folder: &Path) -> Drawn<()> {
    let file = match settings.get_mut("logo") {
        Some(Value::Object(logo)) => logo.get_mut("file"),
        // So that another design can change the rest of it.
        Some(logo @ Value::String(_)) => {
            *logo = json!({ "file": logo.take() });
            logo.get_mut("file")
        }
        _ => None,
    };
    let Some(Value::String(file)) = file else {
        return Ok(());
    };
    let here = if folder == Path::new("") {
        Path::new(".")
    } else {
        folder
    };
    // First, as even looking for one on another computer could tell that who is asking.
    if !is_relative(file) {
        return Err(format!("{file}: outside the folder"));
    }
    let missing = |_| format!("{file}: not found");
    let path = here.join(&*file).canonicalize().map_err(missing)?;
    let here = here.canonicalize().map_err(missing)?;
    if !path.starts_with(here) {
        return Err(format!("{file}: outside the folder"));
    }
    let path = path
        .to_str()
        .ok_or_else(|| format!("{file}: a name that is not text"))?;
    *file = path.into();
    Ok(())
}

fn has_soft(settings: &Table) -> bool {
    let colours = settings.get("colours");
    colours.is_some_and(|colours| colours.get("soft").is_some())
}

/// Takes from a design what tables of another style do not have.
fn without_old(mut design: Table, choice: &str) -> Table {
    let is_table_style = ["minimal", "lines", "striped", "grid"].contains(&choice);
    if is_table_style && let Some(Value::Object(tables)) = design.get_mut("tables") {
        tables.shift_remove("stripes");
        if choice == "minimal"
            && let Some(Value::Object(header)) = tables.get_mut("header")
        {
            header.shift_remove("fill");
        }
    }
    design
}

/// The settings that a choice of an option stands for.
fn details(option: &str, choice: &str, has_soft: bool) -> Table {
    let line = json!({ "width": "0.75pt", "colour": "line" });
    let soft = if has_soft {
        json!("soft")
    } else {
        json!({ "light": "#f2f4f6", "dark": "#1b212a" })
    };
    let settings = match (option, choice) {
        ("corners", choice) => {
            let radius = if choice == "round" { "6pt" } else { "0pt" };
            json!({ "boxes": { "radius": radius }, "code": { "radius": radius } })
        }
        ("align", "justified") => json!({ "body": { "align": "justify" } }),
        ("align", _) => json!({ "body": { "align": "start" } }),
        (_, "minimal") => json!({ "tables": { "lines": "none", "header": { "line": line } } }),
        (_, "striped") => {
            json!({ "tables": { "lines": "none", "stripes": soft, "header": { "line": line } } })
        }
        (_, "grid") => json!({ "tables": { "lines": "all", "line": line } }),
        _ => json!({ "tables": { "lines": "rows", "line": line } }),
    };
    match settings {
        Value::Object(settings) => settings,
        _ => Table::new(),
    }
}

fn check_offered(
    changes: &Table,
    offered: &[DesignOption],
    name: &str,
    key: &str,
) -> Result<(), Error> {
    let names: Vec<_> = offered.iter().map(|option| option.name()).collect();
    match changes
        .keys()
        .find(|change| !names.contains(&change.as_str()))
    {
        None => Ok(()),
        Some(change) if names.is_empty() => Err(wrong(
            &join(key, change),
            format!("{name} has nothing to change"),
        )),
        Some(change) => {
            let message = format!(
                "not something to change in {name}, only: {}",
                names.join(", ")
            );
            Err(wrong(&join(key, change), message))
        }
    }
}

fn join_all(key: &str, at: &[String]) -> String {
    at.iter().fold(key.to_owned(), |key, name| join(&key, name))
}

/// What an option can take from a design, if that has it.
pub(crate) fn option(design: &Design, from: FromDesign) -> Option<Value> {
    let length = |points: f64| format!("{}pt", (points * 1000.0).round() / 1000.0);
    let text = match from {
        FromDesign::BodyFont => design.body_font.clone(),
        FromDesign::HeadingFont => design.heading_font.clone(),
        FromDesign::CodeFont => design.code_font.clone(),
        FromDesign::Size => design.body.as_ref()?.size.map(length),
        FromDesign::Paper => design.page.as_ref()?.paper.clone(),
        FromDesign::Margin => design.page.as_ref()?.margin.map(length),
    };
    text.map(Value::from)
}

/// What a `design.yaml` calls it.
pub(crate) fn setting(from: FromDesign) -> &'static str {
    match from {
        FromDesign::BodyFont => "body_font",
        FromDesign::HeadingFont => "heading_font",
        FromDesign::CodeFont => "code_font",
        FromDesign::Size => "body.size",
        FromDesign::Paper => "page.paper",
        FromDesign::Margin => "page.margin",
    }
}

type Mistake = (Vec<String>, String);

/// Checks each setting by itself, to say which is wrong.
fn check(settings: &Table) -> Result<(), Mistake> {
    // What reads that says better what is wrong with it.
    for (name, value) in settings.iter().filter(|(name, _)| *name != "extends") {
        if let Value::Object(inside) = value {
            check_section(&[name], inside)?;
        }
        let alone = Table::from_iter([
            ("version".into(), DESIGN.into()),
            (name.clone(), value.clone()),
        ]);
        read_as::<DesignFile>(alone, &[name])?;
    }
    Ok(())
}

fn check_section(at: &[&str], settings: &Table) -> Result<(), Mistake> {
    for (name, value) in settings {
        let inner = [at, &[name]].concat();
        if let Value::Object(inside) = value {
            check_section(&inner, inside)?;
        }
        let alone = Table::from_iter([(name.clone(), value.clone())]);
        match at {
            ["colours"] => read_as::<OtherColours>(alone, &inner)?,
            ["colours", ..] => {} // `light` and `dark`, which are read as one
            ["page"] => read_as::<PageLook<Length>>(alone, &inner)?,
            ["body"] => read_as::<BodyLook<Shade, Length>>(alone, &inner)?,
            ["body", "lead"] => read_as::<LeadLook<Shade>>(alone, &inner)?,
            ["headings"] => read_as::<Levels<Shade, Length>>(alone, &inner)?,
            ["headings", _] => read_as::<HeadingLook<Shade, Length>>(alone, &inner)?,
            ["tables"] => read_as::<TableLook<Shade, Length>>(alone, &inner)?,
            ["tables", "header"] => read_as::<TableHeader<Shade, Length>>(alone, &inner)?,
            ["boxes"] => read_as::<BoxesLook<Shade, Length>>(alone, &inner)?,
            ["quotes"] => read_as::<QuoteLook<Shade, Length>>(alone, &inner)?,
            ["logo"] => read_as::<LogoPicture>(alone, &inner)?,
            ["header" | "footer"] => read_as::<RunningText>(alone, &inner)?,
            ["above_title"] => read_as::<Slots>(alone, &inner)?,
            ["code"] => read_as::<CodeLook<Shade, Length>>(alone, &inner)?,
            ["captions"] => read_as::<CaptionLook<Shade>>(alone, &inner)?,
            [.., "line" | "bar" | "border" | "line_above" | "line_below"] => {
                read_as::<Line<Shade, Length>>(alone, &inner)?;
            }
            _ => {} // what is around it is wrong too, or a colour
        }
    }
    Ok(())
}

fn read_as<T: DeserializeOwned>(settings: Table, at: &[&str]) -> Result<(), Mistake> {
    let read = serde_json::from_value::<T>(settings.into());
    read.map(drop).map_err(|error| {
        let at = at.iter().map(|name| (*name).to_owned()).collect();
        // A choice has no more to it than its name.
        let message = error.to_string();
        let message = message.replace(
            "expected string or map",
            "expected one of its choices, as text",
        );
        let message = message.replace("expected f64", "expected a number");
        let message = match message.split_once("expected struct ") {
            Some((found, _)) => format!("{found}expected a table of settings"),
            None => message,
        };
        // The key says which.
        let known = message
            .strip_prefix("unknown field `")
            .and_then(|rest| rest.split_once("`, "));
        (
            at,
            known.map_or(message.clone(), |(_, known)| format!("unknown, {known}")),
        )
    })
}

/// Nothing for what sets nothing, so that plugins see only what there is.
fn filled<T: Serialize>(look: T) -> Option<T> {
    let is_empty = serde_json::to_value(&look).is_ok_and(|look| look == Value::from(Table::new()));
    (!is_empty).then_some(look)
}

pub(crate) type Drawn<T> = Result<T, String>;

/// What `work` makes of a part of a design, if there is one and it sets anything.
fn part<A, B: Serialize>(given: Option<&A>, work: impl FnOnce(&A) -> Drawn<B>) -> Drawn<Option<B>> {
    Ok(given.map(work).transpose()?.and_then(filled))
}

/// What spacing does to spaces.
fn stretch(file: &DesignFile) -> Option<f64> {
    match file.spacing? {
        Spacing::Tight => Some(0.75),
        Spacing::Normal => None,
        Spacing::Roomy => Some(1.3),
    }
}

/// Works out all that plugins get.
fn resolve(file: &DesignFile) -> Drawn<Whole> {
    let colours = &Colours::new(file)?;
    for (key, font) in [
        ("heading_font", &file.heading_font),
        ("body_font", &file.body_font),
        ("code_font", &file.code_font),
    ] {
        // Formats put it in styles, where other characters could start something else.
        let is_safe = |character: char| character.is_alphanumeric() || " -_.".contains(character);
        if let Some(font) = font
            && (font.trim().is_empty() || !font.chars().all(is_safe))
        {
            return Err(format!("{key}: {font:?} is not the name of a font"));
        }
    }
    let design = Design {
        colours: palette(colours),
        pictures: colours.pictures(),
        heading_font: file.heading_font.clone(),
        body_font: file.body_font.clone(),
        code_font: file.code_font.clone(),
        page: part(file.page.as_ref(), |page| {
            Ok(PageLook {
                paper: page.paper.clone(),
                margin: within(page.margin.map(|margin| margin.0), MARGINS, "page.margin")?,
            })
        })?,
        body: part(file.body.as_ref(), |body| body_look(body, colours))?,
        headings: part(file.headings.as_ref(), |levels| {
            levels_look(levels, colours)
        })?,
        tables: part(file.tables.as_ref(), |tables| table_look(tables, colours))?,
        boxes: part(file.boxes.as_ref(), |boxes| boxes_look(boxes, colours))?,
        quotes: part(file.quotes.as_ref(), |quotes| quote_look(quotes, colours))?,
        code: part(file.code.as_ref(), |code| code_look(code, colours))?,
        captions: part(file.captions.as_ref(), |captions| {
            Ok(CaptionLook {
                size: within(captions.size, SIZES, "captions.size")?,
                weight: captions.weight,
                italic: captions.italic,
                colour: colours.ink(captions.colour.as_ref()),
                align: captions.align,
            })
        })?,
        numbered_headings: file.numbered_headings == Some(true),
        spacing: stretch(file),
    };
    let frame = Frame::read(file, colours)?;
    Ok(Whole {
        design,
        frame,
        fonts: vec![],
    })
}

fn palette(colours: &Colours) -> Palette {
    let exact = |name: &str| colours.block(Some(&shade(name)));
    let ink = |name: &str| colours.ink(Some(&shade(name)));
    Palette {
        primary: exact("primary"),
        secondary: exact("secondary"),
        accent: exact("accent"),
        text: ink("text"),
        link: colours.link(),
        quiet: ink("quiet"),
        line: colours.line(Some(&shade("line"))),
        soft: colours.background(Some(&shade("soft"))),
    }
}

fn boxes_look(
    boxes: &BoxesLook<Shade, Length>,
    colours: &Colours,
) -> Drawn<BoxesLook<Colour, f64>> {
    Ok(BoxesLook {
        colour: if boxes.title_fill == Some(true) {
            colours.block(boxes.colour.as_ref())
        } else {
            colours.frame(boxes.colour.as_ref())
        },
        bar: width(boxes.bar, "boxes.bar")?,
        border: line(boxes.border.as_ref(), colours, "boxes.border")?,
        tint: boxes.tint,
        title_fill: boxes.title_fill,
        radius: width(boxes.radius, "boxes.radius")?,
    })
}

fn quote_look(
    quotes: &QuoteLook<Shade, Length>,
    colours: &Colours,
) -> Drawn<QuoteLook<Colour, f64>> {
    Ok(QuoteLook {
        size: within(quotes.size, SIZES, "quotes.size")?,
        weight: quotes.weight,
        italic: quotes.italic,
        colour: colours.ink(quotes.colour.as_ref()),
        bar: line(quotes.bar.as_ref(), colours, "quotes.bar")?,
        indent: within(quotes.indent, SPACES, "quotes.indent")?,
    })
}

fn code_look(code: &CodeLook<Shade, Length>, colours: &Colours) -> Drawn<CodeLook<Colour, f64>> {
    Ok(CodeLook {
        fill: colours.code_background(code.fill.as_ref()),
        border: code.border,
        line: line(code.line.as_ref(), colours, "code.line")?,
        radius: width(code.radius, "code.radius")?,
    })
}

fn body_look(body: &BodyLook<Shade, Length>, colours: &Colours) -> Drawn<BodyLook<Colour, f64>> {
    let lead = |lead: &LeadLook<Shade>| {
        Ok(LeadLook {
            size: within(lead.size, SIZES, "body.lead.size")?,
            colour: colours.ink(lead.colour.as_ref()),
        })
    };
    Ok(BodyLook {
        size: within(body.size.map(|size| size.0), TEXT_SIZES, "body.size")?,
        line_height: within(body.line_height, 1.0..=3.0, "body.line_height")?,
        space: within(body.space, SPACES, "body.space")?,
        align: body.align,
        indent: within(body.indent, SPACES, "body.indent")?,
        lead: part(body.lead.as_ref(), lead)?,
    })
}

fn levels_look(levels: &Levels<Shade, Length>, colours: &Colours) -> Drawn<Levels<Colour, f64>> {
    let level = |level: u8, look: &Option<HeadingLook<Shade, Length>>| {
        part(look.as_ref(), |look| {
            heading_look(look, colours, &format!("headings.{level}"))
        })
    };
    Ok(Levels {
        h1: level(1, &levels.h1)?,
        h2: level(2, &levels.h2)?,
        h3: level(3, &levels.h3)?,
        h4: level(4, &levels.h4)?,
        h5: level(5, &levels.h5)?,
        h6: level(6, &levels.h6)?,
    })
}

fn heading_look(
    look: &HeadingLook<Shade, Length>,
    colours: &Colours,
    at: &str,
) -> Drawn<HeadingLook<Colour, f64>> {
    let at = |name: &str| format!("{at}.{name}");
    Ok(HeadingLook {
        size: within(look.size, SIZES, &at("size"))?,
        weight: look.weight,
        italic: look.italic,
        colour: colours.ink_on(look.colour.as_ref(), look.fill.as_ref()),
        align: look.align,
        letter_spacing: within(look.letter_spacing, -0.1..=1.0, &at("letter_spacing"))?,
        above: within(look.above, SPACES, &at("above"))?,
        below: within(look.below, SPACES, &at("below"))?,
        fill: colours.block(look.fill.as_ref()),
        line_above: line(look.line_above.as_ref(), colours, &at("line_above"))?,
        line_below: line(look.line_below.as_ref(), colours, &at("line_below"))?,
    })
}

fn table_look(
    tables: &TableLook<Shade, Length>,
    colours: &Colours,
) -> Drawn<TableLook<Colour, f64>> {
    let header = |header: &TableHeader<Shade, Length>| {
        Ok(TableHeader {
            fill: colours.block(header.fill.as_ref()),
            colour: colours.ink_on(header.colour.as_ref(), header.fill.as_ref()),
            line: line(header.line.as_ref(), colours, "tables.header.line")?,
        })
    };
    Ok(TableLook {
        width: tables.width,
        align: tables.align,
        lines: tables.lines,
        line: line(tables.line.as_ref(), colours, "tables.line")?,
        header: part(tables.header.as_ref(), header)?,
        stripes: colours.stripes(tables.stripes.as_ref()),
    })
}

pub(crate) fn line(
    given: Option<&Line<Shade, Length>>,
    colours: &Colours,
    at: &str,
) -> Drawn<Option<Line<Colour, f64>>> {
    part(given, |line| {
        Ok(Line {
            width: width(line.width, &format!("{at}.width"))?,
            colour: colours.line(line.colour.as_ref()),
        })
    })
}

/// Whether it says anything of `setting`, such as `heading_font`.
pub(crate) fn has(design: &Design, setting: &str) -> bool {
    let design = serde_json::to_value(design).unwrap_or_default();
    design.get(setting).is_some_and(|value| !value.is_null())
}

fn width(given: Option<Length>, at: &str) -> Drawn<Option<f64>> {
    within(given.map(|width| width.0), WIDTHS, at)
}

pub(crate) fn within(
    given: Option<f64>,
    range: RangeInclusive<f64>,
    at: &str,
) -> Drawn<Option<f64>> {
    match given {
        Some(value) if !range.contains(&value) => Err(format!(
            "{at}: must be from {} to {}",
            range.start(),
            range.end()
        )),
        given => Ok(given),
    }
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
