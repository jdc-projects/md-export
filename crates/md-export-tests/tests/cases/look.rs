use std::{
    env,
    fs::{self, File},
    io::{BufWriter, Cursor},
    path::{Path, PathBuf},
};

use hayro::{
    RenderCache, RenderSettings, hayro_interpret::InterpreterSettings, hayro_syntax::Pdf, render,
    vello_cpu::color::palette::css::WHITE,
};

use serde::Deserialize;

use crate::Result;

const SCALE: f32 = 1.5;
/// Platforms may differ this much in smoothing edges.
const SHADE: u8 = 48;
const PIXELS: usize = 20;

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
        if let Err(problem) = page.approve(&name, source) {
            wrong.push(problem.to_string());
        }
    }
    if wrong.is_empty() {
        return Ok(());
    }
    Err(wrong.join("\n").into())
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
            Image::read(&file)?.approve(&approved, source)?;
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

struct Image {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl Image {
    fn approve(&self, name: &str, source: &Path) -> Result<()> {
        let approved = source.join(name);
        let Err(problem) = self.compare(&approved) else {
            return Ok(());
        };
        if env::var_os("MD_EXPORT_APPROVE").is_some() {
            return self.write(&approved);
        }
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(source);
        fs::create_dir_all(&folder)?;
        self.write(&folder.join(name))?;
        Err(format!("{name} {problem}: see {}", folder.display()).into())
    }

    fn compare(&self, approved: &Path) -> Result<()> {
        let approved = Self::read(&fs::read(approved).map_err(|_| "has not been approved")?)?;
        if (self.width, self.height) != (approved.width, approved.height) {
            return Err("is a different size".into());
        }
        let differs =
            |(a, b): &(&[u8], &[u8])| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > SHADE);
        let pixels = self.data.chunks(4).zip(approved.data.chunks(4));
        match pixels.filter(differs).count() {
            0..=PIXELS => Ok(()),
            count => Err(format!("differs in {count} pixels").into()),
        }
    }

    fn read(file: &[u8]) -> Result<Self> {
        let mut decoder = png::Decoder::new(Cursor::new(file));
        decoder.set_transformations(png::Transformations::ALPHA);
        let mut reader = decoder.read_info()?;
        let mut data = vec![0; reader.output_buffer_size().ok_or("is too large")?];
        let info = reader.next_frame(&mut data)?;
        Ok(Self {
            width: info.width,
            height: info.height,
            data,
        })
    }

    fn write(&self, path: &Path) -> Result<()> {
        let mut encoder =
            png::Encoder::new(BufWriter::new(File::create(path)?), self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_compression(png::Compression::High);
        encoder.write_header()?.write_image_data(&self.data)?;
        Ok(())
    }
}
