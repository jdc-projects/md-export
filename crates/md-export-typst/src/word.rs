//! What the Word plugin needs of a document but cannot find out in TypeScript: checked options, where links lead, the
//! colours of code, and its pictures as Word can show them.

use std::{collections::BTreeMap, io};

use base64::{Engine, prelude::BASE64_STANDARD};
use image::codecs::{jpeg::JpegEncoder, png::PngEncoder};
use image::{DynamicImage, ImageEncoder, ImageResult};
use md_export_contract::{
    Asset, ImageFormat, Kind, Node, Piece as BandPiece, Problem, RenderRequest, Width,
};
use md_export_render::{
    code::{self, Look, Piece},
    inline_images, is_dark, problem, problem_at, title_of, wrong,
};
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{Indent, Tree as Drawing, WriteOptions},
};
use serde_json::{Value, json};

use typst::{
    World,
    comemo::{Track, evict},
    diag::{LoadError, LoadedWithin},
    foundations::Bytes,
    loading::{LoadSource, Loaded},
    syntax::{Span, Spanned},
    visualize::{ExchangeFormat, RasterImage, SvgImage},
};

use crate::{
    fonts::{choose_fonts, other_fonts},
    options::Options,
    page::{Assets, Tree},
    sources::Sources,
    words::expand_tabs,
};
use md_export_text::fonts::Choice;

/// For drawings, as in a PDF. Those of our plugins name their own.
const FONTS: [&str; 3] = ["Libertinus Serif", "DejaVu Sans Mono", "Noto Color Emoji"];
/// The pixels of a bitmap for each that the document shows, unless that makes a side longer than `LONGEST`.
const SCALE: f32 = 2.0;
const PIXELS_PER_POINT: f64 = 96.0 / 72.0;
const LONGEST: f32 = 2000.0;
/// In points.
const LARGEST_PAPER: f64 = 22.0 * 72.0;
/// Word opens no table with more.
const COLUMNS: usize = 63;
/// What fonts can be called on Windows.
const LONGEST_NAME: usize = 31;
/// Little is lost, and photos stay small.
const QUALITY: u8 = 92;

/// Gives JSON, for the plugin.
pub(crate) fn prepare(
    request: &RenderRequest,
    options: &Options,
    warnings: &mut Vec<Problem>,
) -> Result<Vec<u8>, Problem> {
    let view = options.view(false, request)?;
    let sides = [view["width"].as_f64(), height(&view)];
    if sides.into_iter().flatten().any(|side| side > LARGEST_PAPER) {
        let message = format!(
            "{:?} is larger than the 22in that Word allows",
            options.paper
        );
        return Err(wrong("paper", message));
    }
    check_fonts(request, options)?;
    let is_dark = is_dark("code_theme", &options.code_theme)?;
    check_tables(&request.document, &request.document)?;
    let inline = inline_images(request);
    let Tree {
        mut root,
        mut notes,
        leads,
        ..
    } = Tree::of(request, warnings);
    colour(&mut root, is_dark);
    for note in notes.values_mut() {
        colour(note, is_dark);
    }

    let Choice {
        fonts, fallbacks, ..
    } = choose_fonts(FONTS[0], &[], &[], request, warnings)?;
    let families: Vec<_> = FONTS
        .into_iter()
        .chain(fallbacks.iter().map(String::as_str))
        .collect();
    let world = Sources::new(Value::Null, Assets::new(), fonts);
    let page = largest_page(&request.document, &view);
    let mut uses = BTreeMap::new();
    find_uses(&request.document, page, &mut uses);
    find_band_uses(request, &mut uses);
    let pictures = request.assets.iter().map(|(name, asset)| {
        let name = format!("asset:{name}");
        let uses = uses.get(&*name).map_or(&[][..], Vec::as_slice);
        let picture = picture(asset, &world, &families, uses)?;
        evict(0); // or Typst keeps the pixels of each
        Ok((name, picture))
    });
    let pictures: Result<BTreeMap<_, _>, Problem> = pictures.collect();
    let prepared = json!({
        "title": title_of(request, &inline),
        "root": root,
        "notes": notes,
        "leads": leads,
        "options": view,
        "design": request.design,
        "header": request.header,
        "footer": request.footer,
        "pictures": pictures?,
        "inline": inline,
    });
    serde_json::to_vec(&prepared).map_err(|error| problem(error.to_string()))
}

