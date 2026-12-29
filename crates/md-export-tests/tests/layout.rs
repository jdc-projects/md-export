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
/// The least that there is between a letter and what is behind it, as WCAG counts it, but for rounding.
const CONTRAST: f64 = 4.45;
/// Some colours of highlighted code have less (#198).
const CONTRAST_OF_CODE: f64 = 4.05;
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
struct Letters(Vec<Letter>);

struct Letter {
    text: String,
    area: Rect,
    light: Option<f64>,
}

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
        self.0.iter().map(|letter| letter.text.as_str()).collect()
    }

    /// A later letter that shares its place with this one. The next one may reach below or above it, such as the u of Qu.
    fn on(&self, index: usize) -> Option<&Letter> {
        let area = self.0[index].area;
        self.0.iter().skip(index + 2).find(|other| {
            let shared = area.intersect(other.area).area();
            shared > SHARED * area.area().min(other.area.area())
        })
    }

    /// The text around a letter, to find it by.
    fn near(&self, index: usize) -> String {
        let letters = self.0.iter().skip(index.saturating_sub(12)).take(24);
        letters.map(|letter| letter.text.as_str()).collect()
    }
}

impl<'a> Device<'a> for Letters {
    fn draw_glyph(
        &mut self,
        glyph: &Glyph<'a>,
        transform: Affine,
        own: Affine,
        paint: &Paint<'a>,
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
            let light = match paint {
                Paint::Color(colour) => {
                    let [red, green, blue, _] = colour.to_rgba().to_rgba8();
                    Some(light([red, green, blue]))
                }
                Paint::Pattern(_) => None,
            };
            self.0.push(Letter { text, area, light });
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

/// The PDF of a document with a logo beside it. `config` has the design and the options.
fn convert(document: &str, config: &str) -> Result<Vec<u8>> {
    let program =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    let folder = tempfile::tempdir()?;
    for (name, text) in [
        ("page.md", document),
        ("logo.svg", LOGO),
        ("md-export.yaml", config),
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

/// What is wrong with the pages, of which `body` must start on the one counted from 0.
fn mistakes(pdf: &[u8], (body, first): (&str, usize), least: f64) -> Result<Vec<String>> {
    let pdf = Pdf::new(pdf.to_vec()).map_err(|error| format!("cannot draw: {error:?}"))?;
    let pages = pdf.pages();
    let letters: Vec<_> = pages.iter().map(Letters::of).collect();
    let mut found = vec![];
    let start = letters.iter().position(|page| page.text().contains(body));
    if start != Some(first) {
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
        for (index, Letter { text, area, light }) in letters.0.iter().enumerate() {
            let mut say = |what: String| {
                let near = letters.near(index);
                found.push(format!("page {}: {text:?} {what} in {near:?}", number + 1));
            };
            let is_there = whole.contains_rect(*area);
            if !is_there {
                say("is off the page".into());
            }
            let contrast = light
                .filter(|_| is_there)
                .map(|light| contrast(image.data_as_u8_slice(), width.into(), *area, light));
            if let Some(contrast) = contrast.filter(|contrast| *contrast < least) {
                say(format!("has a contrast of only {contrast:.2}"));
            }
            if let Some(other) = letters.on(index) {
                say(format!("is on {:?}", other.text));
            }
        }
    }
    Ok(found)
}

/// Between a letter's own `light` and the pixel there that differs most from it, which is behind it.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // It is on the page.
fn contrast(pixels: &[u8], width: usize, area: Rect, own: f64) -> f64 {
    // A thin letter fills all of its area.
    let area = area.inflate(1.0, 1.0);
    let rows = area.y0 as usize..=area.y1 as usize;
    let places =
        rows.flat_map(|y| (area.x0 as usize..=area.x1 as usize).map(move |x| y * width + x));
    let there = places.filter_map(|place| pixels.get(place * 4..)?.first_chunk());
    let contrasts = there.map(|pixel| {
        let behind = light(*pixel);
        (own.max(behind) + 0.05) / (own.min(behind) + 0.05)
    });
    contrasts.fold(1.0, f64::max)
}

fn light([red, green, blue]: [u8; 3]) -> f64 {
    0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

fn linear(part: u8) -> f64 {
    let part = f64::from(part) / 255.0;
    if part <= 0.04045 {
        part / 12.92
    } else {
        ((part + 0.055) / 1.055).powf(2.4)
    }
}

/// Runs a check for each at the same time, and fails if any finds something wrong.
fn check_all(all: &[&str], check: impl Fn(&str) -> Vec<String> + Sync) {
    let wrong: Vec<_> = thread::scope(|scope| {
        let check = &check;
        let checks: Vec<_> = all
            .iter()
            .map(|one| scope.spawn(move || check(one)))
            .collect();
        let checks = checks.into_iter();
        checks
            .flat_map(|check| check.join().expect("a check does not panic"))
            .collect()
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What is wrong with a document, after what it is.
fn check(what: &str, document: &str, config: &str, body: (&str, usize), least: f64) -> Vec<String> {
    let found = convert(document, config).and_then(|pdf| mistakes(&pdf, body, least));
    let found = found.unwrap_or_else(|error| vec![error.to_string()]);
    let found = found.into_iter().take(5);
    found.map(|mistake| format!("{what}: {mistake}")).collect()
}

#[test]
fn every_design_is_readable_on_every_paper() {
    let everything = include_str!("../cases/designs/everything.md");
    let (_, body) = everything
        .split_once("\n---\n")
        .expect("it has front matter");
    let document = [FRONT, body].concat();
    check_all(&DESIGNS, |design| {
        let kinds = PAPERS
            .iter()
            .flat_map(|paper| [(paper, false), (paper, true)]);
        let wrong = kinds.flat_map(|(paper, has_cover)| {
            let config = format!(
                "{{ version: 1, design: {{ extends: {design}, logo: logo.svg, cover: {has_cover} }},
                    plugins: {{ callouts: {{ enabled: true }}, pdf: {{ options: {{ paper: {paper} }} }} }} }}"
            );
            let cover = if has_cover { " with a cover" } else { "" };
            let start = ("paragraphafterthetitle", usize::from(has_cover));
            check(&format!("{design} on {paper}{cover}"), &document, &config, start, CONTRAST_OF_CODE)
        });
        wrong.collect()
    });
}

/// Also with colours that are hard to match others to.
#[test]
fn pictures_are_readable_in_the_colours_of_every_design() {
    let designs = [
        "modern",
        "bold",
        "formal",
        "compact",
        "swiss",
        "datasheet",
        "{ extends: modern, text: '#555555' }",
        "{ extends: modern, text: '#1d4ed8' }",
        "{ extends: modern, primary: '#000000' }",
        "{ extends: modern, primary: '#00b5e2' }",
        "{ extends: modern, primary: '#ffff00' }",
        "{ extends: modern, charts: ['#fde68a', '#bfdbfe'] }",
    ];
    let document = include_str!("../cases/designs/pictures.md");
    // Sankey diagrams keep Mermaid's own colours.
    let (before, rest) = document
        .split_once("```mermaid\nsankey")
        .expect("it has one");
    let (_, after) = rest.split_once("```\n").expect("it ends");
    let document = [before, after].concat();
    check_all(&designs, |design| {
        let config = format!(
            "{{ version: 1, design: {design}, plugins: {{ charts: {{ enabled: true }} }} }}"
        );
        check(
            design,
            &document,
            &config,
            ("Diagramsandcharts", 0),
            CONTRAST,
        )
    });
}
