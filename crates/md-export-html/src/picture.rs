use std::fmt::Write;

use base64::{Engine, prelude::BASE64_STANDARD};
use md_export_contract::{Asset, ImageFormat};
use quick_xml::{Reader, events::Event};

/// Our plugins measure text in Arimo. Those here are as wide, and most computers have one.
const FONTS: &str = "<style>@font-face{font-family:Arimo;src:local(\"Arimo\"),local(\"Arial\"),local(\"Liberation Sans\"),local(\"Helvetica\")}@font-face{font-family:Arimo;font-weight:bold;src:local(\"Arimo Bold\"),local(\"Arial Bold\"),local(\"Liberation Sans Bold\"),local(\"Helvetica Bold\")}</style>";

/// The attributes of an `img` that shows the image. As an image, an SVG runs and loads nothing, whatever it holds.
pub(crate) fn attributes(asset: &Asset) -> String {
    let (kind, data) = match asset.format {
        ImageFormat::Png => ("png", BASE64_STANDARD.encode(&asset.data)),
        ImageFormat::Jpeg => ("jpeg", BASE64_STANDARD.encode(&asset.data)),
        ImageFormat::Gif => ("gif", BASE64_STANDARD.encode(&asset.data)),
        ImageFormat::WebP => ("webp", BASE64_STANDARD.encode(&asset.data)),
        ImageFormat::Svg => {
            let svg = with_font(&String::from_utf8_lossy(&asset.data));
            ("svg+xml", BASE64_STANDARD.encode(svg))
        }
    };
    let mut attributes = format!("src=\"data:image/{kind};base64,{data}\"");
    if let Some(inline) = asset.inline {
        let _ = write!(
            attributes,
            " class=\"inline\" style=\"height:{:.4}em;vertical-align:{:.4}em\"",
            inline.height, -inline.depth
        );
    }
    attributes
}

/// The SVG with a font for its text.
fn with_font(svg: &str) -> String {
    if !svg.contains("Arimo") {
        return svg.into();
    }
    let mut reader = Reader::from_str(svg);
    loop {
        match reader.read_event() {
            Ok(Event::Start(_)) => break,
            Ok(Event::Eof | Event::Empty(_)) | Err(_) => return svg.into(),
            Ok(_) => {}
        }
    }
    let start = usize::try_from(reader.buffer_position()).unwrap_or(svg.len());
    let (root, rest) = svg.split_at(start);
    format!("{root}{FONTS}{rest}")
}
