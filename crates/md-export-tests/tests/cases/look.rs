use std::{
    env,
    fs::{self, File},
    io::{BufReader, BufWriter},
    path::{Path, PathBuf},
};

use hayro::{
    RenderCache, RenderSettings, hayro_interpret::InterpreterSettings, hayro_syntax::Pdf, render,
    vello_cpu::color::palette::css::WHITE,
};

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
        let approved = source.join(&name);
        let Err(problem) = page.compare(&approved) else {
            continue;
        };
        if env::var_os("MD_EXPORT_APPROVE").is_some() {
            page.write(&approved)?;
            continue;
        }
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(source);
        fs::create_dir_all(&folder)?;
        page.write(&folder.join(&name))?;
        wrong.push(format!("{name} {problem}: see {}", folder.display()));
    }
    if wrong.is_empty() {
        return Ok(());
    }
    Err(wrong.join("\n").into())
}

struct Image {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl Image {
    fn compare(&self, approved: &Path) -> Result<()> {
        let approved = Self::read(approved)?;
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

    fn read(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(|_| "has not been approved")?;
        let mut reader = png::Decoder::new(BufReader::new(file)).read_info()?;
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
