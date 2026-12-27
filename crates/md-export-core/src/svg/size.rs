//! Gives an SVG both of its sides, in units that all renderers take alike, as each would guess what is missing differently.

use quick_xml::events::BytesStart;

/// Writes the sides that the root element does not say, or says in a unit that depends on something else. A browser
/// works out one from the other by the shape of the `viewBox`. With neither, it would fill the page, so then it is as
/// large as the `viewBox`. Without that, how large the drawing is cannot be told here, and guessing could cut it off.
pub(super) fn complete(root: BytesStart<'static>) -> BytesStart<'static> {
    let read = |name: &str| Some(root.try_get_attribute(name).ok()??.value.into_owned());
    let (width, height) = (read("width"), read("height"));
    let sides = [&width, &height].map(|side| side.as_deref().and_then(pixels));
    let shape = read("viewBox").and_then(|view| shape(&view));
    let sides = match (sides, shape) {
        ([Some(width), Some(height)], _) => [width, height],
        ([Some(width), None], Some([across, down])) => [width, width * down / across],
        ([None, Some(height)], Some([across, down])) => [height * across / down, height],
        ([None, None], Some(shape)) => shape,
        (_, None) => return root,
    };
    let mut sized = BytesStart::new(root.name().as_ref().to_owned());
    let others = root.attributes().flatten();
    sized.extend_attributes(others.filter(|one| !matches!(one.key.as_ref(), "width" | "height")));
    for (name, side) in ["width", "height"].into_iter().zip(sides) {
        // Shorter than most fractions are, and closer than anybody sees.
        let side = (side * 1e4).round() / 1e4;
        sized.push_attribute((name, side.to_string().as_str()));
    }
    sized
}

/// How long something is, unless that depends on the page, such as `50%` or `auto`.
fn pixels(text: &str) -> Option<f64> {
    let text = text.trim().to_ascii_lowercase();
    let units = [
        ("px", 1.0),
        ("pt", 96.0 / 72.0),
        ("pc", 16.0),
        ("in", 96.0),
        ("cm", 96.0 / 2.54),
        ("mm", 96.0 / 25.4),
        ("q", 96.0 / 101.6),
        // Of the text in a browser. An image does not know that around it.
        ("rem", 16.0),
        ("em", 16.0),
        ("ex", 8.0),
    ];
    let unit = units
        .iter()
        .find_map(|(unit, size)| Some((text.strip_suffix(unit)?, *size)));
    let (number, size) = unit.unwrap_or((&text, 1.0));
    let length = number.parse::<f64>().ok()? * size;
    (length.is_finite() && length >= 0.0).then_some(length)
}

fn shape(view: &str) -> Option<[f64; 2]> {
    // A sign also starts the next number, but not the one after an `e`.
    let mut spaced = String::with_capacity(view.len());
    for next in view.chars() {
        if matches!(next, '-' | '+') && !spaced.ends_with(['e', 'E']) {
            spaced.push(' ');
        }
        spaced.push(next);
    }
    let numbers = spaced.split(|c: char| c == ',' || c.is_ascii_whitespace());
    let numbers = numbers.filter(|part| !part.is_empty());
    let numbers: Result<Vec<f64>, _> = numbers.map(str::parse).collect();
    let [_, _, width, height] = numbers.ok()?[..] else {
        return None;
    };
    let is_size = |size: f64| size > 0.0 && size < 1e9;
    (is_size(width) && is_size(height)).then_some([width, height])
}
