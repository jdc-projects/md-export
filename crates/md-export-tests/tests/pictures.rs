//! Large pictures become smaller in what md-export makes, and nobody can see it.

use std::{error::Error, fs, io::Cursor, io::Read, path::Path};

use base64::{Engine, prelude::BASE64_STANDARD};
use image::{
    DynamicImage, GenericImageView, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Rgb,
    RgbImage, Rgba, RgbaImage,
    codecs::{jpeg::JpegEncoder, png::PngEncoder},
};
use md_export_tests::{Image, described, run};
use tempfile::TempDir;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// A photo is turned a quarter to the right.
const TURNED: &[u8] = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
/// This one stands on its head.
const OVER: &[u8] = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x03\0\0\0\0\0\0\0";
/// And this one is not.
const UPRIGHT: &[u8] = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x01\0\0\0\0\0\0\0";
const PROFILE: &[u8] = b"what a colour profile says";

/// Red to the left and blue at the bottom, with some grain.
fn photo(width: u32, height: u32) -> RgbImage {
    let mut seed = 1_u32;
    RgbImage::from_fn(width, height, |x, y| {
        let mut part = |of: u32, all: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let grain = seed >> 28;
            u8::try_from(of * 200 / all + grain).unwrap_or(u8::MAX)
        };
        Rgb([part(width - x, width), part(0, 1), part(y, height)])
    })
}

/// Like what a program shows: few colours, and edges that are nearly sharp.
fn screen() -> RgbImage {
    let ink = |x: u32, y: u32| ((x / 7) * (y / 11) % 31).is_multiple_of(3);
    RgbImage::from_fn(3000, 1000, |x, y| {
        let around = [
            (x, y),
            (x + 1, y),
            (x, y + 1),
            (x + 1, y + 1),
            (x + 2, y),
            (x, y + 2),
        ];
        let dark = around.into_iter().filter(|(x, y)| ink(*x, *y)).count();
        Rgb([u8::try_from(240 - dark * 37).unwrap_or_default(); 3])
    })
}

fn png(image: &DynamicImage) -> Result<Vec<u8>> {
    let mut file = Cursor::new(vec![]);
    image.write_to(&mut file, ImageFormat::Png)?;
    Ok(file.into_inner())
}

/// The PNG with one more part, after its size.
fn with_chunk(file: &[u8], name: [u8; 4], numbers: &[u32]) -> Vec<u8> {
    with_chunk_at(file, 33, name, numbers)
}

fn with_chunk_at(file: &[u8], at: usize, name: [u8; 4], numbers: &[u32]) -> Vec<u8> {
    let mut body = name.to_vec();
    body.extend(numbers.iter().flat_map(|number| number.to_be_bytes()));
    let mut sum = flate2::Crc::new();
    sum.update(&body);
    let length = u32::try_from(body.len() - name.len()).unwrap_or_default();
    let parts = [
        &file[..at],
        &length.to_be_bytes(),
        &body,
        &sum.sum().to_be_bytes(),
        &file[at..],
    ];
    parts.concat()
}

fn with<E: ImageEncoder>(mut encoder: E, image: &RgbImage, exif: &[u8]) -> Result {
    encoder.set_icc_profile(PROFILE.into())?;
    if !exif.is_empty() {
        encoder.set_exif_metadata(exif.into())?;
    }
    image.write_with_encoder(encoder)?;
    Ok(())
}

fn start(page: &str, files: &[(&str, Vec<u8>)]) -> Result<TempDir> {
    let folder = tempfile::tempdir()?;
    fs::write(folder.path().join("page.md"), page)?;
    for (name, file) in files {
        fs::write(folder.path().join(name), file)?;
    }
    for resolution in ["original", "300", "100", "50"] {
        let config = format!("{{ version: 1, picture_resolution: {resolution} }}");
        fs::write(folder.path().join(format!("{resolution}.yaml")), config)?;
    }
    Ok(folder)
}

fn convert(folder: &Path, to: &str, resolution: &str) -> Result<Vec<u8>> {
    let config = format!("{resolution}.yaml");
    let output = run(
        folder,
        &[
            "convert", "page.md", "-o", to, "--config", &config, "--strict",
        ],
    )?;
    if !output.status.success() {
        return Err(described(&output).into());
    }
    Ok(fs::read(folder.join(to))?)
}

