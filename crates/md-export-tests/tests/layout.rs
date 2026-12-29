//! What must be true of every page, whatever its design and paper: nothing is off the page, on top of something else or too
//! pale to read. The approved pages show how a few look; this looks for mistakes in all the others.

use std::{env, error::Error, fs, process::Command, thread};

use hayro::{
    RenderCache, RenderSettings,
    hayro_interpret::{
        BlendMode, ClipPath, Context, Device, GlyphDrawMode, Image, InterpreterCache,
        InterpreterSettings, Paint, PathDrawMode, SoftMask, TransformExt, font::Glyph,
        hayro_cmap::BfString, interpret_page,
    },
    hayro_syntax::{Pdf, page::Page},
    render,
    vello_cpu::{
        color::palette::css::WHITE,
        kurbo::{Affine, BezPath, Rect, Shape},
    },
};
use md_export_tests::described;

type Result<T = ()> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

const DESIGNS: [&str; 7] = [
    "plain",
    "modern",
    "bold",
    "formal",
    "compact",
    "swiss",
    "datasheet",
];
const PAPERS: [&str; 4] = ["a4", "a5", "a6", "presentation-16-9"];
/// Pixels to a point.
const SCALE: f32 = 3.0;
/// Between a letter and what is behind it, as WCAG counts it. Large text needs this much.
const CONTRAST: f64 = 3.0;
/// How much of a letter may be on another, as some slant.
const SHARED: f64 = 0.1;

const FRONT: &str = "---
title: Quarterly review of the harbour ferries and of the new terminal building
author: [Ann Longname-Smith, Bob Longername, Carla Longestname, Dmitri Other]
date: 2026-03-04
---
";
const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="40"><rect width="120" height="40" fill="#c8102e"/></svg>"##;

/// Finds where each letter is, in pixels.
#[derive(Default)]
struct Letters(Vec<(String, Rect)>);

impl Letters {
    fn of(page: &Page<'_>) -> Self {
        let (width, height) = page.render_dimensions();
        let area = Rect::new(0.0, 0.0, width.into(), height.into()).scale_from_origin(SCALE.into());
        let at = Affine::scale(SCALE.into()) * page.initial_transform(true).to_kurbo();
        let cache = InterpreterCache::new();
        let settings = InterpreterSettings::default();
        let mut context = Context::new(at, area, &cache, page.xref(), settings);
        let mut letters = Self::default();
        interpret_page(page, &mut context, &mut letters);
        letters
    }

    fn text(&self) -> String {
        self.0.iter().map(|(text, _)| text.as_str()).collect()
    }

    /// The text around a letter, to find it by.
    fn near(&self, index: usize) -> String {
        let letters = self.0.iter().skip(index.saturating_sub(12)).take(24);
        letters.map(|(text, _)| text.as_str()).collect()
    }
}

impl<'a> Device<'a> for Letters {
    fn draw_glyph(
        &mut self,
        glyph: &Glyph<'a>,
        transform: Affine,
        own: Affine,
        _: &Paint<'a>,
        _: &GlyphDrawMode,
    ) {
        // Emoji are pictures.
        let Glyph::Outline(outline) = glyph else {
            return;
        };
        let area = (transform * own * outline.outline()).bounding_box();
        if area.area() > 0.0 {
            let text = match glyph.as_unicode() {
                Some(BfString::Char(letter)) => letter.into(),
                Some(BfString::String(letters)) => letters,
                None => String::new(),
            };
            self.0.push((text, area));
        }
    }

