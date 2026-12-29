use std::ops::RangeInclusive;

use md_export_contract::{Drawn, Problem};
use md_export_render::{problem, wrong};
use png::{BitDepth, ColorType, Compression, Encoder, PixelDimensions, Unit};
use serde_json::Number;
use typst::utils::Scalar;
use typst_layout::{Page, PagedDocument};
use typst_render::RenderOptions;

use crate::pixels::Pictures;

/// Many programs open nothing larger, in pixels.
const LARGEST: f64 = 32_767.0;
/// Each takes 4 bytes of memory.
const MOST: f64 = 100_000_000.0;
const SCALES: RangeInclusive<f64> = 0.5..=8.0;
/// In a browser, where 1pt is 1/72 inch and a pixel 1/96.
const PIXELS_PER_POINT: f64 = 96.0 / 72.0;
const POINTS_PER_METRE: f64 = 72.0 / 0.0254;

/// The pixels for each point.
pub(crate) fn scale(option: Option<&Number>) -> Result<f64, Problem> {
    let scale = option.and_then(Number::as_f64);
    let scale = scale.filter(|scale| SCALES.contains(scale));
    let scale = scale.ok_or_else(|| wrong("scale", "must be from 0.5 to 8"))?;
    Ok(scale * PIXELS_PER_POINT)
}

/// Whether each page is an image of its own.
pub(crate) fn is_separate(option: &str) -> Result<bool, Problem> {
    match option {
        "together" => Ok(false),
        "separate" => Ok(true),
        _ => Err(wrong("pages", "must be \"together\" or \"separate\"")),
    }
}

pub(crate) fn draw(
    document: &PagedDocument,
    scale: f64,
    is_separate: bool,
) -> Result<Drawn, Problem> {
    let pages = document.pages();
    let mut pictures = Pictures::default();
    if is_separate {
        let images: Result<_, _> = pages
            .iter()
            .map(|page| png(page, scale, &mut pictures, ""))
            .collect();
        return images.map(Drawn::Pages);
    }
    let [page] = pages else {
        return Err(problem("the document does not fit in one image"));
    };
    png(page, scale, &mut pictures, " set `pages` to `separate`,").map(Drawn::File)
}

/// `advice` is another way to a smaller image.
fn png(page: &Page, scale: f64, pictures: &mut Pictures, advice: &str) -> Result<Vec<u8>, Problem> {
    let size = page.frame.size();
    let (width, height) = (size.x.to_pt() * scale, size.y.to_pt() * scale);
    if width.max(height) > LARGEST || width * height > MOST {
        let message = format!(
            "the image would be too large, at {width:.0} by {height:.0} pixels: lower the `scale`,{advice} or write a PDF"
        );
        return Err(problem(message));
    }
    let options = RenderOptions {
        pixel_per_pt: Scalar::new(scale),
        ..RenderOptions::default()
    };
    let page = Page {
        frame: pictures.draw(&page.frame, scale),
        ..page.clone()
    };
    let image = typst_render::render(&page, &options);

    let mut file = vec![];
    let mut encoder = Encoder::new(&mut file, image.width(), image.height());
    encoder.set_color(ColorType::Rgb);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_compression(Compression::Balanced);
    // So that programs show it at the size of the page.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "in range"
    )]
    let density = (scale * POINTS_PER_METRE).round() as u32;
    encoder.set_pixel_dims(Some(PixelDimensions {
        xppu: density,
        yppu: density,
        unit: Unit::Meter,
    }));
    // The page is white, so nothing shows through.
    let colours: Vec<u8> = image
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    let write =
        |encoder: Encoder<'_, &mut Vec<u8>>| encoder.write_header()?.write_image_data(&colours);
    write(encoder).map_err(|error| problem(error.to_string()))?;
    Ok(file)
}