/// The files of the pictures in a page of HTML, in order.
fn pictures(html: &[u8]) -> Result<Vec<Vec<u8>>> {
    let html = str::from_utf8(html)?;
    let parts = html.split("src=\"data:image/").skip(1);
    let files = parts.map(|part| {
        let data = part.split_once("base64,").ok_or("no base64")?.1;
        let data = data.split_once('"').ok_or("no end")?.0;
        Ok(BASE64_STANDARD.decode(data)?)
    });
    files.collect()
}

fn in_html(page: &str, files: &[(&str, Vec<u8>)], resolution: &str) -> Result<Vec<Vec<u8>>> {
    let folder = start(page, files)?;
    pictures(&convert(folder.path(), "page.html", resolution)?)
}

fn widths(files: &[Vec<u8>]) -> Result<Vec<u32>> {
    let widths = files
        .iter()
        .map(|file| Ok(image::load_from_memory(file)?.width()));
    widths.collect()
}

/// Whether they are as wide, or up to 3% more, which can fit their shape better.
fn assert_about(files: &[Vec<u8>], expected: &[u32], what: &str) -> Result {
    let widths = widths(files)?;
    let mut both = widths.iter().zip(expected);
    let is_right = both.all(|(width, least)| (*least..=least + least / 32).contains(width));
    assert!(
        is_right && widths.len() == expected.len(),
        "{what}: {widths:?}, not {expected:?}"
    );
    Ok(())
}

#[test]
fn a_photo_is_smaller_and_looks_the_same() -> Result {
    let mut file = vec![];
    with(
        JpegEncoder::new_with_quality(&mut file, 95),
        &photo(3000, 2400),
        TURNED,
    )?;
    let made = in_html("![a](a.jpg)", &[("a.jpg", file.clone())], "300")?;
    assert!(made[0].len() < file.len() / 2, "{}", made[0].len());
    let mut decoder = ImageReader::new(Cursor::new(&made[0]))
        .with_guessed_format()?
        .into_decoder()?;
    assert_eq!(decoder.icc_profile()?.as_deref(), Some(PROFILE));
    assert_eq!(
        decoder.orientation()?,
        image::metadata::Orientation::NoTransforms
    );
    let image = DynamicImage::from_decoder(decoder)?.into_rgb8();
    // It was 2,400 pixels wide once turned, and its left was at the top.
    assert_eq!(image.dimensions(), (2000, 2500));
    let (top, bottom) = (image.get_pixel(1990, 10), image.get_pixel(10, 2490));
    assert!(top[0] > 180 && top[2] < 40, "{top:?}");
    assert!(bottom[0] < 40 && bottom[2] > 180, "{bottom:?}");
    Ok(())
}

#[test]
fn a_png_stays_one_unless_it_is_a_photo() -> Result {
    let clear = RgbaImage::from_fn(2800, 900, |x, _| {
        Rgba([200, 0, 0, if x < 1400 { 0 } else { 255 }])
    });
    let mut coloured = vec![];
    with(PngEncoder::new(&mut coloured), &screen(), &[])?;
    let files = [
        ("photo.png", png(&photo(2600, 1300).into())?),
        ("screen.png", coloured),
        ("clear.png", png(&clear.into())?),
    ];
    let page = "![a](photo.png) ![b](screen.png) ![c](clear.png)";
    let made = in_html(page, &files, "300")?;
    let formats: std::result::Result<Vec<_>, _> =
        made.iter().map(|file| image::guess_format(file)).collect();
    assert_eq!(
        formats?,
        [ImageFormat::Jpeg, ImageFormat::Png, ImageFormat::Png]
    );
    assert_about(&made, &[2000; 3], page)?;
    let mut screen = image::codecs::png::PngDecoder::new(Cursor::new(&made[1]))?;
    assert_eq!(screen.icc_profile()?.as_deref(), Some(PROFILE));
    let clear = image::load_from_memory(&made[2])?;
    assert_eq!(clear.get_pixel(10, 10)[3], 0);
    assert_eq!(clear.get_pixel(1990, 10), Rgba([200, 0, 0, 255]));
    // No dark line where what cannot be seen meets the rest.
    let edge = (990..1010).map(|x| clear.get_pixel(x, 10));
    assert!(
        edge.into_iter()
            .all(|pixel| pixel[3] < 30 || pixel[0] > 180)
    );
    Ok(())
}

