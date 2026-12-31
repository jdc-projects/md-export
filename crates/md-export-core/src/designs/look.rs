//! Works out what plugins get of a design: each colour, size and line.

use std::ops::RangeInclusive;

use md_export_contract::{
    BodyLook, BoxesLook, CaptionLook, CodeLook, Colour, Design, DesignFile, HeadingLook, LeadLook,
    Length, Levels, Line, PageLook, Palette, QuoteLook, Shade, Spacing, SubtitleLook, TableHeader,
    TableLook,
};
use serde::Serialize;
use serde_json::Value;

use super::Whole;
use crate::{
    colours::{Colours, shade},
    config::Table,
    frame::Frame,
};

pub(crate) const SIZES: RangeInclusive<f64> = 0.5..=8.0;
const SPACES: RangeInclusive<f64> = 0.0..=20.0;
const TEXT_SIZES: RangeInclusive<f64> = 4.0..=48.0;
/// In points: 200mm.
const MARGINS: RangeInclusive<f64> = 0.0..=567.0;
const WIDTHS: RangeInclusive<f64> = 0.0..=40.0;
pub(crate) type Drawn<T> = Result<T, String>;

/// Works out all that plugins get.
pub(super) fn resolve(file: &DesignFile) -> Drawn<Whole> {
    let colours = &Colours::new(file)?;
    for (key, font) in [
        ("heading_font", &file.heading_font),
        ("body_font", &file.body_font),
        ("code_font", &file.code_font),
    ] {
        // Formats put it in styles, where other characters could start something else.
        let is_safe = |character: char| character.is_alphanumeric() || " -_.".contains(character);
        if let Some(font) = font
            && (font.trim().is_empty() || !font.chars().all(is_safe))
        {
            return Err(format!("{key}: {font:?} is not the name of a font"));
        }
    }
    let design = Design {
        colours: palette(colours),
        pictures: colours.pictures(),
        heading_font: file.heading_font.clone(),
        body_font: file.body_font.clone(),
        code_font: file.code_font.clone(),
        page: part(file.page.as_ref(), |page| {
            Ok(PageLook {
                paper: page.paper.clone(),
                margin: within(page.margin.map(|margin| margin.0), MARGINS, "page.margin")?,
            })
        })?,
        body: part(file.body.as_ref(), |body| body_look(body, colours))?,
        headings: part(file.headings.as_ref(), |levels| {
            levels_look(levels, colours)
        })?,
        tables: part(file.tables.as_ref(), |tables| table_look(tables, colours))?,
        boxes: part(file.boxes.as_ref(), |boxes| boxes_look(boxes, colours))?,
        quotes: part(file.quotes.as_ref(), |quotes| quote_look(quotes, colours))?,
        code: part(file.code.as_ref(), |code| code_look(code, colours))?,
        captions: part(file.captions.as_ref(), |captions| {
            Ok(CaptionLook {
                size: within(captions.size, SIZES, "captions.size")?,
                weight: captions.weight,
                italic: captions.italic,
                colour: colours.ink(captions.colour.as_ref()),
                align: captions.align,
            })
        })?,
        subtitle: part(file.subtitle.as_ref(), |subtitle| {
            subtitle_look(subtitle, colours)
        })?,
        numbered_headings: file.numbered_headings == Some(true),
        spacing: stretch(file),
    };
    let frame = Frame::read(file, colours, design.subtitle.clone())?;
    Ok(Whole {
        design,
        frame,
        fonts: vec![],
    })
}

/// Nothing for what sets nothing, so that plugins see only what there is.
fn filled<T: Serialize>(look: T) -> Option<T> {
    let is_empty = serde_json::to_value(&look).is_ok_and(|look| look == Value::from(Table::new()));
    (!is_empty).then_some(look)
}

/// What `work` makes of a part of a design, if there is one and it sets anything.
fn part<A, B: Serialize>(given: Option<&A>, work: impl FnOnce(&A) -> Drawn<B>) -> Drawn<Option<B>> {
    Ok(given.map(work).transpose()?.and_then(filled))
}

/// What spacing does to spaces.
fn stretch(file: &DesignFile) -> Option<f64> {
    match file.spacing? {
        Spacing::Tight => Some(0.75),
        Spacing::Normal => None,
        Spacing::Roomy => Some(1.3),
    }
}

fn palette(colours: &Colours) -> Palette {
    let exact = |name: &str| colours.block(Some(&shade(name)));
    let ink = |name: &str| colours.ink(Some(&shade(name)));
    Palette {
        primary: exact("primary"),
        secondary: exact("secondary"),
        accent: exact("accent"),
        text: ink("text"),
        link: colours.link(),
        quiet: ink("quiet"),
        line: colours.line(Some(&shade("line"))),
        soft: colours.background(Some(&shade("soft"))),
    }
}

fn boxes_look(
    boxes: &BoxesLook<Shade, Length>,
    colours: &Colours,
) -> Drawn<BoxesLook<Colour, f64>> {
    Ok(BoxesLook {
        colour: if boxes.title_fill == Some(true) {
            colours.block(boxes.colour.as_ref())
        } else {
            colours.frame(boxes.colour.as_ref())
        },
        bar: width(boxes.bar, "boxes.bar")?,
        border: line(boxes.border.as_ref(), colours, "boxes.border")?,
        tint: boxes.tint,
        title_fill: boxes.title_fill,
        radius: width(boxes.radius, "boxes.radius")?,
    })
}

