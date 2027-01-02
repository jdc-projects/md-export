use std::{fs, io::Cursor, path::Path};

use base64::{Engine, prelude::BASE64_STANDARD};
use md_export_contract::{Asset, ImageFormat};
use md_export_core::{Assets, Directory, load_images, parse};
use tempfile::TempDir;

use image::{
    Frame, ImageEncoder, ImageReader, Rgba, RgbaImage,
    codecs::{gif::GifEncoder, webp::WebPEncoder},
};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

/// A directory `docs` to convert from, beside a file it must not reach.
fn folder() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    let docs = folder.path().join("docs");
    fs::create_dir_all(docs.join("a b")).unwrap();
    fs::write(folder.path().join("outside.png"), PNG).unwrap();
    fs::write(docs.join("a b/in.png"), PNG).unwrap();
    fs::write(docs.join("in.bmp"), b"BM").unwrap();
    fs::write(docs.join("sound.webp"), b"RIFF\x04\0\0\0WAVE").unwrap();
    folder
}

fn load(folder: &Path, markdown: &str) -> Result<(String, Assets, Vec<String>), String> {
    load_for(&[], folder, markdown)
}

fn load_for(
    takes: &[ImageFormat],
    folder: &Path,
    markdown: &str,
) -> Result<(String, Assets, Vec<String>), String> {
    let docs = folder.join("docs");
    let files = Directory::new(&docs, &docs).unwrap();
    let mut warnings = vec![];
    let mut document = parse(markdown, &[], &mut warnings).unwrap();
    let mut assets = Assets::new();
    load_images(
        &mut document.root,
        &files,
        takes,
        &mut assets,
        &mut warnings,
    )
    .map_err(|e| e.to_string())?;
    let tree = serde_json::to_string(&document.root).unwrap();
    let warnings = warnings.iter().map(ToString::to_string).collect();
    Ok((tree, assets, warnings))
}

