//! What must be true of every page: no letter is off it, on another, under something or too pale to read.

use std::error::Error;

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
/// Pixels to a point.
const SCALE: f32 = 3.0;
/// The least that there is between a letter and what is behind it, as WCAG counts it, but for rounding.
const CONTRAST: f64 = 4.45;
/// How much paler a letter may be than its colour, as it is thin.
const PALER: f64 = 0.4;
/// How much of a letter may be on another, as some slant.
const SHARED: f64 = 0.1;

/// The pages of a PDF.
pub struct Pages {
    /// The letters of each, without spaces.
    pub texts: Vec<String>,
    /// What is wrong with them.
    pub wrong: Vec<String>,
}

impl crate::Image {
    /// All pages of a PDF, one below the other, with a pixel to a point.
    ///
    /// # Errors
    ///
    /// If it is none.
    pub fn of_pages(pdf: &[u8]) -> Result<Self, Box<dyn Error>> {
        let pdf = Pdf::new(pdf.to_vec()).map_err(|error| format!("cannot draw: {error:?}"))?;
        let settings = RenderSettings {
            bg_color: WHITE,
            ..RenderSettings::default()
        };
        let cache = RenderCache::new();
        let mut all = Self {
            width: 0,
            height: 0,
            data: vec![],
        };
        for page in pdf.pages().iter() {
            let page = render(page, &cache, &InterpreterSettings::default(), &settings);
            if all.width != 0 && all.width != page.width().into() {
                return Err("the pages are not equally wide".into());
            }
            all.width = page.width().into();
            all.height += u32::from(page.height());
            all.data.extend_from_slice(page.data_as_u8_slice());
        }
        Ok(all)
    }
}

impl Pages {
    /// Looks at each page of a PDF.
    ///
    /// # Errors
    ///
    /// If it is none.
    pub fn read(pdf: &[u8]) -> Result<Self, Box<dyn Error>> {
        let pdf = Pdf::new(pdf.to_vec()).map_err(|error| format!("cannot draw: {error:?}"))?;
        let pages = pdf.pages();
        let letters: Vec<_> = pages.iter().map(Letters::of).collect();
        let mut found = vec![];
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
            let mistakes = letters.mistakes(image.data_as_u8_slice(), width.into(), whole);
            found.extend(
                mistakes
                    .into_iter()
                    .map(|what| format!("page {}: {what}", number + 1)),
            );
        }
        Ok(Self {
            texts: letters.iter().map(Letters::text).collect(),
            wrong: found,
        })
    }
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

/// Whether nothing in a letter's place looks like it, as something else is on it.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // It is on the page.
fn is_hidden(pixels: &[u8], width: usize, area: Rect, own: f64) -> bool {
    let rows = area.y0 as usize..=area.y1 as usize;
    let places =
        rows.flat_map(|y| (area.x0 as usize..=area.x1 as usize).map(move |x| y * width + x));
    let there = places.filter_map(|place| pixels.get(place * 4..)?.first_chunk());
    let differences = there.map(|pixel| (light(*pixel) - own).abs());
    // The edges of a thin letter are paler than it is.
    differences.fold(f64::INFINITY, f64::min) > PALER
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

    /// What is wrong with those on a page that looks like this.
    fn mistakes(&self, pixels: &[u8], width: usize, whole: Rect) -> Vec<String> {
        let mut found = vec![];
        for (index, Letter { text, area, light }) in self.0.iter().enumerate() {
            let is_there = whole.contains_rect(*area);
            let light = light.filter(|_| is_there);
            let contrast = light.map(|light| contrast(pixels, width, *area, light));
            let contrast = contrast.filter(|contrast| *contrast < CONTRAST);
            let problems = [
                (!is_there).then(|| "is off the page".into()),
                light
                    .is_some_and(|light| is_hidden(pixels, width, *area, light))
                    .then(|| "is under something".into()),
                contrast.map(|contrast| format!("has a contrast of only {contrast:.2}")),
                self.on(index)
                    .map(|other| format!("is on {:?}", other.text)),
            ];
            let problems = problems.into_iter().flatten();
            found.extend(problems.map(|what| format!("{text:?} {what} in {:?}", self.near(index))));
        }
        found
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
