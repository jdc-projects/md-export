//! Makes one picture smaller, once in a run and with a limit to the memory of all that are made at the same time.

use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    io::Cursor,
    sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError},
};

use fast_image_resize::{ResizeOptions, Resizer};
use image::{
    ColorType, DynamicImage, ImageDecoder, ImageEncoder,
    codecs::{
        jpeg::{JpegDecoder, JpegEncoder},
        png::{CompressionType, FilterType, PngDecoder, PngEncoder},
    },
};
use md_export_contract::{Asset, ImageFormat};

use super::{turn_of, whole};

/// Of a photo, little can be seen of what is lost.
const QUALITY: u8 = 90;
/// Drawings and pictures of a screen take fewer bytes for each pixel as a PNG, and photos more.
const BYTES_OF_PHOTO: usize = 1;
/// The bytes of memory that all pictures may take at the same time, whatever the number of documents.
const MEMORY: u64 = 800 << 20;
/// The bytes to keep for other documents of the same run.
const KEPT: usize = 64_000_000;
/// Where the white, red, green and blue of most screens are, as a PNG says it.
const SRGB: [u32; 8] = [
    31_270, 32_900, 64_000, 33_000, 30_000, 60_000, 15_000, 6_000,
];

/// What pictures have become in this run, as many documents may have the same logo.
#[derive(Debug, Default)]
pub(super) struct Done {
    known: Mutex<HashMap<Key, Arc<OnceLock<Option<Small>>>>>,
    memory: Mutex<u64>,
    is_free: Condvar,
}

/// The hash of a picture, in two parts, and its new width.
type Key = (u64, u64, u32);

#[derive(Debug)]
struct Small {
    format: ImageFormat,
    data: Vec<u8>,
}

fn lock<T>(data: &Mutex<T>) -> MutexGuard<'_, T> {
    data.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Done {
    /// Whether the picture is another one now.
    pub(super) fn apply(&self, asset: &mut Asset, width: u32) -> bool {
        let key = key_of(&asset.data, width);
        let place = Arc::clone(lock(&self.known).entry(key).or_default());
        // Another document that needs it at the same time waits here.
        let Some(small) = place.get_or_init(|| self.smaller(asset, width)) else {
            return false;
        };
        asset.format = small.format;
        asset.data.clone_from(&small.data);
        self.forget(key);
        true
    }

    /// Does not keep it if there is much already.
    fn forget(&self, key: Key) {
        let mut known = lock(&self.known);
        let made = known.values().filter_map(|place| place.get()?.as_ref());
        if made.map(|small| small.data.len()).sum::<usize>() > KEPT {
            known.remove(&key);
        }
    }

    /// Nothing if it is better as it is, or cannot be read: whoever draws it then says what is wrong.
    fn smaller(&self, asset: &Asset, width: u32) -> Option<Small> {
        let source = Cursor::new(&asset.data);
        let small = if asset.format == ImageFormat::Png {
            if !is_plain_png(&asset.data) {
                return None;
            }
            self.shrink(PngDecoder::new(source).ok()?, asset.format, width)
        } else {
            if is_for_print(&asset.data) {
                return None;
            }
            self.shrink(JpegDecoder::new(source).ok()?, asset.format, width)
        };
        small.filter(|small| small.data.len() < asset.data.len())
    }

    fn shrink(&self, from: impl ImageDecoder, format: ImageFormat, width: u32) -> Option<Small> {
        // Turning it takes a copy, and so does transparency.
        let _memory = self.wait_for(from.total_bytes().saturating_mul(2))?;
        let (image, profile) = pixels(from)?;
        let (width, height) = best_size(width, image.width(), image.height());
        let mut small = DynamicImage::new(width, height, image.color());
        // By default it takes care of transparency, and looks at each pixel there was.
        Resizer::new()
            .resize(&image, &mut small, &ResizeOptions::new())
            .ok()?;
        drop(image);
        write(&small, format, profile)
    }

    /// Nothing if it is more than there ever is.
    fn wait_for(&self, bytes: u64) -> Option<Memory<'_>> {
        if bytes > MEMORY {
            return None;
        }
        let used = lock(&self.memory);
        let used = self.is_free.wait_while(used, |used| is_full(*used, bytes));
        *used.unwrap_or_else(PoisonError::into_inner) += bytes;
        Some(Memory { of: self, bytes })
    }
}

const fn is_full(used: u64, bytes: u64) -> bool {
    used + bytes > MEMORY
}

/// Memory that a picture has until this goes.
struct Memory<'a> {
    of: &'a Done,
    bytes: u64,
}

impl Drop for Memory<'_> {
    fn drop(&mut self) {
        *lock(&self.of.memory) -= self.bytes;
        self.of.is_free.notify_all();
    }
}

