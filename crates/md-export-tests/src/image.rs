use std::{
    env,
    error::Error,
    fs::{self, File},
    io::{BufWriter, Cursor},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Platforms may differ this much in smoothing edges.
const SHADE: u8 = 48;
const PIXELS: usize = 20;

/// With four bytes to a pixel.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Image {
    /// Compares it with the approved one, or replaces that if it differs and `MD_EXPORT_APPROVE` is set. One that differs goes to `made`.
    ///
    /// # Errors
    ///
    /// If they differ, or a file cannot be read or written.
    pub fn approve(&self, approved: &Path, made: &Path) -> Result<()> {
        let Err(problem) = self.compare(approved) else {
            return Ok(());
        };
        if env::var_os("MD_EXPORT_APPROVE").is_some() {
            return self.write(approved);
        }
        let name = Path::new(approved.file_name().unwrap_or_default());
        fs::create_dir_all(made)?;
        self.write(&made.join(name))?;
        Err(format!("{} {problem}: see {}", name.display(), made.display()).into())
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

    /// Reads a PNG.
    ///
    /// # Errors
    ///
    /// If it is none.
    pub fn read(file: &[u8]) -> Result<Self> {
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
