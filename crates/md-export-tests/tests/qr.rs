//! Reads the QR codes that each format shows, as a phone would.

use std::{error::Error, fs, io::Read, path::Path};

use base64::{Engine, prelude::BASE64_STANDARD};
use md_export_tests::{DESIGNS, Image, described, run};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const TEXTS: [&str; 5] = [
    "https://md-export.jdc-projects.dev/plugins/qr/?a=b&c=d#e",
    "WIFI:S:Café am Fluß;T:WPA;P:päss;;",
    "東京 🎉 مرحبا",
    "0123456789",
    "https://example.com/é?a=東京",
];

fn convert(folder: &Path, page: &str, to: &str, design: &str) -> Result<Vec<u8>> {
    let args = ["convert", page, "-o", to, "--design", design, "--strict"];
    let output = run(folder, &args)?;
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
    let mut page = vec![];
    for (index, picture) in pictures.enumerate() {
        let (data, _) = picture.split_once('"').ok_or("no end")?;
        let name = format!("{index}.svg");
        fs::write(folder.join(&name), BASE64_STANDARD.decode(data)?)?;
        page.push(format!("![A code]({name})"));
    }
    fs::write(folder.join("pictures.md"), page.join("\n\n"))?;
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
    expected[4] = "https://example.com/%C3%A9?a=%E6%9D%B1%E4%BA%AC".into(); // as some readers guess letters wrong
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
    assert_eq!(codes(&Image::read(&png)?)?, [longest.as_str()]);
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

/// Readers need dark squares, so a colour that is too light becomes black.
#[test]
fn a_code_has_the_colour_of_the_design_if_it_is_dark_enough() -> Result {
    let folder = start(&page(&["a"], "30mm"))?;
    let folder = folder.path();
    // Each pair is as light as it may be, by the formula of WCAG, and a little lighter.
    let limits = [
        ("#767676", "#777777"),
        ("#ee0000", "#ef0000"),
        ("#008a00", "#008b00"),
        ("#6161ff", "#6262ff"),
        ("#bf00ff", "#c000ff"),
        ("#807900", "#807a00"),
    ];
    for (dark, light) in limits {
        for (primary, expected) in [(dark, dark), (light, "#000000")] {
            let design = format!("{{ extends: modern, primary: '{primary}' }}");
            let config = format!(
                "{{ version: 1, design: {design}, plugins: {{ qr: {{ enabled: true }} }} }}"
            );
            fs::write(folder.join("md-export.yaml"), config)?;
            let output = run(
                folder,
                &["convert", "page.md", "-o", "page.html", "--strict"],
            )?;
            assert!(output.status.success(), "{}", described(&output));
            let html = fs::read_to_string(folder.join("page.html"))?;
            let (_, picture) = html
                .split_once("data:image/svg+xml;base64,")
                .ok_or("no code")?;
            let (data, _) = picture.split_once('"').ok_or("no end")?;
            let svg = String::from_utf8(BASE64_STANDARD.decode(data)?)?;
            let fill = format!(r#"<path fill="{expected}" shape-rendering"#);
            assert!(svg.contains(&fill), "{primary}: {svg}");
        }
    }
    Ok(())
}