#[test]
fn it_has_the_pixels_that_its_widest_place_needs() -> Result {
    let file = png(&photo(3000, 1000).into())?;
    let small = "<img src=\"a.png\" alt=\"a\" width=\"96\">";
    let half = "<img src=\"a.png\" alt=\"a\" width=\"50%\">";
    let low = "<img src=\"a.png\" alt=\"a\" height=\"64\">";
    for (page, expected) in [
        (small.to_owned(), vec![300]),
        (half.to_owned(), vec![1000]),
        (low.to_owned(), vec![600]),
        (format!("{small}\n\n{half}\n\n{low}"), vec![1000; 3]),
        (format!("{small}\n\n![a](a.png)"), vec![2000; 2]),
        (format!("<!-- landscape -->\n\n{half}"), vec![1500]),
    ] {
        let made = in_html(&page, &[("a.png", file.clone())], "300")?;
        assert_about(&made, &expected, &page)?;
    }
    let made = in_html("![a](a.png)", &[("a.png", file)], "100")?;
    assert_about(&made, &[667], "100")?;
    // Narrower than the text, so its own width counts.
    let narrow = png(&photo(480, 160).into())?;
    let made = in_html("![a](a.png)", &[("a.png", narrow)], "50")?;
    assert_about(&made, &[250], "50")?;
    let mut file = vec![];
    let image = photo(3000, 1000);
    with(JpegEncoder::new_with_quality(&mut file, 95), &image, OVER)?;
    let made = in_html("![a](a.jpg)", &[("a.jpg", file)], "300")?;
    assert_about(&made, &[2000], "on its head")
}

/// Noise, of which a JPEG is smaller than a PNG, but not by half.
#[test]
fn a_png_stays_one_if_a_jpeg_is_little_smaller() -> Result {
    let mut seed = 1_u32;
    let noise = RgbImage::from_fn(2700, 900, |_, _| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let [red, green, blue, _] = seed.to_be_bytes();
        Rgb([red, green, blue])
    });
    let made = in_html("![a](a.png)", &[("a.png", png(&noise.into())?)], "300")?;
    assert_about(&made, &[2000], "noise")?;
    assert_eq!(image::guess_format(&made[0])?, ImageFormat::Png);
    Ok(())
}

/// Each takes half of the memory that all may have at the same time.
#[test]
fn many_large_pictures_wait_for_each_other() -> Result {
    let large = png(&RgbaImage::new(10_000, 4_900).into())?;
    let files = ["a.png", "b.png", "c.png"].map(|name| (name, large.clone()));
    let page = "<img src=\"a.png\" alt=\"a\" width=\"96\"> <img src=\"b.png\" alt=\"b\" width=\"192\"> \
        <img src=\"c.png\" alt=\"c\" width=\"288\">";
    assert_about(&in_html(page, &files, "300")?, &[300, 600, 900], page)?;
    // One that says that it needs more than all memory there is, which nobody waits for.
    let mut largest = png(&image::ImageBuffer::<Rgba<u16>, _>::new(1, 1).into())?;
    largest[16..20].copy_from_slice(&12_000_u32.to_be_bytes());
    largest[20..24].copy_from_slice(&4_500_u32.to_be_bytes());
    let mut sum = flate2::Crc::new();
    sum.update(&largest[12..29]);
    largest[29..33].copy_from_slice(&sum.sum().to_be_bytes());
    let made = in_html("![a](a.png)", &[("a.png", largest.clone())], "300")?;
    assert!(made == [largest], "it is another file");
    let larger = png(&image::GrayImage::new(10_001, 10_000).into())?;
    let made = in_html("![a](a.png)", &[("a.png", larger.clone())], "300")?;
    assert!(made == [larger], "it is another file");
    Ok(())
}