#[test]
fn local_images_become_assets_once() {
    let folder = folder();
    let text = "![a](a%20b/in.png) ![b](<a b/in.png>) ![c](a%20b/in.png?raw=true)";
    let (tree, assets, warnings) = load(folder.path(), text).unwrap();
    assert_eq!(tree.matches(r#""url":"asset:image1""#).count(), 3, "{tree}");
    let png = Asset {
        format: ImageFormat::Png,
        data: PNG.into(),
        inline: None,
    };
    assert_eq!(
        assets.into_iter().collect::<Vec<_>>(),
        [("image1".into(), png)]
    );
    assert_eq!(warnings, [""; 0]);
}

#[test]
fn what_cannot_be_drawn_becomes_a_link() {
    let folder = folder();
    for url in [
        "https://example.com/a.png",
        "HTTP://example.com/a.png",
        "data:image/png;base64,AAAA",
        "file:///etc/passwd",
        "//server/share/a.png",
        "%2F%2Fserver/share/a.png",
        r"\\\\server\share\a.png",
        r"/\\server/a.png",
        "%5C%3F%3F%5CUNC%5Cserver%5Cshare%5Ca.png",
        "in.bmp",
        "sound.webp",
    ] {
        let (tree, assets, warnings) = load(folder.path(), &format!("![alt]({url})")).unwrap();
        assert!(tree.contains(r#""type":"link""#), "{url}: {tree}");
        assert!(tree.contains(r#""value":"alt""#), "{url}: {tree}");
        assert!(assets.is_empty(), "{url}");
        assert_eq!(warnings.len(), 1, "{url}");
        assert!(warnings[0].starts_with("line 1: "), "{url}");
    }
    let (tree, ..) = load(folder.path(), "[![alt](https://a.b/c)](https://d.e)").unwrap();
    assert_eq!(tree.matches(r#""type":"link""#).count(), 1, "{tree}");
}

#[test]
fn files_outside_the_root_are_refused() {
    let folder = folder();
    let outside = folder.path().join("outside.png");
    let outside = outside.to_str().unwrap().replace('\\', "/"); // a backslash is an escape
    for name in ["12:30.png", "a%20b:c.png", "Z:/c.png"] {
        let error = load(folder.path(), &format!("![]({name})"));
        assert!(error.is_err(), "{name} is no address, but not there");
    }
    for (url, cause) in [
        ("../outside.png", "outside the image root"),
        ("a%20b/../../outside.png", "outside the image root"),
        ("%2e%2e/outside.png", "outside the image root"),
        (&outside, "outside the image root"),
        ("missing.png", "not found"),
        ("a%20b", "not found"),
        ("asset:x", "a name for plugins"),
    ] {
        let error = load(folder.path(), &format!("text\n\n![a](<{url}>)")).unwrap_err();
        assert!(error.contains(cause), "{url}: {error}");
        assert!(error.starts_with("line 3: "), "{url}: {error}");
    }
}

#[cfg(unix)]
#[test]
fn symbolic_links_may_not_lead_outside() {
    let folder = folder();
    let docs = folder.path().join("docs");
    std::os::unix::fs::symlink("../outside.png", docs.join("out.png")).unwrap();
    std::os::unix::fs::symlink("..", docs.join("up")).unwrap();
    std::os::unix::fs::symlink("a b/in.png", docs.join("within.png")).unwrap();
    for url in ["out.png", "up/outside.png"] {
        let error = load(folder.path(), &format!("![a]({url})")).unwrap_err();
        assert!(error.contains("outside the image root"), "{url}: {error}");
    }
    assert_eq!(load(folder.path(), "![a](within.png)").unwrap().1.len(), 1);
}

fn svg(body: &str) -> Result<(String, usize), String> {
    let folder = folder();
    let text = format!(r#"<svg xmlns="http://www.w3.org/2000/svg">{body}</svg>"#);
    fs::write(folder.path().join("docs/a.svg"), text).unwrap();
    let (_, assets, warnings) = load(folder.path(), "![a](a.svg)")?;
    let data = String::from_utf8(assets["image1"].data.clone()).unwrap();
    Ok((data, warnings.len()))
}

#[test]
fn svgs_keep_what_is_inside_them() {
    for body in [
        "<use href=\"#a\"/>",
        "<a href=\"https://keep.me\"><path/></a>",
        "<rect fill=\"url(&quot;#g&quot;)\"/>",
        "<style>/* url(a) @import url(a)*/rect{fill:url(\"#g\")}</style>",
        "<style>@font-face{src:url(\"data:font/woff2;base64,AAAA\")}</style>",
        "<g aria-label=\"call url(x) now\"/>",
        "<image href=\"data:image/png;base64,AAAA\"/>",
        "<text>url(http://just.text) &amp; more</text>",
    ] {
        let (data, warnings) = svg(body).unwrap();
        let plain = |text: &str| text.replace("&quot;", "\"");
        assert!(plain(&data).contains(&plain(body)), "{body}: {data}");
        assert_eq!(warnings, 0, "{body}");
    }
}

#[test]
fn svgs_lose_what_they_would_load() {
    for body in [
        r#"<image href="http://bad.example/a.png"/>"#,
        r#"<image xlink:href="bad.png"/>"#,
        r#"<use href="bad.svg#a"/>"#,
        r#"<g xml:base="http://bad.example/"/>"#,
        r#"<style>a::after{content:"\"";fill:url(bad)}</style>"#,
        r#"<rect fill="URL( 'http://bad.example' )"/>"#,
        r#"<rect style="fill:url(bad.svg#g)"/>"#,
        "<style>@import 'bad.css'; rect{}</style>",
        "<style>@import url('bad?a;b&amp;c;d'); rect{}</style>",
        "<style>rect{fill:u&#114;l(bad)}</style>",
        "<style>' \n rect{fill:url(bad)}</style>",
        "<style><![CDATA[rect{fill:url(bad)}]]></style>",
        r#"<image href="&#98;ad.png"/>"#,
        r#"<image href="data:image/svg+xml;charset=utf-8,%3Csvg%3E%3Cimage href='bad'/%3E%3C/svg%3E"/>"#,
        r#"<image href="data:image/png,%3Csvg%3E%3Cimage href='bad'/%3E%3C/svg%3E"/>"#,
        "<?xml-stylesheet href='bad.css'?>",
    ] {
        let (data, warnings) = svg(body).unwrap();
        assert!(!data.contains("bad"), "{body}: {data}");
        assert_eq!(warnings, 1, "{body}: {data}");
    }
}

#[test]
fn pictures_in_each_other_end_somewhere() {
    let within = |depth: usize| {
        (0..depth).fold("<svg><path/></svg>".to_owned(), |inner, _| {
            let data = BASE64_STANDARD.encode(inner);
            format!(r#"<svg><image href="data:image/svg+xml;base64,{data}"/></svg>"#)
        })
    };
    assert_eq!(svg(&within(4)).unwrap().1, 0);
    assert_eq!(svg(&within(5)).unwrap().1, 1);
}

#[test]
fn broken_and_hostile_svgs_are_errors() {
    let folder = folder();
    let entity = r#"<!DOCTYPE svg [<!ENTITY a "b">]><svg>&a;</svg>"#;
    for text in [entity, "<svg><a></b></svg>", "<svg a='1' a='2'/>"] {
        fs::write(folder.path().join("docs/a.svg"), text).unwrap();
        let error = load(folder.path(), "![a](a.svg)").unwrap_err();
        assert!(error.starts_with("line 1: image a.svg: "), "{error}");
    }
}

#[test]
fn an_svg_may_say_what_kind_of_document_it_is() {
    let folder = folder();
    let public =
        r#"<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://bad.example/svg11.dtd">"#;
    let text = format!(r#"{public}<svg xmlns="http://www.w3.org/2000/svg"><path/></svg>"#);
    fs::write(folder.path().join("docs/a.svg"), text).unwrap();
    let (_, assets, warnings) = load(folder.path(), "![a](a.svg)").unwrap();
    let data = String::from_utf8(assets["image1"].data.clone()).unwrap();
    assert!(data.contains("<path/>") && !data.contains("bad"), "{data}");
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn removing_an_import_keeps_the_rules_after_it() {
    let import = "@import 'https://fonts.example/css?family=A:wght@400;700&amp;b';";
    let (data, _) = svg(&format!("<style>{import}.t{{fill:blue}}</style>")).unwrap();
    assert!(data.contains("<style>.t{fill:blue}</style>"), "{data}");
}

#[test]
fn xmp_metadata_is_dropped_quietly() {
    let (data, warnings) = svg("<metadata><?xpacket begin=''?></metadata><path/>").unwrap();
    assert!(data.contains("<path/>"), "{data}");
    assert_eq!(warnings, 0);
}

const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);
const BLUE: Rgba<u8> = Rgba([0, 0, 255, 255]);
const CLEAR: Rgba<u8> = Rgba([0, 0, 0, 0]);

/// Red at the left, and at the right what is given.
fn picture(right: Rgba<u8>) -> RgbaImage {
    RgbaImage::from_fn(4, 2, |x, _| if x < 2 { RED } else { right })
}

fn gif(pictures: &[RgbaImage]) -> Vec<u8> {
    let mut data = vec![];
    let frames = pictures.iter().cloned().map(Frame::new);
    GifEncoder::new(&mut data).encode_frames(frames).unwrap();
    data
}

fn webp(picture: &RgbaImage, turn: Option<u8>, profile: Option<&[u8]>) -> Vec<u8> {
    let mut data = vec![];
    let mut encoder = WebPEncoder::new_lossless(&mut data);
    if let Some(turn) = turn {
        // One field, the orientation.
        let exif = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0";
        let exif = [&exif[..], &[turn, 0, 0, 0, 0, 0, 0]].concat();
        encoder.set_exif_metadata(exif).unwrap();
    }
    if let Some(profile) = profile {
        encoder.set_icc_profile(profile.into()).unwrap();
    }
    picture.write_with_encoder(encoder).unwrap();
    data
}

/// The asset that a file becomes, whatever its name says.
fn asset(takes: &[ImageFormat], data: &[u8]) -> Result<Asset, String> {
    let folder = folder();
    fs::write(folder.path().join("docs/a.png"), data).unwrap();
    let (_, mut assets, warnings) = load_for(takes, folder.path(), "![a](a.png)")?;
    assert_eq!(warnings, [""; 0]);
    Ok(assets.remove("image1").unwrap())
}

fn pixels(asset: &Asset) -> RgbaImage {
    assert_eq!(asset.format, ImageFormat::Png);
    let reader = ImageReader::with_format(Cursor::new(&asset.data), image::ImageFormat::Png);
    reader.decode().unwrap().into_rgba8()
}

#[test]
fn gif_and_webp_become_png() {
    let (opaque, clear) = (picture(BLUE), picture(CLEAR));
    for (data, expected) in [
        (gif(std::slice::from_ref(&opaque)), &opaque),
        (gif(std::slice::from_ref(&clear)), &clear),
        // The first picture of those that move.
        (gif(&[opaque.clone(), clear.clone()]), &opaque),
        (webp(&opaque, None, None), &opaque),
        (webp(&clear, None, None), &clear),
    ] {
        let made = asset(&[], &data).unwrap();
        assert_eq!(&pixels(&made), expected);
        // The kind of colours that a PNG says it has: with transparency only if it needs that.
        assert_eq!(made.data[25], if *expected == opaque { 2 } else { 6 });
    }
    // As a camera was held.
    let turned = pixels(&asset(&[], &webp(&opaque, Some(6), None)).unwrap());
    assert_eq!(turned.dimensions(), (2, 4));
    assert_eq!([turned[(0, 0)], turned[(0, 3)]], [RED, BLUE]);
    let coloured = asset(&[], &webp(&opaque, None, Some(b"profile"))).unwrap();
    assert!(coloured.data.windows(4).any(|name| name == b"iCCP"));
}

/// `sizes` are those of the screen, then where the first picture is.
fn gif_with(sizes: [u16; 4]) -> Vec<u8> {
    let mut data = gif(&[picture(BLUE)]);
    let place = data
        .windows(9)
        .position(|at| at == [0x2c, 0, 0, 0, 0, 4, 0, 2, 0]);
    let place = place.unwrap() + 1;
    let bytes = sizes.map(u16::to_le_bytes).concat();
    data[6..10].copy_from_slice(&bytes[..4]);
    data[place..place + 4].copy_from_slice(&bytes[4..]);
    data
}

#[test]
fn a_gif_has_room_for_its_first_picture() {
    for (sizes, expected) in [
        ([0, 0, 0, 0], (4, 2)),
        ([1, 1, 0, 0], (4, 2)),
        ([9, 1, 3, 1], (9, 3)),
        ([1, 9, 3, 1], (7, 9)),
    ] {
        let found = pixels(&asset(&[], &gif_with(sizes)).unwrap());
        assert_eq!(found.dimensions(), expected, "{sizes:?}");
        let [_, _, left, top] = sizes.map(u32::from);
        let corners = [found[(left, top)], found[(left + 3, top + 1)]];
        assert_eq!(corners, [RED, BLUE], "{sizes:?}");
        let around = found.pixels().filter(|pixel| **pixel == CLEAR).count();
        assert_eq!(
            u32::try_from(around).unwrap(),
            expected.0 * expected.1 - 8,
            "{sizes:?}"
        );
    }
}

/// An animation of one picture, which says that nothing in it is clear.
fn animated_webp(canvas: [u8; 2], [left, top]: [u8; 2]) -> Vec<u8> {
    let chunk = |name: &[u8], data: &[u8]| {
        let size = u32::try_from(data.len()).unwrap().to_le_bytes();
        [name, &size, data].concat()
    };
    let still = webp(&picture(BLUE), None, None);
    // Places are halved, and sizes one less.
    let frame = [
        left / 2,
        0,
        0,
        top / 2,
        0,
        0,
        3,
        0,
        0,
        1,
        0,
        0,
        100,
        0,
        0,
        0,
    ];
    let [width, height] = canvas.map(|size| size - 1);
    let chunks = [
        b"WEBP".to_vec(),
        chunk(b"VP8X", &[0x02, 0, 0, 0, width, 0, 0, height, 0, 0]),
        chunk(b"ANIM", &[0; 6]),
        chunk(b"ANMF", &[&frame[..], &still[12..]].concat()),
    ];
    chunk(b"RIFF", &chunks.concat())
}

#[test]
fn what_no_picture_of_a_webp_covers_is_clear() {
    let found = pixels(&asset(&[], &animated_webp([8, 6], [2, 4])).unwrap());
    let expected = RgbaImage::from_fn(8, 6, |x, y| match (x, y) {
        (2..=3, 4..) => RED,
        (4..=5, 4..) => BLUE,
        _ => CLEAR,
    });
    assert_eq!(found, expected);
    let whole = pixels(&asset(&[], &animated_webp([4, 2], [0, 0])).unwrap());
    assert_eq!(whole, picture(BLUE));
}

#[test]
fn a_renderer_can_take_gif_and_webp_as_they_are() {
    let gif = gif(&[picture(BLUE), picture(CLEAR)]);
    let webp = webp(&picture(BLUE), None, None);
    let found = asset(&[ImageFormat::Gif], &gif).unwrap();
    assert_eq!((found.format, found.data), (ImageFormat::Gif, gif));
    let found = asset(&[ImageFormat::WebP], &webp).unwrap();
    assert_eq!((found.format, &found.data), (ImageFormat::WebP, &webp));
    let turned = self::webp(&picture(BLUE), Some(6), None);
    for (takes, data) in [(ImageFormat::Gif, webp), (ImageFormat::WebP, turned)] {
        assert_eq!(asset(&[takes], &data).unwrap().format, ImageFormat::Png);
    }
}

#[test]
fn damaged_and_huge_images_are_errors() {
    let (gif, webp) = (gif(&[picture(BLUE)]), webp(&picture(BLUE), None, None));
    let mut wide = gif.clone();
    wide[6..10].fill(0xff);
    let mut empty = gif_with([0; 4]);
    let size = empty.windows(4).position(|at| at == [4, 0, 2, 0]).unwrap();
    let mut narrow = empty.clone();
    narrow[size..size + 2].fill(0);
    empty[size..size + 4].fill(0);
    let half = |data: &[u8]| data[..data.len() / 2].to_vec();
    for (data, expected) in [
        (half(&gif), "damaged: "),
        (half(&webp), "damaged: "),
        (b"GIF89a".to_vec(), "damaged: "),
        (b"RIFF\x04\0\0\0WEBP".to_vec(), "damaged: "),
        (empty, "damaged: it has no pixels"),
        (narrow, "damaged: it has no pixels"),
        (wide, "too large, at 65535 by 65535 pixels"),
    ] {
        for takes in [&[][..], &[ImageFormat::Gif, ImageFormat::WebP]] {
            let error = asset(takes, &data).unwrap_err();
            let expected = format!("line 1: image a.png: {expected}");
            assert!(error.starts_with(&expected), "{error}");
        }
    }
}

const SVG: &str = "http://www.w3.org/2000/svg";

#[test]
fn an_svg_says_both_of_its_sides() {
    // Without a shape, only what draws it can tell how large it is.
    for (given, sized) in [
        ("width='9' height='5'", r#"width="9" height="5""#),
        (
            "width='1in' viewBox='0 0 4 1'",
            r#"viewBox="0 0 4 1" width="96" height="24""#,
        ),
        ("width='0' height='5'", r#"width="0" height="5""#),
        (
            "width='200' viewBox='0 0 400 80'",
            r#"viewBox="0 0 400 80" width="200" height="40""#,
        ),
        (
            "height=' 1CM ' viewBox='0,0,200,40'",
            r#"viewBox="0,0,200,40" width="188.9764" height="37.7953""#,
        ),
        ("width='10rem' height='2em'", r#"width="160" height="32""#),
        ("width='3pt' height='3pc'", r#"width="4" height="48""#),
        (
            "width='25.4mm' height='101.6q'",
            r#"width="96" height="96""#,
        ),
        ("width='3px' height='2ex'", r#"width="3" height="16""#),
        (
            "width='50%' height='4' viewBox='0-1e+1 2 1'",
            r#"viewBox="0-1e+1 2 1" width="8" height="4""#,
        ),
        (
            "width='50%' viewBox='0 0 .5 2'",
            r#"viewBox="0 0 .5 2" width="0.5" height="2""#,
        ),
        (
            "width='auto' height='-1' viewBox='0 0 3 2'",
            r#"viewBox="0 0 3 2" width="3" height="2""#,
        ),
        (
            "width='7' viewBox='0 0 0 2'",
            r#"width="7" viewBox="0 0 0 2""#,
        ),
        ("width='100%' x='&lt;é'", r#"width="100%" x="&lt;é""#),
    ] {
        let svg = format!("<svg xmlns='{SVG}' {given}><svg/></svg>");
        let found = asset(&[], svg.as_bytes()).unwrap();
        let expected = format!(r#"<svg xmlns="{SVG}" {sized}><svg/></svg>"#);
        assert_eq!(String::from_utf8(found.data).unwrap(), expected);
    }
}

/// Browsers and Typst draw no other.
#[test]
fn an_svg_says_that_it_is_one() {
    for (given, expected) in [
        (
            "<svg width='9' height='5'><a/></svg>",
            format!(r#"<svg xmlns="{SVG}" width="9" height="5"><a/></svg>"#),
        ),
        (
            "<s:svg xmlns:s='a' width='9' height='5'></s:svg>",
            r#"<s:svg xmlns:s="a" width="9" height="5"></s:svg>"#.into(),
        ),
        (
            "<svg width='9' height='5'><use xlink:href='#a'/></svg>",
            format!(
                r##"<svg xmlns="{SVG}" xmlns:xlink="http://www.w3.org/1999/xlink" width="9" height="5"><use xlink:href="#a"/></svg>"##
            ),
        ),
    ] {
        let found = asset(&[], given.as_bytes()).unwrap();
        assert_eq!(String::from_utf8(found.data).unwrap(), expected);
    }
}
