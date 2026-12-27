use std::fmt::Write;

use base64::{Engine, prelude::BASE64_STANDARD};
use md_export_contract::{Asset, ImageFormat};
use quick_xml::{Reader, events::Event};

/// Our plugins measure text in Arimo. Those here are as wide, and most computers have one.
const FONTS: &str = "<style>@font-face{font-family:Arimo;src:local(\"Arimo\"),local(\"Arial\"),local(\"Liberation Sans\"),local(\"Helvetica\")}@font-face{font-family:Arimo;font-weight:bold;src:local(\"Arimo Bold\"),local(\"Arial Bold\"),local(\"Liberation Sans Bold\"),local(\"Helvetica Bold\")}</style>";

/// The attributes of an `img` that shows the image. As an image, an SVG runs and loads nothing, whatever it holds.
pub(crate) fn attributes(asset: &Asset) -> String {
    let (kind, data, size) = match asset.format {
        ImageFormat::Png => ("png", BASE64_STANDARD.encode(&asset.data), None),
        ImageFormat::Jpeg => ("jpeg", BASE64_STANDARD.encode(&asset.data), None),
        ImageFormat::Gif => ("gif", BASE64_STANDARD.encode(&asset.data), None),
        ImageFormat::WebP => ("webp", BASE64_STANDARD.encode(&asset.data), None),
        ImageFormat::Svg => {
            let (svg, size) = prepared(&String::from_utf8_lossy(&asset.data));
            ("svg+xml", BASE64_STANDARD.encode(svg), size)
        }
    };
    let mut attributes = format!("src=\"data:image/{kind};base64,{data}\"");
    if let Some(inline) = asset.inline {
        let _ = write!(
            attributes,
            " class=\"inline\" style=\"height:{:.4}em;vertical-align:{:.4}em\"",
            inline.height, -inline.depth
        );
    } else if let Some((width, height)) = size {
        let _ = write!(attributes, " width=\"{width}\" height=\"{height}\"");
    }
    attributes
}

/// The SVG with a font for its text, and its size in pixels if it only has a shape, which a browser would stretch.
fn prepared(svg: &str) -> (String, Option<(u64, u64)>) {
    let mut reader = Reader::from_str(svg);
    let root = loop {
        match reader.read_event() {
            Ok(Event::Start(root)) => break root,
            Ok(Event::Eof | Event::Empty(_)) | Err(_) => return (svg.into(), None),
            Ok(_) => {}
        }
    };
    let start = usize::try_from(reader.buffer_position()).unwrap_or(svg.len());
    let read = |name: &str| {
        let value = root.try_get_attribute(name).ok()??;
        Some(value.value.into_owned())
    };
    let has_size = |name| read(name).is_some_and(|size| !size.trim_end().ends_with('%'));
    let has_style = read("style").is_some_and(|style| {
        let mut names = style.split(';').filter_map(|rule| rule.split(':').next());
        names.any(|name| matches!(name.trim(), "width" | "height"))
    });
    // From one of them, a browser works out the other.
    let size = if has_size("width") || has_size("height") || has_style {
        None
    } else {
        read("viewBox").and_then(|view| shape(&view))
    };
    let fonts = if svg.contains("Arimo") { FONTS } else { "" };
    let (root, rest) = svg.split_at(start);
    (format!("{root}{fonts}{rest}"), size)
}

fn shape(view: &str) -> Option<(u64, u64)> {
    let numbers = view.split([' ', ',']).filter(|part| !part.is_empty());
    let numbers: Vec<f64> = numbers.map_while(|part| part.parse().ok()).collect();
    let [_, _, width, height] = numbers[..] else {
        return None;
    };
    let whole = |size: f64| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "in range"
        )]
        (size > 0.0 && size < 1e9).then(|| size.round().max(1.0) as u64)
    };
    Some((whole(width)?, whole(height)?))
}