#[test]
fn a_file_stays_as_it_is_if_asked_or_better() -> Result {
    let large = png(&screen().into())?;
    let made = in_html("![a](a.png)", &[("a.png", large.clone())], "original")?;
    assert!(made == [large.clone()], "it is another file");
    let small = png(&photo(300, 200).into())?;
    let made = in_html("![a](a.png)", &[("a.png", small.clone())], "300")?;
    assert!(made == [small], "it is another file");
    // One that moves, one with colours of its own, and one for a printer.
    let moving = with_chunk(&large, *b"acTL", &[1, 0]);
    let mut coloured = vec![];
    with(PngEncoder::new(&mut coloured), &screen(), &[])?;
    // After its profile, as some programs write it.
    let end = coloured
        .windows(4)
        .position(|name| name == b"IDAT")
        .ok_or("no pixels")?
        - 4;
    let moving_too = with_chunk_at(&coloured, end, *b"acTL", &[1, 0]);
    let wide = [
        31_270, 32_900, 64_000, 33_000, 21_000, 71_000, 15_000, 6_000,
    ];
    let unusual = with_chunk(&large, *b"cHRM", &wide);
    let printed = include_bytes!("pictures/for-print.jpg").to_vec();
    for file in [moving, moving_too, unusual, printed] {
        let made = in_html("![a](a.png)", &[("a.png", file.clone())], "300")?;
        assert!(made == [file], "it is another file");
    }
    // What every screen has, as some programs write it.
    let usual = [
        31_270, 32_900, 64_000, 33_000, 30_000, 60_000, 15_000, 6_000,
    ];
    let usual = with_chunk(&png(&photo(3000, 1000).into())?, *b"cHRM", &usual);
    let made = in_html("![a](a.png)", &[("a.png", usual)], "300")?;
    assert_about(&made, &[2000], "usual colours")?;
    // Some programs leave something after the end.
    let ended = [&png(&photo(3000, 1000).into())?[..], b"and more"].concat();
    let made = in_html("![a](a.png)", &[("a.png", ended)], "300")?;
    assert_about(&made, &[2000], "more after the end")?;
    Ok(())
}

/// The sizes of all pictures in a Word file, and the bytes of their files.
fn in_word(folder: &Path, resolution: &str) -> Result<(String, u64)> {
    let file = convert(folder, "page.docx", resolution)?;
    let mut archive = zip::ZipArchive::new(Cursor::new(file))?;
    let mut media = 0;
    for at in 0..archive.len() {
        let file = archive.by_index(at)?;
        if file.name()?.contains("media/") {
            media += file.size();
        }
    }
    let mut text = String::new();
    archive
        .by_name("word/document.xml")?
        .read_to_string(&mut text)?;
    let sizes = text
        .split("<wp:extent ")
        .skip(1)
        .filter_map(|part| part.split_once('>'));
    Ok((sizes.map(|(size, _)| size).collect(), media))
}

#[test]
fn everything_stays_where_it_was() -> Result {
    let page = "Before\n\n![a](a.png)\n\nBetween <img src=\"b.jpg\" alt=\"b\" width=\"200\"> them\n\n\
        | A | B |\n| - | - |\n| ![b](b.jpg) | some words |\n\n\
        <img src=\"c.jpg\" alt=\"c\" width=\"150\">\n\nAfter";
    let mut jpeg = vec![];
    with(
        JpegEncoder::new_with_quality(&mut jpeg, 95),
        &photo(3000, 2400),
        TURNED,
    )?;
    let mut other = vec![];
    with(
        JpegEncoder::new_with_quality(&mut other, 95),
        &photo(2400, 1600),
        &[],
    )?;
    let files = [
        ("a.png", png(&screen().into())?),
        ("b.jpg", jpeg),
        ("c.jpg", other),
    ];
    let folder = start(page, &files)?;
    let ((before, large), (after, small)) = (
        in_word(folder.path(), "original")?,
        in_word(folder.path(), "300")?,
    );
    assert_ne!(before, "");
    assert_eq!(before, after);
    assert!(small < large / 2, "{small} of {large}");
    let page = |resolution| -> Result<Image> {
        Image::read(&convert(folder.path(), "page.png", resolution)?)
    };
    let (before, after) = (page("original")?, page("300")?);
    assert_eq!((before.width, before.height), (after.width, after.height));
    let apart = before
        .data
        .iter()
        .zip(&after.data)
        .filter(|(a, b)| a.abs_diff(**b) > 60);
    let apart = apart.count();
    assert!(
        apart < before.data.len() / 500,
        "{apart} of {}",
        before.data.len()
    );
    Ok(())
}

#[test]
fn a_logo_is_as_small_as_its_place() -> Result {
    let folder = start("# A", &[("logo.png", png(&photo(3000, 1000).into())?)])?;
    let config = "{ version: 1, design: { logo: logo.png } }";
    fs::write(folder.path().join("300.yaml"), config)?;
    let made = widths(&pictures(&convert(folder.path(), "page.html", "300")?)?)?;
    assert!(made.len() == 1 && made[0] < 700, "{made:?}");
    Ok(())
}

