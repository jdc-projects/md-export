//! Draws the pictures of a page, which emoji are too, onto its pixels.
//!
//! Typst would draw each with its size rounded up to whole pixels, and then leave out a row or a column for it to fit its
//! real size, which cuts letters.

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
        TextItem,
        color::{GlyphFrameItem, glyph_frame},
    },
    visualize::{Image, ImageKind, PixelEncoding, PixelFormat, RasterImage},
};

/// The most pixels of a picture on each side, which is more than a page may have.
const MOST: f64 = 40_000.0;
/// How far over the edge of a pixel does not count, as it only comes from rounding.
const SLACK: f64 = 0.01;

/// The same frame with its pictures as the pixels that it has for them, of which there are `scale` to a point.
pub(crate) fn with_pictures(frame: &Frame, scale: f64) -> Frame {
    draw(
        frame,
        Transform::scale(Ratio::new(scale), Ratio::new(scale)),
    )
}

/// `at` leads from the frame to the pixels.
fn draw(frame: &Frame, at: Transform) -> Frame {
    let mut drawn = Frame::new(frame.size(), frame.kind());
    if frame.has_baseline() {
        drawn.set_baseline(frame.baseline());
    }
    for (point, item) in frame.items() {
        let here = at.pre_concat(Transform::translate(point.x, point.y));
        match item {
            FrameItem::Group(group) => {
                let frame = draw(&group.frame, here.pre_concat(group.transform));
                let group = GroupItem {
                    frame,
                    ..group.clone()
                };
                drawn.push(*point, FrameItem::Group(group));
            }
            FrameItem::Image(image, size, _) => {
                let pixels = pixels(image, *size, here).map(FrameItem::Group);
                drawn.push(*point, pixels.unwrap_or_else(|| item.clone()));
            }
            FrameItem::Text(text) => {
                let items = with_emoji(text, here).into_iter();
                drawn.push_multiple(items.map(|(offset, item)| (*point + offset, item)));
            }
            _ => drawn.push(*point, item.clone()),
        }
    }
    drawn
}

/// The text without its emoji, and those as pictures, each with where it starts.
fn with_emoji(text: &TextItem, at: Transform) -> Vec<(Point, FrameItem)> {
    let tables = text.font.ttf().tables();
    let has_emoji = tables.colr.is_some()
        || tables.svg.is_some()
        || tables.sbix.is_some()
        || tables.cbdt.is_some();
    let mut start = Point::zero();
    if !has_emoji {
        return vec![(start, FrameItem::Text(text.clone()))];
    }
    let items = text.glyphs.iter().map(|glyph| {
        let glyph = TextItem {
            glyphs: vec![glyph.clone()],
            ..text.clone()
        };
        let from = start;
        start += Point::new(glyph.width(), -glyph.height());
        let emoji = emoji(&glyph, from, at);
        emoji.unwrap_or_else(|| (from, FrameItem::Text(glyph)))
    });
    items.collect()
}

/// That of a text of one glyph, unless it is an ordinary one.
fn emoji(text: &TextItem, start: Point, at: Transform) -> Option<(Point, FrameItem)> {
    let [glyph] = &text.glyphs[..] else {
        return None;
    };
    let frame = glyph_frame(&text.font, glyph.id)?;
    let GlyphFrameItem::Image(point, image, size) = frame.item else {
        return None;
    };
    // Its picture is in the units of the font.
    let scale = text.size / frame.upem;
    let offset = Point::new(glyph.x_offset.at(text.size), -glyph.y_offset.at(text.size));
    let start = start + offset + point * scale;
    let at = at.pre_concat(Transform::translate(start.x, start.y));
    let group = pixels(&image, size * scale, at)?;
    Some((start, FrameItem::Group(group)))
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

    /// All the pixels that some of it is on.
    fn around(self) -> Self {
        Self {
            left: (self.left + SLACK).floor(),
            top: (self.top + SLACK).floor(),
            right: (self.right - SLACK).ceil(),
            bottom: (self.bottom - SLACK).ceil(),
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

/// What draws the picture on the pixels that it has, unless it is turned or of another kind.
fn pixels(image: &Image, size: Size, at: Transform) -> Option<GroupItem> {
    let (x, y) = (at.sx.get(), at.sy.get());
    let is_upright = at.kx.is_zero() && at.ky.is_zero() && x > 0.0 && y > 0.0;
    let (left, top) = (at.tx.to_pt(), at.ty.to_pt());
    let area = Area {
        left,
        top,
        right: left + size.x.to_pt() * x,
        bottom: top + size.y.to_pt() * y,
    };
    if !is_upright || !area.is_fine() {
        return None;
    }
    let (pixels, drawn) = match image.kind() {
        // Exactly where it is, as text is.
        ImageKind::Svg(svg) => {
            let around = area.around();
            (vector(svg.tree(), area, around)?, around)
        }
        // A photo would be blurred between two pixels.
        ImageKind::Raster(raster) => {
            let closest = area.closest();
            (photo(raster.dynamic(), closest), closest)
        }
        ImageKind::Pdf(_) => return None,
    };
    let pixels = padded(pixels)?;
    let (columns, rows) = (f64::from(pixels.width()), f64::from(pixels.height()));

    // Typst draws a picture with as many columns as its size rounded up, and with the rows that suit those. It only looks at
    // the scale across the page for that, so that the one down the page can make up for a size that is certain not to matter.
    let width = (columns - SLACK) / x;
    let height = width * rows / columns * 0.9;
    let transform = Transform {
        sy: Ratio::new(rows / (height * y)),
        ..Transform::translate(
            Abs::pt((drawn.left - left) / x),
            Abs::pt((drawn.top - top) / y),
        )
    };
    let format = PixelFormat {
        encoding: PixelEncoding::Rgba8,
        width: pixels.width(),
        height: pixels.height(),
    };
    let image = RasterImage::plain(Bytes::new(pixels.into_raw()), format).ok()?;
    let size = Size::new(Abs::pt(width), Abs::pt(height));
    let mut frame = Frame::soft(size);
    let image = FrameItem::Image(Image::plain(image), size, Span::detached());
    frame.push(Point::zero(), image);
    Some(GroupItem {
        transform,
        ..GroupItem::new(frame)
    })
}

#[expect(clippy::cast_possible_truncation, reason = "as precise as it draws")]
fn vector(drawing: &Tree, area: Area, on: Area) -> Option<RgbaImage> {
    let (columns, rows) = whole(on);
    let mut pixels = Pixmap::new(columns, rows)?;
    let size = drawing.size();
    let place = tiny_skia::Transform::from_row(
        area.width() as f32 / size.width(),
        0.0,
        0.0,
        area.height() as f32 / size.height(),
        (area.left - on.left) as f32,
        (area.top - on.top) as f32,
    );
    resvg::render(drawing, place, &mut pixels.as_mut());
    let colours = pixels.pixels().iter().flat_map(|pixel| {
        let pixel = pixel.demultiply();
        [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
    });
    RgbaImage::from_raw(columns, rows, colours.collect())
}

/// With the filters that Typst has.
fn photo(photo: &DynamicImage, on: Area) -> RgbaImage {
    let (columns, rows) = whole(on);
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