    fn set_soft_mask(&mut self, _: Option<SoftMask<'a>>) {}
    fn set_blend_mode(&mut self, _: BlendMode) {}
    fn draw_path(&mut self, _: &BezPath, _: Affine, _: &Paint<'a>, _: &PathDrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {}
    fn draw_image(&mut self, _: Image<'a, '_>, _: Affine) {}
    fn pop_clip_path(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

fn convert(design: &str, paper: &str, has_cover: bool) -> Result<Vec<u8>> {
    let program =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    let folder = tempfile::tempdir()?;
    let everything = include_str!("../cases/designs/everything.md");
    let (_, body) = everything
        .split_once("\n---\n")
        .ok_or("the page has no front matter")?;
    let config = format!(
        "{{ version: 1, design: {{ extends: {design}, logo: logo.svg, cover: {has_cover} }},
            plugins: {{ callouts: {{ enabled: true }}, pdf: {{ options: {{ paper: {paper} }} }} }} }}"
    );
    for (name, text) in [
        ("page.md", [FRONT, body].concat().as_str()),
        ("logo.svg", LOGO),
        ("md-export.yaml", &config),
    ] {
        fs::write(folder.path().join(name), text)?;
    }
    let output = Command::new(program)
        .args(["convert", "page.md", "--config", "md-export.yaml"])
        .current_dir(folder.path())
        .env("XDG_CONFIG_HOME", folder.path())
        .env("APPDATA", folder.path())
        .output()?;
    if !output.status.success() || !output.stderr.is_empty() {
        return Err(described(&output).into());
    }
    Ok(fs::read(folder.path().join("page.pdf"))?)
}

/// What is wrong with the pages.
fn mistakes(pdf: &[u8], has_cover: bool) -> Result<Vec<String>> {
    let pdf = Pdf::new(pdf.to_vec()).map_err(|error| format!("cannot draw: {error:?}"))?;
    let pages = pdf.pages();
    let letters: Vec<_> = pages.iter().map(Letters::of).collect();
    let mut found = vec![];
    let body = "paragraphafterthetitle";
    let start = letters.iter().position(|page| page.text().contains(body));
    if start != Some(usize::from(has_cover)) {
        found.push(format!("the text starts on page {start:?}, counted from 0"));
    }
    let settings = RenderSettings {
        x_scale: SCALE,
        y_scale: SCALE,
        bg_color: WHITE,
        ..RenderSettings::default()
    };
    let cache = RenderCache::new();
    for (number, (page, letters)) in pages.iter().zip(&letters).enumerate() {
        let image = render(page, &cache, &InterpreterSettings::default(), &settings);
        let (width, height) = (image.width(), image.height());
        let whole = Rect::new(0.0, 0.0, width.into(), height.into());
        for (index, (text, area)) in letters.0.iter().enumerate() {
            let mut say = |what: &str| {
                let near = letters.near(index);
                found.push(format!("page {}: {what} in {near:?}", number + 1));
            };
            if !whole.contains_rect(*area) {
                say(&format!("{text:?} is off the page"));
            } else if text.chars().all(char::is_alphanumeric) // others can be thinner than a pixel
                && contrast(image.data_as_u8_slice(), width.into(), *area) < CONTRAST
            {
                say(&format!("{text:?} is too pale"));
            }
            // The next one may reach below or above it, such as the u of Qu.
            let others = letters.0.iter().skip(index + 2);
            let mut on = others.filter(|(_, other)| {
                let shared = area.intersect(*other).area();
                shared > SHARED * area.area().min(other.area())
            });
            if let Some((other, _)) = on.next() {
                say(&format!("{text:?} is on {other:?}"));
            }
        }
    }
    Ok(found)
}

/// Between the lightest and the darkest pixel there, and right beside it, as a thin letter fills all of its area.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // It is on the page.
fn contrast(pixels: &[u8], width: usize, area: Rect) -> f64 {
    let (mut darkest, mut lightest) = (1.0_f64, 0.0_f64);
    let area = area.inflate(1.0, 1.0);
    for y in area.y0 as usize..=area.y1 as usize {
        for x in area.x0 as usize..=area.x1 as usize {
            let pixel = pixels.get((y * width + x) * 4..);
            let Some([red, green, blue, _]) = pixel.and_then(<[u8]>::first_chunk) else {
                continue;
            };
            let light = 0.2126 * linear(*red) + 0.7152 * linear(*green) + 0.0722 * linear(*blue);
            darkest = darkest.min(light);
            lightest = lightest.max(light);
        }
    }
    (lightest + 0.05) / (darkest + 0.05)
}

fn linear(part: u8) -> f64 {
    let part = f64::from(part) / 255.0;
    if part <= 0.04045 {
        part / 12.92
    } else {
        ((part + 0.055) / 1.055).powf(2.4)
    }
}

/// In one design, on every paper.
fn check(design: &str) -> Vec<String> {
    let mut wrong = vec![];
    for paper in PAPERS {
        for has_cover in [false, true] {
            let found = convert(design, paper, has_cover);
            let found = found.and_then(|pdf| mistakes(&pdf, has_cover));
            let found = found.unwrap_or_else(|error| vec![error.to_string()]);
            let cover = if has_cover { " with a cover" } else { "" };
            let found = found.into_iter().take(5);
            wrong.extend(found.map(|what| format!("{design} on {paper}{cover}: {what}")));
        }
    }
    wrong
}

#[test]
fn every_design_is_readable_on_every_paper() {
    let wrong = thread::scope(|scope| {
        let checks = DESIGNS.map(|design| scope.spawn(move || check(design)));
        let checks = checks.map(|check| check.join().expect("a check does not panic"));
        checks.concat()
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
