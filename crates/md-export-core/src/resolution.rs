//! Makes pictures smaller that have more pixels than anyone could see where they are.

mod smaller;

use std::{collections::HashMap, io::Cursor, sync::Arc, thread};

use image::{ImageDecoder, ImageReader, metadata::Orientation};
use md_export_contract::{Asset, Band, Data, ImageFormat, Kind, Node, Piece, Width};
use serde_json::Value;

use crate::{Error, config::wrong, images::Assets};

use smaller::Done;

/// How wide a picture is at most, in inches: about the text of an A4 page.
const WIDEST: f64 = 20.0 / 3.0;
/// The same if the page is on its side.
const WIDEST_LANDSCAPE: f64 = 10.0;
const PIXELS_PER_INCH: f64 = 96.0;
const POINTS_PER_INCH: f64 = 72.0;
/// How much wider than needed a picture is at least, or it is better as it is: a JPEG loses a little each time.
const WORTH_IT: f64 = 1.2;
/// The most pixels to read.
const PIXELS: u64 = 100_000_000;
/// Of one document. There is also a limit to the memory of all.
const AT_ONCE: usize = 3;

/// How many pixels a picture may have for each inch, or `None` for as many as it has.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Resolution(Option<f64>);

pub(crate) fn read(value: &Value, key: &str) -> Result<Resolution, Error> {
    if value == "original" {
        return Ok(Resolution(None));
    }
    let number = value
        .as_f64()
        .filter(|number| (50.0..=2400.0).contains(number));
    number
        .map(|number| Resolution(Some(number)))
        .ok_or_else(|| wrong(key, "must be a number from 50 to 2400, or \"original\""))
}

/// How wide and tall each picture is, by its address.
type Sizes = HashMap<String, (u32, u32)>;

/// How wide the widest place of each picture is, in inches, by its address.
type Places = HashMap<String, f64>;

/// Makes pictures smaller, or leaves them all as they are.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pictures {
    pub(crate) resolution: Resolution,
    done: Arc<Done>,
}

impl Pictures {
    pub(crate) fn new(resolution: Resolution) -> Self {
        Self {
            resolution,
            done: Arc::default(),
        }
    }

    /// Gives each picture no more pixels than its widest place can show. Its nodes say how large it was, so it stays as large.
    pub(crate) fn limit(&self, root: &mut Node, bands: [Option<&Band>; 2], assets: &mut Assets) {
        let Some(resolution) = self.resolution.0 else {
            return;
        };
        let sizes: Sizes = assets
            .iter()
            .filter_map(|(name, asset)| Some((format!("asset:{name}"), size_of(asset)?)))
            .collect();
        let mut places = Places::new();
        for node in root.children() {
            let widest = if node.is_landscape() {
                WIDEST_LANDSCAPE
            } else {
                WIDEST
            };
            find_places(node, &sizes, widest, &mut places);
        }
        for band in bands.into_iter().flatten() {
            find_band_places(band, &sizes, &mut places);
        }
        let mut work = vec![];
        for (name, asset) in assets {
            let url = format!("asset:{name}");
            let (Some((width, _)), Some(place)) = (sizes.get(&url), places.get(&url)) else {
                continue;
            };
            let wanted = whole(place * resolution);
            if f64::from(wanted) * WORTH_IT <= f64::from(*width) {
                work.push((url, asset, wanted));
            }
        }
        let changed = self.apply_all(work).into_iter().filter_map(|url| {
            let size = *sizes.get(&url)?;
            Some((url, size))
        });
        keep_sizes(root, &changed.collect());
    }

    /// Gives the pictures that are others now.
    fn apply_all(&self, mut work: Vec<(String, &mut Asset, u32)>) -> Vec<String> {
        let apply = |(url, asset, width): &mut (String, &mut Asset, u32)| {
            self.done.apply(asset, *width).then(|| url.clone())
        };
        let mut changed = vec![];
        for some in work.chunks_mut(AT_ONCE) {
            thread::scope(|scope| {
                let start = |one| scope.spawn(move || apply(one));
                let threads: Vec<_> = some.iter_mut().map(start).collect();
                let ended = threads.into_iter().filter_map(|thread| thread.join().ok());
                changed.extend(ended.flatten());
            });
        }
        changed
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "it is in range, and `as` keeps it there"
)]
fn whole(length: f64) -> u32 {
    (length.ceil() as u32).max(1)
}

/// As it is seen. Only of what can be made smaller.
fn size_of(asset: &Asset) -> Option<(u32, u32)> {
    let format = match asset.format {
        ImageFormat::Png => image::ImageFormat::Png,
        ImageFormat::Jpeg => image::ImageFormat::Jpeg,
        _ => return None,
    };
    if asset.inline.is_some() {
        return None;
    }
    let reader = ImageReader::with_format(Cursor::new(&asset.data), format);
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    let is_small = u64::from(width) * u64::from(height) <= PIXELS;
    let is_turned = turn_of(&mut decoder).is_some_and(is_sideways);
    let size = if is_turned {
        (height, width)
    } else {
        (width, height)
    };
    is_small.then_some(size)
}

fn turn_of(decoder: &mut impl ImageDecoder) -> Option<Orientation> {
    let turn = decoder.orientation().ok()?;
    (turn != Orientation::NoTransforms).then_some(turn)
}

const fn is_sideways(turn: Orientation) -> bool {
    matches!(
        turn,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    )
}

fn find_places(node: &Node, sizes: &Sizes, widest: f64, places: &mut Places) {
    if let Kind::Image { url, .. } = &node.kind
        && let Some((width, height)) = sizes.get(url)
    {
        let data = node.data.as_ref();
        let place = match (
            data.and_then(|data| data.width),
            data.and_then(|data| data.height),
        ) {
            (Some(Width::Pixels(width)), _) => width / PIXELS_PER_INCH,
            (Some(Width::Percent { percent }), _) => percent / 100.0 * widest,
            (None, Some(tall)) => tall * f64::from(*width) / f64::from(*height) / PIXELS_PER_INCH,
            (None, None) => f64::from(*width) / PIXELS_PER_INCH,
        };
        add_place(places, url, place.min(widest));
    }
    for child in node.children() {
        find_places(child, sizes, widest, places);
    }
}

fn find_band_places(band: &Band, sizes: &Sizes, places: &mut Places) {
    for piece in band.left.iter().chain(&band.middle).chain(&band.right) {
        if let Piece::Image { image } = piece
            && let Some((width, height)) = sizes.get(&image.url)
        {
            let place = image.height / POINTS_PER_INCH * f64::from(*width) / f64::from(*height);
            add_place(places, &image.url, place.min(WIDEST));
        }
    }
}

fn add_place(places: &mut Places, url: &str, place: f64) {
    let widest = places.entry(url.to_owned()).or_insert(0.0);
    *widest = widest.max(place);
}

fn keep_sizes(node: &mut Node, changed: &Sizes) {
    if let Kind::Image { url, .. } = &node.kind
        && let Some((width, height)) = changed.get(url)
    {
        let data = node.data.get_or_insert_with(Data::default);
        if data.width.is_none() && data.height.is_none() {
            data.width = Some(Width::Pixels(f64::from(*width)));
            data.height = Some(f64::from(*height));
        }
    }
    for child in node.children_mut().into_iter().flatten() {
        keep_sizes(child, changed);
    }
}
