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
/// Of the squares whose average is compared too, as that shows a change of a pale background. Smoothed edges hardly change it.
const SQUARE: usize = 8;
const AVERAGE: f64 = 3.0;
const SQUARES: usize = 2;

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
            0..=PIXELS => {}
            count => return Err(format!("differs in {count} pixels").into()),
        }
        let squares = self.squares().into_iter().zip(approved.squares());
        let differs =
            |(a, b): &([f64; 4], [f64; 4])| a.iter().zip(b).any(|(a, b)| (a - b).abs() > AVERAGE);
        match squares.filter(differs).count() {
            0..=SQUARES => Ok(()),
            count => Err(format!("has other colours in {count} places").into()),
        }
    }

    /// The average colour of each square.
    fn squares(&self) -> Vec<[f64; 4]> {
        let width = self.width as usize;
        let across = width.div_ceil(SQUARE);
        let mut all = vec![([0.0; 4], 0.0); across * (self.height as usize).div_ceil(SQUARE)];
        let (pixels, _) = self.data.as_chunks::<4>();
        for (index, pixel) in pixels.iter().enumerate() {
            let square = index / width / SQUARE * across + index % width / SQUARE;
            let (sum, count) = &mut all[square];
            for (sum, part) in sum.iter_mut().zip(pixel) {
                *sum += f64::from(*part);
            }
            *count += 1.0;
        }
        let averages = all
            .into_iter()
            .map(|(sum, count)| sum.map(|sum| sum / count));
        averages.collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn page(shade: impl Fn(usize) -> u8) -> Image {
        let data = (0..100 * 100)
            .flat_map(|index| [shade(index), 255, 255, 255])
            .collect();
        Image {
            width: 100,
            height: 100,
            data,
        }
    }

    #[test]
    fn a_pale_background_counts_but_edges_do_not() {
        let folder = std::env::temp_dir().join(format!("md-export-image-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let approved = folder.join("a.png");
        page(|_| 255).write(&approved).unwrap();
        assert!(page(|_| 255).compare(&approved).is_ok());
        assert!(
            page(|index| if index % 97 == 0 { 215 } else { 255 })
                .compare(&approved)
                .is_ok()
        );
        let pale = page(|index| if index < 2000 { 246 } else { 255 });
        let problem = pale.compare(&approved).unwrap_err().to_string();
        assert!(problem.starts_with("has other colours"), "{problem}");
        fs::remove_dir_all(&folder).unwrap();
    }
}