/// The size of about that width that is closest in shape, as a renderer may go by the shape of the file.
fn best_size(width: u32, from_width: u32, from_height: u32) -> (u32, u32) {
    let shape = f64::from(from_height) / f64::from(from_width);
    let sizes = (width..=width + width / 32).map(|width| {
        let height = whole(f64::from(width) * shape - 0.5);
        (width, height)
    });
    let error =
        |(width, height): &(u32, u32)| (f64::from(*height) / f64::from(*width) / shape - 1.0).abs();
    let best = sizes.min_by(|one, other| error(one).total_cmp(&error(other)));
    best.unwrap_or((width, 1))
}

fn key_of(data: &[u8], width: u32) -> Key {
    let hash = |start: u8| {
        let mut hasher = DefaultHasher::new();
        (start, data).hash(&mut hasher);
        hasher.finish()
    };
    (hash(0), hash(1), width)
}

/// The picture as it is seen, and its colour profile.
fn pixels(mut decoder: impl ImageDecoder) -> Option<(DynamicImage, Option<Vec<u8>>)> {
    let profile = decoder.icc_profile().ok().flatten();
    let turn = turn_of(&mut decoder);
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(turn) = turn {
        image.apply_orientation(turn);
    }
    Some((image, profile))
}

/// Whether a PNG has nothing that would get lost: other pictures of an animation, or colours that are not the usual ones.
fn is_plain_png(data: &[u8]) -> bool {
    let mut rest = data.get(8..).unwrap_or_default();
    let (mut has_odd_colours, mut has_profile) = (false, false);
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let length = u32::from_be_bytes(*length) as usize;
        let (Some(name), Some(body)) = (after.get(..4), after.get(4..4 + length)) else {
            return false;
        };
        match name {
            b"acTL" | b"cICP" => return false,
            b"gAMA" => has_odd_colours |= !is_near(body, &[45_455]),
            b"cHRM" => has_odd_colours |= !is_near(body, &SRGB),
            b"sRGB" | b"iCCP" => has_profile = true, // `gAMA` and `cHRM` then count for nothing
            b"IDAT" => break,
            _ => {}
        }
        rest = after.get(length + 8..).unwrap_or_default();
    }
    has_profile || !has_odd_colours
}

/// Whether numbers in a PNG are these, but for how they were rounded.
fn is_near(body: &[u8], usual: &[u32]) -> bool {
    let (numbers, _) = body.as_chunks::<4>();
    let mut both = numbers.iter().zip(usual);
    numbers.len() == usual.len()
        && both.all(|(number, usual)| u32::from_be_bytes(*number).abs_diff(*usual) <= 100)
}

/// Whether a JPEG is for a printer: with four colours, whose profile is not for what this would make of it.
fn is_for_print(data: &[u8]) -> bool {
    let mut rest = data.get(2..).unwrap_or_default();
    while let [0xff, marker, high, low, body @ ..] = rest {
        // After its size and how exact it is.
        if matches!(marker, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) {
            return body.get(5) == Some(&4);
        }
        let length = usize::from(u16::from_be_bytes([*high, *low]));
        rest = rest.get(2 + length..).unwrap_or_default();
    }
    false
}

/// In its own format, but a photo in a PNG becomes a JPEG, which is far smaller.
fn write(image: &DynamicImage, format: ImageFormat, profile: Option<Vec<u8>>) -> Option<Small> {
    if format == ImageFormat::Jpeg {
        return jpeg(image, profile);
    }
    let mut data = vec![];
    let mut encoder =
        PngEncoder::new_with_quality(&mut data, CompressionType::Default, FilterType::Adaptive);
    if let Some(profile) = profile.clone() {
        encoder.set_icc_profile(profile).ok()?;
    }
    image.write_with_encoder(encoder).ok()?;
    let area = image.width() as usize * image.height() as usize;
    let is_photo = matches!(image.color(), ColorType::L8 | ColorType::Rgb8)
        && data.len() > BYTES_OF_PHOTO * area;
    let photo = is_photo.then(|| jpeg(image, profile)).flatten();
    let png = Small { format, data };
    Some(
        photo
            .filter(|photo| photo.data.len() < png.data.len() / 2)
            .unwrap_or(png),
    )
}

fn jpeg(image: &DynamicImage, profile: Option<Vec<u8>>) -> Option<Small> {
    let mut data = vec![];
    let mut encoder = JpegEncoder::new_with_quality(&mut data, QUALITY);
    if let Some(profile) = profile {
        encoder.set_icc_profile(profile).ok()?;
    }
    image.write_with_encoder(encoder).ok()?;
    Some(Small {
        format: ImageFormat::Jpeg,
        data,
    })
}
