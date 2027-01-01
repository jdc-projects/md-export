//! Draws the pictures of a page, which emoji are too, onto its pixels.
//!
//! Typst would draw each with its size rounded up to whole pixels, and then leave out a row or a column for it to fit its
//! real size, which cuts letters.

use std::collections::HashMap;

use image::{DynamicImage, GenericImage, RgbaImage, imageops::FilterType};
use resvg::{
    tiny_skia::{self, Pixmap},
    usvg::Tree,
};
use typst::{
    foundations::Bytes,
    layout::{Abs, Frame, FrameItem, GroupItem, Point, Ratio, Size, Transform},
    syntax::Span,
    text::{
        Glyph, TextItem,
        color::{GlyphFrameItem, glyph_frame},
    },
    utils::hash128,
    visualize::{Image, ImageKind, PixelEncoding, PixelFormat, RasterImage},
};

/// The most pixels of a picture on each side, which is more than a page may have.
const MOST: f64 = 40_000.0;
/// How far over the edge of a pixel does not count, as it only comes from rounding.
const SLACK: f64 = 0.01;
/// How high, in points, a picture is that hardly anybody puts in a line of text.
const TALL: f64 = 48.0;

/// The pictures drawn so far, as many documents have the same logo on every page.
#[derive(Default)]
pub(crate) struct Pictures(HashMap<Key, Option<Image>>);

/// A picture, how many pixels it has, and its place on those.
type Key = (u128, (u32, u32), [u64; 4]);

/// Where a picture starts on its pixels, and its width and height.
type Place = [f64; 4];

impl Pictures {
    /// The same frame with its pictures as the pixels that it has for them, of which there are `scale` to a point.
    pub(crate) fn draw(&mut self, frame: &Frame, scale: f64) -> Frame {
        let scale = Ratio::new(scale);
        self.frame(frame, Transform::scale(scale, scale))
    }

    /// `at` leads from the frame to the pixels.
    fn frame(&mut self, frame: &Frame, at: Transform) -> Frame {
        let mut drawn = Frame::new(frame.size(), frame.kind());
        if frame.has_baseline() {
            drawn.set_baseline(frame.baseline());
        }
        for (point, item) in frame.items() {
            let here = at.pre_concat(Transform::translate(point.x, point.y));
            match item {
                FrameItem::Group(group) => {
                    let frame = self.frame(&group.frame, here.pre_concat(group.transform));
                    let group = GroupItem {
                        frame,
                        ..group.clone()
                    };
                    drawn.push(*point, FrameItem::Group(group));
                }
                FrameItem::Image(image, size, _) => {
                    let picture = self.picture(image, *size, here).map(FrameItem::Group);
                    drawn.push(*point, picture.unwrap_or_else(|| item.clone()));
                }
                FrameItem::Text(text) => {
                    let items = self.text(text, here).into_iter();
                    drawn.push_multiple(items.map(|(offset, item)| (*point + offset, item)));
                }
                _ => drawn.push(*point, item.clone()),
            }
        }
        drawn
    }

    /// The text without its emoji, and those as pictures, each with where it starts.
    fn text(&mut self, text: &TextItem, at: Transform) -> Vec<(Point, FrameItem)> {
        let tables = text.font.ttf().tables();
        let of_emoji = [
            tables.colr.is_some(),
            tables.svg.is_some(),
            tables.sbix.is_some(),
            tables.cbdt.is_some(),
        ];
        let mut start = Point::zero();
        if !of_emoji.contains(&true) {
            return vec![(start, FrameItem::Text(text.clone()))];
        }
        let items = text.glyphs.iter().map(|glyph| {
            let glyph = TextItem {
                glyphs: vec![glyph.clone()],
                ..text.clone()
            };
            let from = start;
            start.x += glyph.width(); // no text goes down
            let emoji = self.emoji(&glyph, from, at);
            emoji.unwrap_or_else(|| (from, FrameItem::Text(glyph)))
        });
        items.collect()
    }

    /// That of a text of one glyph, unless it is an ordinary one.
    fn emoji(
        &mut self,
        text: &TextItem,
        start: Point,
        at: Transform,
    ) -> Option<(Point, FrameItem)> {
        let [glyph] = &text.glyphs[..] else {
            return None;
        };
        let frame = glyph_frame(&text.font, glyph.id)?;
        let GlyphFrameItem::Image(point, image, size) = frame.item else {
            return None;
        };
        // Its picture is in the units of the font.
        let scale = text.size / frame.upem;
        let start = moved(start, glyph, text.size) + point * scale;
        let at = at.pre_concat(Transform::translate(start.x, start.y));
        let group = self.picture(&image, size * scale, at)?;
        Some((start, FrameItem::Group(group)))
    }

