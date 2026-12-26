use md_export_contract::Problem;
use md_export_render::{contents_depth, is_dark, problem, wrong};
use serde::Deserialize;
use serde_json::{Number, Value};

const UNITS: [&str; 6] = ["rem", "em", "ch", "px", "mm", "cm"];

/// Those that a browser chooses, which work only without quotes.
const GENERIC: [&str; 11] = [
    "system-ui",
    "sans-serif",
    "serif",
    "monospace",
    "cursive",
    "fantasy",
    "math",
    "ui-sans-serif",
    "ui-serif",
    "ui-monospace",
    "ui-rounded",
];

#[derive(Deserialize)]
struct Given {
    theme: String,
    font: String,
    width: String,
    contents: bool,
    contents_depth: Number,
}

pub(crate) struct Options {
    /// `None` for what the reader prefers.
    pub(crate) is_dark: Option<bool>,
    /// In CSS, as is the width.
    pub(crate) font: String,
    pub(crate) width: String,
    pub(crate) contents: bool,
    pub(crate) contents_depth: u64,
}

impl Options {
    pub(crate) fn read(options: &Value) -> Result<Self, Problem> {
        let given = Given::deserialize(options).map_err(|error| problem(error.to_string()))?;
        Ok(Self {
            is_dark: match given.theme.as_str() {
                "auto" => None,
                theme => Some(
                    is_dark("theme", theme)
                        .map_err(|_| wrong("theme", "must be \"auto\", \"light\" or \"dark\""))?,
                ),
            },
            font: font(&given.font)?,
            width: width(&given.width)?,
            contents: given.contents,
            contents_depth: contents_depth(&given.contents_depth)?,
        })
    }
}

/// A name could otherwise end the style, and start something else.
fn font(name: &str) -> Result<String, Problem> {
    let is_safe = |character: char| character.is_alphanumeric() || " -_.".contains(character);
    if name.trim().is_empty() || !name.chars().all(is_safe) {
        let message = format!("{name:?} is not the name of a font");
        return Err(wrong("font", message));
    }
    let is_generic = GENERIC.contains(&name.to_lowercase().as_str());
    Ok(if is_generic {
        name.into()
    } else {
        format!("\"{name}\"")
    })
}

fn width(text: &str) -> Result<String, Problem> {
    if text == "none" {
        return Ok(text.into());
    }
    let read = |unit: &&str| {
        let number: f64 = text.strip_suffix(*unit)?.trim_end().parse().ok()?;
        (number.is_finite() && number > 0.0).then(|| format!("{number}{unit}"))
    };
    UNITS.iter().find_map(read).ok_or_else(|| {
        let units = UNITS.join(", ");
        let message =
            format!("{text:?} is neither \"none\" nor a width in {units}, such as \"48rem\"");
        wrong("width", message)
    })
}
