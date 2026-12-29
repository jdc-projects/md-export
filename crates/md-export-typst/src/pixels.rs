//! Puts pictures on whole pixels. Typst draws each with its size rounded up to whole pixels, and then leaves out a row or a
//! column for it to fit its real size, which cuts letters.

use typst::{
    layout::{Abs, Frame, FrameItem, GroupItem, Point, Ratio, Size, Transform},
    visualize::Image,
};

/// How much narrower than whole pixels a picture is, so that rounding never makes it one wider.
const SLACK: f64 = 0.02;

/// The same frame, but each picture in it covers whole pixels, of which there are `scale` to a point.
pub(crate) fn with_whole_pictures(frame: &Frame, scale: f64) -> Frame {
    place(
        frame,
        Transform::scale(Ratio::new(scale), Ratio::new(scale)),
    )
}

/// `at` leads from the frame to the pixels.
fn place(frame: &Frame, at: Transform) -> Frame {
    let mut placed = Frame::new(frame.size(), frame.kind());
    if frame.has_baseline() {
        placed.set_baseline(frame.baseline());
    }
    placed.push_multiple(frame.items().map(|(point, item)| {
        let here = at.pre_concat(Transform::translate(point.x, point.y));
        let item = match item {
            FrameItem::Group(group) => FrameItem::Group(GroupItem {
                frame: place(&group.frame, here.pre_concat(group.transform)),
                ..group.clone()
            }),
            FrameItem::Image(image, size, span) => match whole(image, *size, here) {
                Some((size, transform)) => {
                    let mut frame = Frame::soft(size);
                    frame.push(Point::zero(), FrameItem::Image(image.clone(), size, *span));
                    FrameItem::Group(GroupItem {
                        transform,
                        ..GroupItem::new(frame)
                    })
                }
                None => item.clone(),
            },
            _ => item.clone(),
        };
        (*point, item)
    }));
    placed
}

/// The size to draw a picture in, and what puts that on whole pixels.
///
/// Typst makes as many rows as suit the columns, and does not look at the scale down the page for that. So that one can make
/// the picture exactly as high as its rows.
fn whole(image: &Image, size: Size, at: Transform) -> Option<(Size, Transform)> {
    let (x, y) = (at.sx.get(), at.sy.get());
    let is_upright = at.kx.is_zero() && at.ky.is_zero() && x > 0.0 && y > 0.0;
    let shape = image.width() / image.height();
    // One that is stretched has to lose or repeat something.
    let is_stretched = (size.x.to_pt() / size.y.to_pt() / shape - 1.0).abs() > 0.01;
    if !is_upright || is_stretched {
        return None;
    }
    let columns = (size.x.to_pt() * x).round().max(1.0);
    let rows = rows(columns, image);
    let width = (columns - SLACK) / x;
    let height = width / shape;
    let start = |at: Abs| at.to_pt().round() - at.to_pt();
    let transform = Transform {
        sy: Ratio::new(rows / (height * y)),
        ..Transform::translate(Abs::pt(start(at.tx) / x), Abs::pt(start(at.ty) / y))
    };
    let size = Size::new(Abs::pt(width), Abs::pt(height));
    Some((size, transform))
}

/// How many Typst makes, worked out as it does, as other rounding could give one more.
#[expect(clippy::cast_possible_truncation, reason = "as Typst does")]
fn rows(columns: f64, image: &Image) -> f64 {
    let shape = image.width() as f32 / image.height() as f32;
    (columns as f32 / shape).ceil().into()
}