    /// What draws the picture on the pixels that it has, unless it is of another kind. Nothing on a page is turned.
    fn picture(&mut self, image: &Image, size: Size, at: Transform) -> Option<GroupItem> {
        let (x, y) = (at.sx.get(), at.sy.get());
        let (left, top) = (at.tx.to_pt(), at.ty.to_pt());
        let area = Area {
            left,
            top,
            right: left + size.x.to_pt() * x,
            bottom: top + size.y.to_pt() * y,
        };
        if !area.is_fine() {
            return None;
        }
        let (area, drawn) = match image.kind() {
            // Exactly where it is, as text is, if it may be in a line of that.
            ImageKind::Svg(_) if size.y.to_pt() < TALL => (area, area.around()),
            // Or else its straight lines are as clear as its size allows.
            ImageKind::Svg(_) => (area.started(), area.started().around()),
            // A photo would be blurred between two pixels.
            ImageKind::Raster(_) => (area.closest(), area.closest()),
            ImageKind::Pdf(_) => return None,
        };
        let place = [
            area.left - drawn.left,
            area.top - drawn.top,
            area.width(),
            area.height(),
        ];
        let pixels = whole(drawn);
        let key = (hash128(image), pixels, place.map(f64::to_bits));
        let known = self.0.entry(key);
        let image = known
            .or_insert_with(|| pixels_of(image, place, pixels))
            .clone()?;

        // Typst draws a picture with as many columns as its size rounded up, and with the rows that suit those. It only looks
        // at the scale across the page for that, so that the one down the page can make up for a size too low to matter.
        let (columns, rows) = (image.width(), image.height());
        let width = (columns - SLACK) / x;
        let height = width / columns;
        let transform = Transform {
            sy: Ratio::new(rows / (height * y)),
            ..Transform::translate(
                Abs::pt((drawn.left - left) / x),
                Abs::pt((drawn.top - top) / y),
            )
        };
        let size = Size::new(Abs::pt(width), Abs::pt(height));
        let mut frame = Frame::soft(size);
        let image = FrameItem::Image(image, size, Span::detached());
        frame.push(Point::zero(), image);
        Some(GroupItem {
            transform,
            ..GroupItem::new(frame)
        })
    }
}

/// Where a glyph is that the font moves from where it would be.
fn moved(start: Point, glyph: &Glyph, size: Abs) -> Point {
    start + Point::new(glyph.x_offset.at(size), -glyph.y_offset.at(size))
}

/// The picture on this many pixels, at `place` of those.
fn pixels_of(image: &Image, place: Place, size: (u32, u32)) -> Option<Image> {
    let pixels = match image.kind() {
        ImageKind::Svg(svg) => vector(svg.tree(), place, size)?,
        ImageKind::Raster(raster) => photo(raster.dynamic(), size),
        ImageKind::Pdf(_) => return None,
    };
    let pixels = padded(pixels)?;
    let format = PixelFormat {
        encoding: PixelEncoding::Rgba8,
        width: pixels.width(),
        height: pixels.height(),
    };
    let image = RasterImage::plain(Bytes::new(pixels.into_raw()), format).ok()?;
    Some(Image::plain(image))
}

/// Where a picture is on the page, in pixels.
#[derive(Clone, Copy)]
struct Area {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Area {
    fn width(self) -> f64 {
        self.right - self.left
    }

    fn height(self) -> f64 {
        self.bottom - self.top
    }

    fn is_fine(self) -> bool {
        let sides = [self.width(), self.height()];
        sides
            .iter()
            .all(|side| (f64::EPSILON..=MOST).contains(side))
    }

    /// As large, but from the closest whole pixel.
    fn started(self) -> Self {
        let (left, top) = (self.left.round(), self.top.round());
        Self {
            left,
            top,
            right: left + self.width(),
            bottom: top + self.height(),
        }
    }

    /// All the pixels that some of it is on.
    fn around(self) -> Self {
        Self {
            left: self.left.floor(),
            top: self.top.floor(),
            right: self.right.ceil(),
            bottom: self.bottom.ceil(),
        }
    }

    /// The pixels closest to it, and at least one.
    fn closest(self) -> Self {
        let (left, top) = (self.left.round(), self.top.round());
        Self {
            left,
            top,
            right: self.right.round().max(left + 1.0),
            bottom: self.bottom.round().max(top + 1.0),
        }
    }
}

#[expect(clippy::cast_possible_truncation, reason = "as precise as it draws")]
fn vector(
    drawing: &Tree,
    [left, top, width, height]: Place,
    (columns, rows): (u32, u32),
) -> Option<RgbaImage> {
    let mut pixels = Pixmap::new(columns, rows)?;
    let size = drawing.size();
    let place = tiny_skia::Transform::from_row(
        width as f32 / size.width(),
        0.0,
        0.0,
        height as f32 / size.height(),
        left as f32,
        top as f32,
    );
    resvg::render(drawing, place, &mut pixels.as_mut());
    let colours = pixels.pixels().iter().flat_map(|pixel| {
        let pixel = pixel.demultiply();
        [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
    });
    RgbaImage::from_raw(columns, rows, colours.collect())
}

/// With the filters that Typst has.
fn photo(photo: &DynamicImage, (columns, rows): (u32, u32)) -> RgbaImage {
    if (columns, rows) == (photo.width(), photo.height()) {
        return photo.to_rgba8();
    }
    let filter = if columns > photo.width() {
        FilterType::CatmullRom
    } else {
        FilterType::Lanczos3
    };
    photo.resize_exact(columns, rows, filter).into_rgba8()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "whole numbers up to `MOST`"
)]
fn whole(area: Area) -> (u32, u32) {
    (area.width() as u32, area.height() as u32)
}

/// With columns that nobody sees, if Typst would otherwise make one row more, as it does for a few sizes by its rounding.
#[expect(clippy::cast_precision_loss, reason = "as Typst does")]
fn padded(pixels: RgbaImage) -> Option<RgbaImage> {
    let (columns, rows) = pixels.dimensions();
    let is_exact = |columns: &u32| {
        let columns = *columns as f32;
        (columns / (columns / rows as f32)).ceil() <= rows as f32
    };
    let wider = (columns..columns + 100).find(is_exact)?;
    if wider == columns {
        return Some(pixels);
    }
    let mut padded = RgbaImage::new(wider, rows);
    padded.copy_from(&pixels, 0, 0).ok()?;
    Some(padded)
}
