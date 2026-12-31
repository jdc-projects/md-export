use std::{
    collections::{BTreeMap, HashMap},
    fmt::Write,
};

use base64::{Engine, prelude::BASE64_STANDARD};
use md_export_contract::{Asset, ImageFormat};
use quick_xml::{Reader, escape::unescape, events::Event};

use crate::write::escape;

/// Our plugins measure text in Arimo. Those here are as wide, and most computers have one.
const FONTS: &str = "<style>@font-face{font-family:Arimo;src:local(\"Arimo\"),local(\"Arial\"),local(\"Liberation Sans\"),local(\"Helvetica\")}@font-face{font-family:Arimo;font-weight:bold;src:local(\"Arimo Bold\"),local(\"Arial Bold\"),local(\"Liberation Sans Bold\"),local(\"Helvetica Bold\")}</style>";

/// Where a picture goes. No text has this, as its `<` is escaped.
const MARK: &str = "<img src=\"asset:";

/// The attributes of an `img` for each picture, by its address. [`fill`] puts it there.
pub(crate) fn all(assets: &BTreeMap<String, Asset>) -> HashMap<String, String> {
    let all = assets.iter().map(|(name, asset)| {
        let url = format!("asset:{name}");
        let attributes = attributes(&url, asset);
        (url, attributes)
    });
    all.collect()
}

fn attributes(url: &str, asset: &Asset) -> String {
    let mut attributes = format!("src=\"{}\"", escape(url));
    if let Some(inline) = asset.inline {
        let _ = write!(
            attributes,
            " class=\"inline\" style=\"height:{:.4}em;vertical-align:{:.4}em\"",
            inline.height, -inline.depth
        );
    }
    attributes
}

/// Adds `html` to the page, with its pictures. They can be large, so they are nowhere else before.
pub(crate) fn fill(page: &mut String, html: &str, assets: &BTreeMap<String, Asset>) {
    let mut rest = html;
    while let Some((before, after)) = rest.split_once(MARK) {
        page.push_str(before);
        let (name, after) = after.split_once('"').unwrap_or((after, ""));
        page.push_str("<img src=\"");
        if let Some(asset) = assets.get(&*unescape(name).unwrap_or_default()) {
            put(page, asset);
        }
        page.push('"');
        rest = after;
    }
    page.push_str(rest);
}

/// As an image, an SVG runs and loads nothing, whatever it holds.
fn put(page: &mut String, asset: &Asset) {
    let kind = match asset.format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpeg",
        ImageFormat::Gif => "gif",
        ImageFormat::WebP => "webp",
        ImageFormat::Svg => {
            page.push_str("data:image/svg+xml;base64,");
            let svg = with_font(&String::from_utf8_lossy(&asset.data));
            return BASE64_STANDARD.encode_string(svg, page);
        }
    };
    let _ = write!(page, "data:image/{kind};base64,");
    BASE64_STANDARD.encode_string(&asset.data, page);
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