/// The most room for text that a page of the document has, in points.
fn largest_page(document: &Node, view: &Value) -> [f64; 2] {
    let is_turned = document.children().iter().any(Node::is_landscape);
    ["line", "height"].map(|side| {
        let of = |view: &Value| view[side].as_f64().unwrap_or_default();
        let turned = if is_turned { of(&view["turned"]) } else { 0.0 };
        of(view).max(turned)
    })
}

fn check_fonts(request: &RenderRequest, options: &Options) -> Result<(), Problem> {
    let is_name = |name: &str| {
        !name.trim().is_empty()
            && name.chars().count() <= LONGEST_NAME
            && !name.contains(|character: char| character.is_control() || character == ';')
    };
    if !is_name(&options.font) {
        let message = format!("{:?} is not the name of a font", options.font);
        return Err(wrong("font", message));
    }
    let others = other_fonts(request.design.as_ref());
    match others.into_iter().find(|(_, font)| !is_name(font)) {
        Some((setting, font)) => {
            let message = format!("Word takes no font called {font:?}");
            Err(wrong(setting, message))
        }
        None => Ok(()),
    }
}

fn height(view: &Value) -> Option<f64> {
    Some(
        view["height"].as_f64()?
            + view["top"]["margin"].as_f64()?
            + view["bottom"]["margin"].as_f64()?,
    )
}

/// `place` is the last node whose line is known.
fn check_tables<'a>(node: &'a Node, place: &'a Node) -> Result<(), Problem> {
    let place = if node.position.is_some() { node } else { place };
    if let Kind::TableRow { children } = &node.kind
        && children.len() > COLUMNS
    {
        let message = format!("table with more than {COLUMNS} columns, the most that Word allows");
        return Err(problem_at(place, message));
    }
    let mut children = node.children().iter();
    children.try_for_each(|child| check_tables(child, place))
}

/// The width and height in pixels that the document wants a picture to have, if any.
type Use = [Option<f64>; 2];

fn find_band_uses<'a>(request: &'a RenderRequest, uses: &mut BTreeMap<&'a str, Vec<Use>>) {
    let bands = [&request.header, &request.footer].into_iter().flatten();
    let pieces = bands.flat_map(|band| [&band.left, &band.middle, &band.right]);
    for piece in pieces.flatten() {
        if let BandPiece::Image { image } = piece {
            let wanted = [None, Some(image.height * PIXELS_PER_POINT)];
            uses.entry(&image.url).or_default().push(wanted);
        }
    }
}

/// Finds these by address. None is larger than `page`, the space for text in points.
fn find_uses<'a>(node: &'a Node, page: [f64; 2], uses: &mut BTreeMap<&'a str, Vec<Use>>) {
    if let Kind::Image { url, .. } = &node.kind {
        let [widest, tallest] = page.map(|side| side * PIXELS_PER_POINT);
        let data = node.data.as_ref();
        let width = data
            .and_then(|data| data.width.as_ref())
            .map(|width| match width {
                Width::Pixels(width) => width.min(widest),
                Width::Percent { percent } => (percent / 100.0).min(1.0) * widest,
            });
        let height = data.and_then(|data| data.height);
        let wanted = [width, height.map(|height| height.min(tallest))];
        uses.entry(url).or_default().push(wanted);
    }
    for child in node.children() {
        find_uses(child, page, uses);
    }
}

/// Gives each block of code its `lines`, in pieces.
fn colour(view: &mut Value, is_dark: bool) {
    if view["type"] == "code" {
        let code = view["value"].as_str().unwrap_or_default();
        let lines: Vec<_> = code.lines().map(expand_tabs).collect();
        let lines = code::highlight(&lines.join("\n"), view["lang"].as_str());
        let piece = |piece: &Piece| shown(piece, is_dark);
        let lines = lines.iter().map(|line| line.iter().map(piece).collect());
        view["lines"] = lines.collect::<Vec<Value>>().into();
        return;
    }
    if let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            colour(child, is_dark);
        }
    }
}

fn shown(piece: &Piece, is_dark: bool) -> Value {
    let Look {
        colour,
        is_bold,
        is_italic,
        is_underlined,
    } = piece.look;
    json!({
        "text": piece.text,
        "colour": colour.and_then(|colour| code::colours(is_dark).nth(colour)),
        "bold": is_bold,
        "italic": is_italic,
        "underline": is_underlined,
    })
}

