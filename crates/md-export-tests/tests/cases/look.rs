use std::{
    fs,
    path::{Path, PathBuf},
};

use hayro::{
    RenderCache, RenderSettings, hayro_interpret::InterpreterSettings, hayro_syntax::Pdf, render,
    vello_cpu::color::palette::css::WHITE,
};

use md_export_tests::Image;
use serde::Deserialize;

use crate::Result;

const SCALE: f32 = 1.5;

/// Compares each page with `page-1.png` and so on, or replaces those that differ if `MD_EXPORT_APPROVE` is set.
pub(crate) fn check(pdf: &[u8], source: &Path) -> Result<()> {
    let pdf = Pdf::new(pdf.to_vec()).map_err(|error| format!("cannot draw: {error:?}"))?;
    let cache = RenderCache::new();
    let settings = RenderSettings {
        x_scale: SCALE,
        y_scale: SCALE,
        bg_color: WHITE,
        ..RenderSettings::default()
    };
    let mut wrong = vec![];
    for (index, page) in pdf.pages().iter().enumerate() {
        let drawn = render(page, &cache, &InterpreterSettings::default(), &settings);
        let page = Image {
            width: drawn.width().into(),
            height: drawn.height().into(),
            data: drawn.data_as_u8_slice().to_vec(),
        };
        let name = format!("page-{}.png", index + 1);
        if let Err(problem) = page.approve(&source.join(&name), &made(source)) {
            wrong.push(problem.to_string());
        }
    }
    if wrong.is_empty() {
        return Ok(());
    }
    Err(wrong.join("\n").into())
}

/// Where pages that differ go.
pub(crate) fn made(source: &Path) -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(source)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Expect {
    files: Vec<String>,
}

impl Expect {
    /// Compares each image with the one named `approved-` and its path, or replaces that as `check` does.
    pub(crate) fn check(&self, folder: &Path, source: &Path) -> Result<Vec<Vec<u8>>> {
        let images = self.files.iter().map(|name| {
            let file = fs::read(folder.join(name)).map_err(|error| format!("{name}: {error}"))?;
            let approved = format!("approved-{}", name.replace('/', "-"));
            Image::read(&file)?.approve(&source.join(approved), &made(source))?;
            Ok(file)
        });
        images.collect()
    }
}

/// Fails unless the image has something on a white page.
pub(crate) fn check_drawn(png: &[u8]) -> Result<()> {
    let image = Image::read(png)?;
    let (pixels, _) = image.data.as_chunks::<4>();
    // Beside the text, as a design may have a bar at the top.
    let beside = (image.height / 2 * image.width) as usize;
    if pixels.get(beside) != Some(&[255; 4]) {
        return Err("the image is not on white".into());
    }
    let last_row = pixels.rchunks(image.width as usize).next();
    if last_row.is_some_and(|row| row.iter().any(|pixel| *pixel != [255; 4])) {
        return Err("the image is cut off".into());
    }
    if pixels.iter().all(|pixel| *pixel == [255; 4]) {
        return Err("the image is empty".into());
    }
    Ok(())
}

/// Fails if it is no image that programs can read.
pub(crate) fn check_opens(png: &[u8]) -> Result<()> {
    Image::read(png).map(drop)
}
