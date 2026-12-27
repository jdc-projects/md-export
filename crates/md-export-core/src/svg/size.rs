//! Gives an SVG both of its sides, as every renderer would guess the missing ones differently.

use quick_xml::events::BytesStart;

/// What a browser takes without a `viewBox`, in pixels.
const UNKNOWN: [f64; 2] = [300.0, 150.0];

/// A length and its unit, such as `2.5` and `cm`.
type Length<'a> = (f64, &'a str);

/// Adds the sides that the root element does not say. A browser works out one from the other by the shape of the
/// `viewBox`. With neither, it would fill the page, so then it is as large as the `viewBox`.
pub(super) fn complete(root: BytesStart<'static>) -> BytesStart<'static> {
    let read = |name: &str| Some(root.try_get_attribute(name).ok()??.value.into_owned());
    let (width, height) = (read("width"), read("height"));
    let shape = read("viewBox").and_then(|view| shape(&view));
    let [across, down] = shape.unwrap_or(UNKNOWN);
    let sides = match (
        width.as_deref().and_then(length),
        height.as_deref().and_then(length),
    ) {
        (Some(_), Some(_)) => return root,
        (Some(width), None) if shape.is_some() => [width, (width.0 * down / across, width.1)],
        (None, Some(height)) if shape.is_some() => [(height.0 * across / down, height.1), height],
        (width, height) => [width.unwrap_or((across, "")), height.unwrap_or((down, ""))],
    };
    let mut sized = BytesStart::new(root.name().as_ref().to_owned());
    let others = root.attributes().flatten();
    sized.extend_attributes(others.filter(|one| !matches!(one.key.as_ref(), "width" | "height")));
    for (name, (number, unit)) in ["width", "height"].into_iter().zip(sides) {
        sized.push_attribute((name, format!("{number}{unit}").as_str()));
    }
    sized
}

/// One that says how large something is by itself, unlike `50%` or `auto`.
fn length(text: &str) -> Option<Length<'_>> {
    let text = text.trim();
    let units = ["px", "pt", "pc", "mm", "cm", "in", "em", "ex"];
    let unit = units.into_iter().find(|unit| text.ends_with(unit));
    let (number, unit) = text.split_at(text.len() - unit.map_or(0, str::len));
    let number: f64 = number.parse().ok()?;
    (number.is_finite() && number >= 0.0).then_some((number, unit))
}

fn shape(view: &str) -> Option<[f64; 2]> {
    let numbers = view.split(|c: char| c == ',' || c.is_ascii_whitespace());
    let numbers = numbers.filter(|part| !part.is_empty());
    let numbers: Vec<f64> = numbers.map_while(|part| part.parse().ok()).collect();
    let [_, _, width, height] = numbers[..] else {
        return None;
    };
    let is_size = |size: f64| size > 0.0 && size < 1e9;
    (is_size(width) && is_size(height)).then_some([width, height])
}
