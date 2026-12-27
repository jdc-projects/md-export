//! Reads GIF and WebP images, which not every renderer can.

use std::io::Cursor;

use image::{
    DynamicImage, ImageDecoder, ImageEncoder, ImageResult, Limits,
    codecs::{
        gif::GifDecoder,
        png::{CompressionType, FilterType, PngEncoder},
        webp::WebPDecoder,
    },
    metadata::Orientation,
};
use md_export_contract::ImageFormat;

/// The most pixels in an image. Each takes 4 bytes of memory.
const PIXELS: u64 = 100_000_000;

/// An image as it is seen, which is the first picture of one that moves.
pub(crate) struct Picture {
    image: DynamicImage,
    profile: Option<Vec<u8>>,
    /// Whether the file has it another way up. Not every browser turns a WebP image.
    pub(crate) is_turned: bool,
}

pub(crate) fn first_picture(data: &[u8], format: ImageFormat) -> Result<Picture, String> {
    let mut data = data.to_vec();
    if format == ImageFormat::Gif {
        grow_screen(&mut data);
        read(GifDecoder::new(Cursor::new(data)))
    } else {
        allow_clear(&mut data);
        read(WebPDecoder::new(Cursor::new(data)))
    }
}

/// Makes room for all of the first picture, as browsers do, where the size in the file has too little or none.
fn grow_screen(data: &mut [u8]) {
    // What is damaged is an error once it is decoded.
    let Ok(mut decoder) = gif::Decoder::new(&*data) else {
        return;
    };
    let (width, height) = (decoder.width(), decoder.height());
    let Ok(Some(frame)) = decoder.next_frame_info() else {
        return;
    };
    let width = width.max(frame.left.saturating_add(frame.width));
    let height = height.max(frame.top.saturating_add(frame.height));
    data[6..8].copy_from_slice(&width.to_le_bytes());
    data[8..10].copy_from_slice(&height.to_le_bytes());
}

/// Lets what no picture covers be clear, as in browsers, also in an animation that says it has nothing clear: the
/// decoder would make that black.
fn allow_clear(data: &mut [u8]) {
    const ANIMATED: u8 = 0x02;
    const CLEAR: u8 = 0x10;
    let is_extended = data.get(12..16) == Some(b"VP8X");
    if let Some(flags) = data.get_mut(20)
        && is_extended
        && *flags & ANIMATED != 0
    {
        *flags |= CLEAR;
    }
}

fn read<D: ImageDecoder>(decoder: ImageResult<D>) -> Result<Picture, String> {
    let damaged = |cause| format!("damaged: {cause}");
    let mut decoder = decoder.map_err(damaged)?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 {
        return Err("damaged: it has no pixels".into());
    }
    if u64::from(width) * u64::from(height) > PIXELS {
        return Err(format!(
            "too large, at {width} by {height} pixels: the most is {} million in all",
            PIXELS / 1_000_000
        ));
    }
    decoder.set_limits(Limits::default()).map_err(damaged)?;
    // Without these an image can still be seen.
    let profile = decoder.icc_profile().ok().flatten();
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).map_err(damaged)?;
    let turn = orientation.filter(|turn| *turn != Orientation::NoTransforms);
    if let Some(turn) = turn {
        image.apply_orientation(turn);
    }
    Ok(Picture {
        image,
        profile,
        is_turned: turn.is_some(),
    })
}

impl Picture {
    pub(crate) fn into_png(self) -> Result<Vec<u8>, String> {
        let is_opaque = |image: &DynamicImage| {
            let pixels = image.as_rgba8();
            pixels.is_some_and(|pixels| pixels.pixels().all(|pixel| pixel.0[3] == u8::MAX))
        };
        // Transparency that is not used would still take space.
        let image = if is_opaque(&self.image) {
            self.image.into_rgb8().into()
        } else {
            self.image
        };
        let mut png = vec![];
        let mut encoder =
            PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive);
        if let Some(profile) = self.profile {
            // PNG can hold one.
            let _ = encoder.set_icc_profile(profile);
        }
        let written = image.write_with_encoder(encoder);
        written.map_err(|cause| cause.to_string())?;
        Ok(png)
    }
}