#[test]
fn a_job_can_have_its_own() -> Result {
    let folder = start("![a](a.png)", &[("a.png", png(&photo(3000, 1000).into())?)])?;
    let config = "{ version: 1, picture_resolution: original, jobs: { \
        small: { files: [page.md], output: small, mode: files, format: html, picture_resolution: 100 }, \
        other: { files: [page.md], output: other, mode: files, format: html } } }";
    fs::write(folder.path().join("md-export.yaml"), config)?;
    for (job, width) in [("small", 667), ("other", 3000)] {
        let output = run(folder.path(), &["run", job])?;
        assert!(output.status.success(), "{}", described(&output));
        let made = pictures(&fs::read(folder.path().join(job).join("page.html"))?)?;
        assert_about(&made, &[width], job)?;
    }
    Ok(())
}

fn media(file: Vec<u8>) -> Result<Vec<Vec<u8>>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(file))?;
    let mut found = vec![];
    for at in 0..archive.len() {
        let mut file = archive.by_index(at)?;
        if file.name()?.starts_with("word/media/") {
            let mut data = vec![];
            file.read_to_end(&mut data)?;
            found.push(data);
        }
    }
    Ok(found)
}

#[test]
fn a_word_file_has_the_files_of_its_pictures() -> Result {
    let [first, second] = [photo(300, 200), photo(200, 300)];
    let mut turned = vec![];
    with(
        JpegEncoder::new_with_quality(&mut turned, 95),
        &second,
        TURNED,
    )?;
    let files = [
        ("a.png", png(&first.into())?),
        ("b.png", png(&second.into())?),
        ("c.jpg", turned),
        ("d.svg", b"<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'><rect width='9' height='9'/></svg>".into()),
    ];
    let page = "![a](a.png) ![b](b.png) ![a](a.png) ![c](c.jpg) ![d](d.svg)";
    let folder = start(page, &files)?;
    let file = convert(folder.path(), "page.docx", "original")?;
    let found = media(file)?;
    // Word does not turn a photo, and shows a PNG where it cannot draw the SVG.
    assert_eq!(found.len(), 5);
    assert!(
        found[..2] == [files[0].1.clone(), files[1].1.clone()],
        "they are other files"
    );
    let sizes = found[2..]
        .iter()
        .filter_map(|data| image::load_from_memory(data).ok());
    let sizes: Vec<_> = sizes.map(|image| image.dimensions()).collect();
    assert_eq!(sizes[0], (300, 200));
    assert_eq!(sizes.len(), 2);
    Ok(())
}

#[test]
fn a_photo_that_is_upright_stays_as_it_is_in_word() -> Result {
    let mut upright = vec![];
    with(
        JpegEncoder::new_with_quality(&mut upright, 95),
        &photo(300, 200),
        UPRIGHT,
    )?;
    let folder = start("![a](a.jpg)", &[("a.jpg", upright.clone())])?;
    let files = media(convert(folder.path(), "page.docx", "original")?)?;
    assert!(files == [upright], "it is another file");
    Ok(())
}

/// Word shows it where it cannot draw the SVG.
#[test]
fn a_drawing_in_a_header_has_twice_the_pixels_of_its_place() -> Result {
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'><rect width='9' height='9'/></svg>";
    let folder = start("Text", &[("logo.svg", svg.into())])?;
    let config = "{ version: 1, design: { logo: { file: logo.svg, height: 72pt }, header: { left: '{logo}' } } }";
    fs::write(folder.path().join("original.yaml"), config)?;
    let files = media(convert(folder.path(), "page.docx", "original")?)?;
    let sizes = files
        .iter()
        .filter_map(|file| image::load_from_memory(file).ok());
    let sizes: Vec<_> = sizes.map(|image| image.dimensions()).collect();
    assert_eq!(sizes, [(192, 192)]);
    Ok(())
}

#[test]
fn a_drawing_in_word_is_written_as_short_as_its_looks_allow() -> Result {
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'><g><path d='M0 0L1.23456789 9L9 0Z'/></g></svg>";
    let folder = start("![a](a.svg)", &[("a.svg", svg.into())])?;
    let files = media(convert(folder.path(), "page.docx", "original")?)?;
    let drawing = files.iter().find(|file| file.starts_with(b"<svg"));
    let drawing = str::from_utf8(drawing.ok_or("no drawing")?)?;
    assert!(drawing.contains("1.2346 "), "{drawing}");
    assert!(!drawing.contains("\n "), "{drawing}");
    Ok(())
}