fn quote_look(
    quotes: &QuoteLook<Shade, Length>,
    colours: &Colours,
) -> Drawn<QuoteLook<Colour, f64>> {
    Ok(QuoteLook {
        size: within(quotes.size, SIZES, "quotes.size")?,
        weight: quotes.weight,
        italic: quotes.italic,
        colour: colours.ink(quotes.colour.as_ref()),
        bar: line(quotes.bar.as_ref(), colours, "quotes.bar")?,
        indent: within(quotes.indent, SPACES, "quotes.indent")?,
    })
}

fn code_look(code: &CodeLook<Shade, Length>, colours: &Colours) -> Drawn<CodeLook<Colour, f64>> {
    Ok(CodeLook {
        fill: colours.code_background(code.fill.as_ref()),
        border: code.border,
        line: line(code.line.as_ref(), colours, "code.line")?,
        radius: width(code.radius, "code.radius")?,
    })
}

fn body_look(body: &BodyLook<Shade, Length>, colours: &Colours) -> Drawn<BodyLook<Colour, f64>> {
    let lead = |lead: &LeadLook<Shade>| {
        Ok(LeadLook {
            size: within(lead.size, SIZES, "body.lead.size")?,
            colour: colours.ink(lead.colour.as_ref()),
        })
    };
    Ok(BodyLook {
        size: within(body.size.map(|size| size.0), TEXT_SIZES, "body.size")?,
        line_height: within(body.line_height, 1.0..=3.0, "body.line_height")?,
        space: within(body.space, SPACES, "body.space")?,
        align: body.align,
        indent: within(body.indent, SPACES, "body.indent")?,
        lead: part(body.lead.as_ref(), lead)?,
    })
}

fn levels_look(levels: &Levels<Shade, Length>, colours: &Colours) -> Drawn<Levels<Colour, f64>> {
    let level = |level: u8, look: &Option<HeadingLook<Shade, Length>>| {
        part(look.as_ref(), |look| {
            heading_look(look, colours, &format!("headings.{level}"))
        })
    };
    Ok(Levels {
        h1: level(1, &levels.h1)?,
        h2: level(2, &levels.h2)?,
        h3: level(3, &levels.h3)?,
        h4: level(4, &levels.h4)?,
        h5: level(5, &levels.h5)?,
        h6: level(6, &levels.h6)?,
    })
}

fn heading_look(
    look: &HeadingLook<Shade, Length>,
    colours: &Colours,
    at: &str,
) -> Drawn<HeadingLook<Colour, f64>> {
    let at = |name: &str| format!("{at}.{name}");
    Ok(HeadingLook {
        size: within(look.size, SIZES, &at("size"))?,
        weight: look.weight,
        italic: look.italic,
        colour: colours.ink_on(look.colour.as_ref(), look.fill.as_ref()),
        align: look.align,
        letter_spacing: within(look.letter_spacing, -0.1..=1.0, &at("letter_spacing"))?,
        above: within(look.above, SPACES, &at("above"))?,
        below: within(look.below, SPACES, &at("below"))?,
        fill: colours.block(look.fill.as_ref()),
        line_above: line(look.line_above.as_ref(), colours, &at("line_above"))?,
        line_below: line(look.line_below.as_ref(), colours, &at("line_below"))?,
    })
}

fn subtitle_look(look: &SubtitleLook<Shade>, colours: &Colours) -> Drawn<SubtitleLook<Colour>> {
    Ok(SubtitleLook {
        size: within(look.size, SIZES, "subtitle.size")?,
        weight: look.weight,
        italic: look.italic,
        colour: colours.ink(look.colour.as_ref()),
        above: within(look.above, SPACES, "subtitle.above")?,
        below: within(look.below, SPACES, "subtitle.below")?,
    })
}

fn table_look(
    tables: &TableLook<Shade, Length>,
    colours: &Colours,
) -> Drawn<TableLook<Colour, f64>> {
    let header = |header: &TableHeader<Shade, Length>| {
        Ok(TableHeader {
            fill: colours.block(header.fill.as_ref()),
            colour: colours.ink_on(header.colour.as_ref(), header.fill.as_ref()),
            line: line(header.line.as_ref(), colours, "tables.header.line")?,
        })
    };
    Ok(TableLook {
        width: tables.width,
        align: tables.align,
        lines: tables.lines,
        line: line(tables.line.as_ref(), colours, "tables.line")?,
        header: part(tables.header.as_ref(), header)?,
        stripes: colours.stripes(tables.stripes.as_ref()),
    })
}

pub(crate) fn line(
    given: Option<&Line<Shade, Length>>,
    colours: &Colours,
    at: &str,
) -> Drawn<Option<Line<Colour, f64>>> {
    part(given, |line| {
        Ok(Line {
            width: width(line.width, &format!("{at}.width"))?,
            colour: colours.line(line.colour.as_ref()),
        })
    })
}

fn width(given: Option<Length>, at: &str) -> Drawn<Option<f64>> {
    within(given.map(|width| width.0), WIDTHS, at)
}

pub(crate) fn within(
    given: Option<f64>,
    range: RangeInclusive<f64>,
    at: &str,
) -> Drawn<Option<f64>> {
    match given {
        Some(value) if !range.contains(&value) => Err(format!(
            "{at}: must be from {} to {}",
            range.start(),
            range.end()
        )),
        given => Ok(given),
    }
}
