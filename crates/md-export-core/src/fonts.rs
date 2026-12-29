//! The fonts from Google Fonts that a config names. Which plugins use one is up to their options.

use std::slice;

use md_export_contract::{FontFile, FontStyle};
use serde_json::Value;

use crate::{
    Config, Error, Job, SettingsFormat,
    config::{Step, kind, read, wrong},
};

/// Longer than any that there is.
const LONGEST_NAME: usize = 100;

/// Gives the files of a font, or `None` for one that is not installed, which is enough for [`crate::check()`].
pub type LocateFont<'a> = &'a dyn Fn(&str) -> Result<Option<Vec<FontFile>>, String>;

/// The fonts that the text of a config file names.
///
/// # Errors
/// If it is not in `format`, or one of them cannot be the name of a font.
pub fn fonts(text: &str, format: SettingsFormat) -> Result<Vec<String>, Error> {
    let given = read(text, format)?;
    given.get("fonts").map_or(Ok(vec![]), names)
}

pub(crate) fn names(value: &Value) -> Result<Vec<String>, Error> {
    let fail = |message: String| wrong("fonts", message);
    let given = value
        .as_array()
        .ok_or_else(|| fail(format!("expected an array, not {}", kind(value))))?;
    let mut names: Vec<String> = vec![];
    for name in given {
        let name = name
            .as_str()
            .ok_or_else(|| fail(format!("expected strings, not {}", kind(name))))?;
        if !is_name(name) {
            let message = format!("{name:?} is not the name of a font from Google Fonts");
            return Err(fail(message));
        }
        if names.iter().any(|known| known.eq_ignore_ascii_case(name)) {
            return Err(fail(format!("{name:?} is there twice")));
        }
        names.push(name.into());
    }
    Ok(names)
}

/// Adds those that are not there yet.
pub(crate) fn add(fonts: &mut Vec<String>, more: &[String]) {
    for font in more {
        if !fonts.iter().any(|known| known.eq_ignore_ascii_case(font)) {
            fonts.push(font.clone());
        }
    }
}

/// All of Google's have only these characters. The name goes in a web address, so nothing else may.
fn is_name(name: &str) -> bool {
    let is_word = |word: &str| !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric());
    name.len() <= LONGEST_NAME && name.split(' ').all(is_word)
}

/// What a renderer that only checks its options is told of a font that may not be installed.
pub(crate) fn unlocated(names: &[String]) -> Vec<FontFile> {
    let file = |name: &String| FontFile {
        family: name.clone(),
        weight: 400,
        style: FontStyle::Normal,
        licence: None,
        path: None,
    };
    names.iter().map(file).collect()
}

/// Fails for a font whose files nobody has looked for.
pub(crate) fn check_located(step: &Step) -> Result<(), Error> {
    match step.fonts.iter().find(|font| font.path.is_none()) {
        Some(font) => Err(not_there(&font.family, "not installed")),
        None => Ok(()),
    }
}

fn not_there(name: &str, message: &str) -> Error {
    wrong("fonts", format!("{name}: {message}"))
}

impl Config {
    /// Those from Google Fonts that the config names, and those that its designs do.
    #[must_use]
    pub fn needed_fonts(&self) -> &[String] {
        &self.needed_fonts
    }

    /// Has every renderer know of the fonts that the config and its designs name now.
    pub(crate) fn gather_fonts(&mut self) {
        let mut needed = self.fonts.clone();
        let of_jobs = self.jobs().iter().filter_map(Job::design);
        for design in self.steps.design.iter().chain(of_jobs) {
            add(&mut needed, &design.fonts);
        }
        for step in &mut self.steps.renderers {
            step.fonts = unlocated(&needed);
        }
        self.needed_fonts = needed;
    }

    /// Finds the files of every one of [`Self::needed_fonts`], which converting needs.
    ///
    /// # Errors
    /// Those of `locate`.
    pub fn find_fonts(&mut self, locate: LocateFont) -> Result<(), Error> {
        let mut files = vec![];
        for name in &self.needed_fonts {
            let found = locate(name).map_err(|message| not_there(name, &message))?;
            files.extend(found.unwrap_or_else(|| unlocated(slice::from_ref(name))));
        }
        for step in &mut self.steps.renderers {
            step.fonts.clone_from(&files);
        }
        Ok(())
    }
}