/// The picture's size in pixels, and its files as Word takes them if it does not take the one that the plugin has.
fn picture(
    asset: &Asset,
    world: &Sources,
    families: &[&str],
    uses: &[Use],
) -> Result<Value, Problem> {
    let data = Bytes::new(asset.data.clone());
    let format = match asset.format {
        ImageFormat::Svg => return drawing(data, world, families, uses),
        ImageFormat::Png => ExchangeFormat::Png,
        ImageFormat::Jpeg => ExchangeFormat::Jpg,
        ImageFormat::Gif | ImageFormat::WebP => {
            return Err(problem("only takes SVG, PNG and JPEG"));
        }
    };
    let picture = RasterImage::plain(data, format).map_err(problem)?;
    let mut view = json!({
        "width": picture.width(),
        "height": picture.height(),
        "type": if asset.format == ImageFormat::Png { "png" } else { "jpg" },
    });
    // Word does not turn a photo as the camera was held.
    if picture.exif_rotation().is_some_and(|side| side > 1) {
        view["data"] = BASE64_STANDARD
            .encode(turned(&picture, asset.format)?)
            .into();
    }
    Ok(view)
}

/// In its own format, as only a PNG can be transparent.
fn turned(picture: &RasterImage, format: ImageFormat) -> Result<Vec<u8>, Problem> {
    let mut file = vec![];
    let to = io::Cursor::new(&mut file);
    let written = if format == ImageFormat::Png {
        write(picture.dynamic(), PngEncoder::new(to), picture.icc())
    } else {
        let pixels = DynamicImage::ImageRgb8(picture.dynamic().to_rgb8());
        let encoder = JpegEncoder::new_with_quality(to, QUALITY);
        write(&pixels, encoder, picture.icc())
    };
    written.map_err(|error| problem(error.to_string()))?;
    Ok(file)
}

fn write(
    pixels: &DynamicImage,
    mut encoder: impl ImageEncoder,
    profile: Option<&Bytes>,
) -> ImageResult<()> {
    if let Some(profile) = profile {
        // Without it, colours are only a little off.
        let _ = encoder.set_icc_profile(profile.to_vec());
    }
    pixels.write_with_encoder(encoder)
}

/// As shapes alone, as Word has neither the fonts of a drawing nor all of SVG, and as a bitmap for other programs.
fn drawing(
    data: Bytes,
    world: &Sources,
    families: &[&str],
    uses: &[Use],
) -> Result<Value, Problem> {
    let world: &dyn World = world;
    let drawing = SvgImage::with_fonts_images(data.clone(), world.track(), families, None)
        .map_err(|error| broken(error, data))?;
    let options = WriteOptions {
        coordinates_precision: 4,
        transforms_precision: 6,
        indent: Indent::None,
        attributes_indent: Indent::None,
        ..WriteOptions::default()
    };
    Ok(json!({
        "width": drawing.width(),
        "height": drawing.height(),
        "type": "svg",
        "data": BASE64_STANDARD.encode(drawing.tree().to_string(&options)),
        "bitmap": BASE64_STANDARD.encode(bitmap(drawing.tree(), uses)?),
    }))
}

fn broken(error: LoadError, data: Bytes) -> Problem {
    let source = Spanned::new(LoadSource::Bytes, Span::detached());
    problem(error.within(&Loaded::new(source, data)).message.as_str())
}

/// How many times its own size the drawing is where it is largest.
fn zoom(drawing: &Drawing, uses: &[Use]) -> f32 {
    let own = [drawing.size().width(), drawing.size().height()];
    let zooms = uses.iter().map(|wanted| {
        let sides = wanted.iter().zip(own);
        #[expect(clippy::cast_possible_truncation, reason = "no page needs more")]
        let sides = sides.filter_map(|(wanted, own)| Some((*wanted)? as f32 / own));
        sides.reduce(f32::max).unwrap_or(1.0)
    });
    let largest = zooms.reduce(f32::max).unwrap_or(1.0);
    if largest > 0.0 { largest } else { 1.0 }
}

fn bitmap(drawing: &Drawing, uses: &[Use]) -> Result<Vec<u8>, Problem> {
    let size = drawing.size();
    let scale = (SCALE * zoom(drawing, uses)).min(LONGEST / size.width().max(size.height()));
    // At least a pixel each way, however thin the drawing is.
    let mut pixels = size
        .scale_by(scale)
        .map(|size| size.to_int_size())
        .and_then(|size| Pixmap::new(size.width(), size.height()))
        .ok_or_else(|| problem("a drawing has no size"))?;
    let scale = Transform::from_scale(scale, scale);
    resvg::render(drawing, scale, &mut pixels.as_mut());
    pixels
        .encode_png()
        .map_err(|error| problem(error.to_string()))
}
