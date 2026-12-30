//! Reads the QR codes that each format shows, as a phone would.

use std::{env, error::Error, fs, io::Read, path::Path, process::Command};

use base64::{Engine, prelude::BASE64_STANDARD};
use md_export_tests::{Image, described};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const DESIGNS: [&str; 7] = [
    "plain",
    "modern",
    "bold",
    "formal",
    "compact",
    "swiss",
    "datasheet",
];
const TEXTS: [&str; 4] = [
    "https://md-export.jdc-projects.dev/plugins/qr/?a=b&c=d#e",
    "WIFI:S:Café am Fluß;T:WPA;P:päss;;",
    "東京 🎉 مرحبا",
    "0123456789",
];

fn convert(folder: &Path, page: &str, to: &str, design: &str) -> Result<Vec<u8>> {
    let program =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    let output = Command::new(program)
        .args(["convert", page, "-o", to, "--design", design, "--strict"])
        .current_dir(folder)
        .env("XDG_CONFIG_HOME", folder)
        .env("APPDATA", folder)
        .env_remove("MD_EXPORT_CONFIG")
        .output()?;
    if !output.status.success() {
        return Err(described(&output).into());
    }
    Ok(fs::read(folder.join(to))?)
}

/// The texts of all codes in a picture, in order.
fn codes(image: &Image) -> Result<Vec<String>> {
    let (width, height) = (
        usize::try_from(image.width)?,
        usize::try_from(image.height)?,
    );
    let mut image = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
        let at = (y * width + x) * 4;
        let sum: u16 = image.data[at..at + 3].iter().copied().map(u16::from).sum();
        u8::try_from(sum / 3).unwrap_or(u8::MAX)
    });
    let texts = image
        .detect_grids()
        .into_iter()
        .map(|grid| Ok(grid.decode()?.1));
    let mut texts = texts.collect::<Result<Vec<_>>>()?;
    texts.sort();
    Ok(texts)
}

fn page(texts: &[&str], size: &str) -> String {
    let blocks = texts.iter().map(|text| {
        let text = serde_json::Value::from(*text);
        format!("```qr\ntext: {text}\nsize: {size}\n```\n")
    });
    blocks.collect::<Vec<_>>().join("\n")
}

fn start(page: &str) -> Result<tempfile::TempDir> {
    let folder = tempfile::tempdir()?;
    let config = "{ version: 1, plugins: { qr: { enabled: true } } }";
    fs::write(folder.path().join("md-export.yaml"), config)?;
    fs::write(folder.path().join("page.md"), page)?;
    Ok(folder)
}

/// The pictures in a page, drawn beside each other.
fn of_html(folder: &Path, html: &str) -> Result<Image> {
    let pictures = html.split("data:image/svg+xml;base64,").skip(1);
    let mut page = String::new();
    for (index, picture) in pictures.enumerate() {
        let (data, _) = picture.split_once('"').ok_or("no end")?;
        let name = format!("{index}.svg");
        fs::write(folder.join(&name), BASE64_STANDARD.decode(data)?)?;
        page += &format!("![A code]({name})\n\n");
    }
    fs::write(folder.join("pictures.md"), page)?;
    Image::read(&convert(folder, "pictures.md", "pictures.png", "plain")?)
}

/// What programs show that do not know SVG.
fn of_word(word: &[u8]) -> Result<Vec<String>> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(word))?;
    let mut found = vec![];
    for index in 0..zip.len() {
        let mut data = vec![];
        zip.by_index(index)?.read_to_end(&mut data)?;
        if data.starts_with(b"\x89PNG") {
            found.extend(codes(&Image::read(&data)?)?);
        }
    }
    found.sort();
    Ok(found)
}

#[test]
fn every_format_shows_codes_that_can_be_read() -> Result {
    let folder = start(&page(&TEXTS, "60mm"))?;
    let folder = folder.path();
    let mut expected = TEXTS.map(String::from);
    expected.sort();
    for design in DESIGNS {
        let png = Image::read(&convert(folder, "page.md", "page.png", design)?)?;
        assert_eq!(codes(&png)?, expected, "PNG, {design}");
        let pdf = Image::of_pages(&convert(folder, "page.md", "page.pdf", design)?)?;
        assert_eq!(codes(&pdf)?, expected, "PDF, {design}");
        let html = String::from_utf8(convert(folder, "page.md", "page.html", design)?)?;
        assert_eq!(codes(&of_html(folder, &html)?)?, expected, "HTML, {design}");
        let word = convert(folder, "page.md", "page.docx", design)?;
        assert_eq!(of_word(&word)?, expected, "Word, {design}");
    }
    Ok(())
}

#[test]
fn the_longest_text_fits_and_one_more_does_not() -> Result {
    let longest = "é".repeat(1165) + "x"; // of two bytes each
    let folder = start(&page(&[&longest], "100mm"))?;
    let png = convert(folder.path(), "page.md", "page.png", "plain")?;
    assert_eq!(codes(&Image::read(&png)?)?, [longest.clone()]);
    fs::write(
        folder.path().join("page.md"),
        page(&[&(longest + "x")], "100mm"),
    )?;
    let error = convert(folder.path(), "page.md", "page.png", "plain");
    let error = error.expect_err("too long").to_string();
    let expected =
        "qr: text is too long: it has 2332 bytes, and 2331 fit with the correction medium";
    assert!(error.contains(expected), "{error}");
    Ok(())
}
