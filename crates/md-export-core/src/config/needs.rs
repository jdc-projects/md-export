use std::path::Path;

use serde_json::Value;

use super::{Installed, read};
use crate::{Error, SettingsFormat, fonts, format::join};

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
