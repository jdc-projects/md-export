use std::{
    fs,
    path::{Path, PathBuf},
};

use md_export_core::{FontFile, FontStyle};
use sha2::{Digest, Sha256};

use crate::{
    Installs, add_folder, each,
    google::{Face, Google, squeezed},
    lock::{LockedFont, LockedFontFile},
};

const LICENCE: &str = "licence.txt";
const CHANGED: &str = "does not match the lock file; run `md-export install`";

/// A font that is yet to be installed.
pub struct WantedFont {
    pub family: String,
    faces: Vec<Face>,
    /// What the lock file has, if these are the same files.
    locked: Option<LockedFont>,
}

impl WantedFont {
    /// Whether it is in the lock file as it is.
    #[must_use]
    pub fn is_locked(&self) -> bool {
        self.locked.is_some()
    }

    /// Such as `regular, bold`.
    #[must_use]
    pub fn styles(&self) -> String {
        let names = self.faces.iter().map(|face| {
            let weight = match (face.weight, face.style) {
                (400, FontStyle::Italic) => String::new(),
                (400, FontStyle::Normal) => "regular".into(),
                (700, _) => "bold".into(),
                (weight, _) => format!("weight {weight}"),
            };
            match face.style {
                FontStyle::Normal => weight,
                FontStyle::Italic => format!("{weight} italic").trim().into(),
            }
        });
        names.collect::<Vec<_>>().join(", ")
    }
}

impl Installs {
    /// The files of a font, or `None` if it is not installed.
    ///
    /// # Errors
    /// If it is not as the lock file has it.
    pub fn locate_font(&self, family: &str) -> Result<Option<Vec<FontFile>>, String> {
        let locked = self.lock.font(family);
        locked.map_or(Ok(None), |locked| self.font_files(family, locked))
    }

    fn font_files(
        &self,
        family: &str,
        locked: &LockedFont,
    ) -> Result<Option<Vec<FontFile>>, String> {
        let folder = self.font_version(family, locked);
        if !folder.join(LICENCE).is_file() {
            return Ok(None);
        }
        let mut files = vec![];
        for file in &locked.files {
            let path = folder.join(file.name());
            let Ok(data) = fs::read(&path) else {
                return Ok(None);
            };
            if sum(&data) != file.sha256 {
                return Err(CHANGED.into());
            }
            let path = path.to_str();
            let path = path.ok_or_else(|| format!("{}: not Unicode", folder.display()))?;
            files.push(FontFile {
                family: family.into(),
                weight: file.weight,
                style: file.style,
                licence: locked.licence.clone(),
                path: Some(path.into()),
            });
        }
        Ok(Some(files))
    }

    /// Which fonts there are to install. `is_update` asks again for the newest version of each.
    ///
    /// # Errors
    /// Those of every font that cannot be installed.
    pub fn plan_fonts(
        &self,
        families: &[String],
        is_update: bool,
    ) -> Result<Vec<WantedFont>, String> {
        let wanted = each(families, |family| {
            self.wanted_font(family, is_update)
                .map_err(|error| named(family, &error))
        })?;
        Ok(wanted.into_iter().flatten().collect())
    }

    fn wanted_font(&self, family: &str, is_update: bool) -> Result<Option<WantedFont>, String> {
        let locked = self.lock.font(family);
        let old = locked.map(|locked| locked.files.iter().map(LockedFontFile::face));
        let old: Option<Vec<_>> = old.map(Iterator::collect);
        let faces = match &old {
            Some(old) if !is_update => old.clone(),
            _ => Google::new().faces(family)?,
        };
        let locked = locked.filter(|_| old.as_ref() == Some(&faces));
        if locked.is_some() && matches!(self.locate_font(family), Ok(Some(_))) {
            return Ok(None);
        }
        Ok(Some(WantedFont {
            family: family.into(),
            faces,
            locked: locked.cloned(),
        }))
    }

    /// Downloads a font, and notes in [`Self::lock`] what it got.
    ///
    /// # Errors
    /// If it cannot, or gets something else than the lock file has.
    pub fn install_font(&mut self, wanted: &WantedFont) -> Result<(), String> {
        let family = &wanted.family;
        let made = add_folder(&self.fonts, |temporary| {
            let locked = download(wanted, &temporary.join("files"))?;
            let version = self.font_version(family, &locked);
            // Another run may have put a good one there by now.
            let is_good = matches!(self.font_files(family, &locked), Ok(Some(_)));
            if !is_good && version.exists() {
                let removed = fs::remove_dir_all(&version);
                removed.map_err(|error| format!("{}: {error}", version.display()))?;
            }
            Ok((version, locked))
        });
        made.map(|locked| self.lock.put_font(family, locked))
            .map_err(|error| named(family, &error))
    }

    /// Where these files of a font are. The folder of another version has another name.
    fn font_version(&self, family: &str, locked: &LockedFont) -> PathBuf {
        let sums = locked.files.iter().map(|file| {
            let name = file.name();
            format!("{name} {}\n", file.sha256)
        });
        let sums = sum(sums.collect::<String>().as_bytes());
        self.fonts.join(format!("{}-{sums:.16}", squeezed(family)))
    }
}

/// Fills a new folder with the files of a font and its licence.
fn download(wanted: &WantedFont, folder: &Path) -> Result<LockedFont, String> {
    let google = Google::new();
    let failed = |error: std::io::Error| format!("{}: {error}", folder.display());
    fs::create_dir_all(folder).map_err(failed)?;
    let mut files = vec![];
    let mut last = vec![];
    for (index, face) in wanted.faces.iter().enumerate() {
        last = google.font(&face.url, &wanted.family)?;
        let file = LockedFontFile::new(face, sum(&last));
        let known = wanted
            .locked
            .as_ref()
            .and_then(|font| font.files.get(index));
        if known.is_some_and(|known| *known != file) {
            return Err(format!(
                "{} has changed since it was first installed; `md-export update` finds the current one",
                face.url
            ));
        }
        fs::write(folder.join(file.name()), &last).map_err(failed)?;
        files.push(file);
    }
    let (text, licence) = google.licence(&wanted.family, &last)?;
    fs::write(folder.join(LICENCE), text).map_err(failed)?;
    let known = wanted.locked.as_ref().map(|font| font.licence.clone());
    Ok(LockedFont {
        licence: known.unwrap_or(licence),
        files,
    })
}

fn sum(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn named(family: &str, error: &str) -> String {
    format!("fonts: {family}: {error}")
}
