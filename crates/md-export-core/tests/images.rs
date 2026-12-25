use std::{fs, path::Path};

use md_export_contract::{Asset, ImageFormat};
use md_export_core::{Assets, Directory, load_images, parse};
use tempfile::TempDir;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

/// A directory `docs` to convert from, beside a file it must not reach.
fn folder() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    let docs = folder.path().join("docs");
    fs::create_dir_all(docs.join("a b")).unwrap();
    fs::write(folder.path().join("outside.png"), PNG).unwrap();
    fs::write(docs.join("a b/in.png"), PNG).unwrap();
    fs::write(docs.join("in.gif"), b"GIF89a").unwrap();
    folder
}

fn load(folder: &Path, markdown: &str) -> Result<(String, Assets, Vec<String>), String> {
    let docs = folder.join("docs");
    let files = Directory::new(&docs, &docs).unwrap();
    let mut warnings = vec![];
    let mut document = parse(markdown, &[], &mut warnings).unwrap();
    let mut assets = Assets::new();
    load_images(&mut document.root, &files, &mut assets, &mut warnings)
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
        "in.gif",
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
        "<style>/* url(a) @import */rect{fill:url(\"#g\")}</style>",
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
