use std::collections::{BTreeMap, HashMap};

use md_export_contract::{Asset, ImageFormat, Kind, Node};
use percent_encoding::percent_decode_str;

use crate::{At, Error, Files, Warning, files::is_network, raster, svg};

pub type Assets = BTreeMap<String, Asset>;

/// Adds an asset under a name that no other has.
pub(crate) fn add(assets: &mut Assets, asset: Asset) -> String {
    let name = format!("image{}", assets.len() + 1);
    assets.insert(name.clone(), asset);
    name
}

/// Refuses images in the source that claim to come from a plugin.
pub(crate) fn check_names(node: &Node) -> Result<(), Error> {
    if let Kind::Image { url, .. } = &node.kind
        && url.starts_with("asset:")
    {
        return Err(reserved(url, At::node(node)));
    }
    node.children().iter().try_for_each(check_names)
}

fn reserved(url: &str, at: At) -> Error {
    Error::Document {
        at,
        message: format!("{url} is a name for plugins, not an image"),
    }
}

/// Loads the document's own images into `assets`, and replaces each that cannot be drawn with a link. GIF and WebP images
/// become PNG, unless `takes` has them.
///
/// # Errors
/// If a local image is missing, unreadable, damaged or outside what the document may read.
pub fn load(
    root: &mut Node,
    files: &dyn Files,
    takes: &[ImageFormat],
    assets: &mut Assets,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    let mut loader = Loader {
        files,
        takes,
        warnings,
        names: HashMap::new(),
        assets,
    };
    loader.visit(root, false)
}

struct Loader<'a> {
    files: &'a dyn Files,
    takes: &'a [ImageFormat],
    warnings: &'a mut Vec<Warning>,
    /// The asset each path became, or `None` for a format that cannot be drawn.
    names: HashMap<String, Option<String>>,
    assets: &'a mut Assets,
}

impl Loader<'_> {
    fn visit(&mut self, node: &mut Node, in_link: bool) -> Result<(), Error> {
        let at = At::node(node);
        if let Kind::Image { url, title, alt } = &mut node.kind {
            if let Some(name) = url.strip_prefix("asset:") {
                let is_known = self.assets.contains_key(name);
                return is_known.then_some(()).ok_or_else(|| reserved(url, at));
            }
            if let Some(name) = self.name(url, &at)? {
                *url = format!("asset:{name}");
                return Ok(());
            }
            let text = Kind::Text {
                value: alt.take().unwrap_or_else(|| url.clone()),
            };
            node.kind = if in_link {
                text
            } else {
                Kind::Link {
                    url: std::mem::take(url),
                    title: title.take(),
                    children: vec![Node {
                        kind: text,
                        position: node.position,
                        data: node.source(),
                    }],
                }
            };
            return Ok(());
        }
        let in_link = in_link || matches!(node.kind, Kind::Link { .. });
        for child in node.children_mut().into_iter().flatten() {
            self.visit(child, in_link)?;
        }
        Ok(())
    }

    fn name(&mut self, url: &str, at: &At) -> Result<Option<String>, Error> {
        let error = |message: String| Error::Document {
            at: at.clone(),
            message,
        };
        let decoded = percent_decode_str(url).decode_utf8_lossy();
        if has_scheme(&decoded) || is_network(&decoded) {
            self.warn(at, format!("remote image is not fetched: {}", short(url)));
            return Ok(None);
        }
        // GitHub links often end `?raw=true`.
        let end = url.find(['?', '#']).unwrap_or(url.len());
        let path = percent_decode_str(&url[..end])
            .decode_utf8_lossy()
            .into_owned();
        if let Some(name) = self.names.get(&path) {
            return Ok(name.clone());
        }
        let data = self
            .files
            .read(&path)
            .map_err(|cause| error(format!("image {path}: {cause}")))?;
        let asset = self.asset(data, &path, at).map_err(error)?;
        let name = asset.map(|asset| add(self.assets, asset));
        self.names.insert(path, name.clone());
        Ok(name)
    }

    fn asset(&mut self, data: Vec<u8>, path: &str, at: &At) -> Result<Option<Asset>, String> {
        let Some(mut format) = format_of(&data) else {
            self.warn(
                at,
                format!("image {path} is not an SVG, PNG, JPEG, GIF or WebP"),
            );
            return Ok(None);
        };
        let failed = |cause: String| format!("image {path}: {cause}");
        let data = if format == ImageFormat::Svg {
            let cleaned = svg::clean(&data).map_err(failed)?;
            if cleaned.removed > 0 {
                let message = format!("image {path}: references to other files are left out");
                self.warn(at, message);
            }
            cleaned.data
        } else if matches!(format, ImageFormat::Gif | ImageFormat::WebP) {
            // Also where it stays as it is, as only this finds what is damaged.
            let picture = raster::first_picture(&data, format).map_err(failed)?;
            if self.takes.contains(&format) && !picture.is_turned {
                data
            } else {
                format = ImageFormat::Png;
                picture.into_png().map_err(failed)?
            }
        } else {
            data
        };
        Ok(Some(Asset {
            format,
            data,
            inline: None,
        }))
    }

    fn warn(&mut self, at: &At, message: String) {
        self.warnings.push(Warning {
            at: at.clone(),
            message,
        });
    }
}

/// What an image really is, whatever its name says.
pub(crate) fn format_of(data: &[u8]) -> Option<ImageFormat> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(ImageFormat::Png);
    }
    if data.starts_with(b"\xff\xd8\xff") {
        return Some(ImageFormat::Jpeg);
    }
    if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        return Some(ImageFormat::Gif);
    }
    if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        return Some(ImageFormat::WebP);
    }
    svg::is_svg(data).then_some(ImageFormat::Svg)
}

/// One letter is a Windows drive, not a scheme.
pub(crate) fn has_scheme(url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
    })
}

fn short(url: &str) -> String {
    const LONGEST: usize = 100;
    if url.chars().count() <= LONGEST {
        return url.into();
    }
    url.chars().take(LONGEST).chain(['…']).collect()
}
