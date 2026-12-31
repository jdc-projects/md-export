//! What a design changes in the style of the page.

use std::fmt::Write;

use md_export_contract::{
    BodyLook, BoxesLook, CaptionLook, CodeBorder, CodeLook, Colour, Design, HeadingAlign,
    HeadingLook, Levels, Line, QuoteLook, TableLines, TableLook, TableWidth, TextAlign, Weight,
};

use crate::look::colour;

/// The size of text on paper that is as large as the usual one on a screen, in points.
const USUAL: f64 = 11.0;
/// The fonts that md-export has, which readers may not, and those that are most like them.
const LIKE: [(&str, &str); 3] = [
    ("Arimo", "\"Liberation Sans\",Arial,Helvetica,sans-serif"),
    (
        "Libertinus Serif",
        "\"Linux Libertine O\",Cambria,Georgia,serif",
    ),
    ("DejaVu Sans Mono", "ui-monospace,Menlo,Consolas,monospace"),
];

/// A font with those to have without it.
pub(crate) fn with_similar(name: &str, css: &str) -> String {
    let like = LIKE
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name));
    like.map_or_else(|| css.into(), |(_, others)| format!("{css},{others}"))
}

const PARAGRAPHS: &str = "p,ul,ol,pre,blockquote,.table,.box,figure,details";

/// The rules for one selector.
struct Rule<'a> {
    css: &'a mut String,
    selector: &'a str,
    declarations: Vec<String>,
}

impl<'a> Rule<'a> {
    fn new(css: &'a mut String, selector: &'a str) -> Self {
        Self {
            css,
            selector,
            declarations: vec![],
        }
    }

    fn put(&mut self, property: &str, value: Option<impl std::fmt::Display>) -> &mut Self {
        if let Some(value) = value {
            self.declarations.push(format!("{property}:{value}"));
        }
        self
    }

    /// What headings and quotes both have.
    fn letters(
        &mut self,
        size: Option<f64>,
        own: Option<Weight>,
        is_italic: Option<bool>,
        ink: Option<&Colour>,
    ) -> &mut Self {
        self.put("font-size", size.map(em))
            .put("font-weight", weight(own))
            .put("font-style", style(is_italic))
            .put("color", ink.map(colour))
    }
}

impl Drop for Rule<'_> {
    fn drop(&mut self) {
        if !self.declarations.is_empty() {
            let _ = writeln!(
                self.css,
                "{}{{{}}}",
                self.selector,
                self.declarations.join(";")
            );
        }
    }
}

/// A multiple of the size of text, wherever it is.
fn em(size: f64) -> String {
    format!("calc({size}*var(--em))")
}

pub(crate) fn line(line: &Line<Colour, f64>, usual: &str) -> String {
    let own = line.colour.as_ref().map(colour);
    format!(
        "{}pt solid {}",
        line.width.unwrap_or(0.75),
        own.as_deref().unwrap_or(usual)
    )
}

fn weight(weight: Option<Weight>) -> Option<&'static str> {
    weight.map(|weight| match weight {
        Weight::Regular => "normal",
        Weight::Bold => "bold",
    })
}

fn style(is_italic: Option<bool>) -> Option<&'static str> {
    is_italic.map(|is_italic| if is_italic { "italic" } else { "normal" })
}

fn points(length: Option<f64>) -> Option<String> {
    length.map(|length| format!("{length}pt"))
}

/// Comes after all others. `heading_font` and `code_font` are in CSS.
pub(crate) fn rules(
    design: &Design,
    heading_font: Option<&str>,
    code_font: Option<&str>,
) -> String {
    let mut css = String::new();
    let colours = &design.colours;
    let mut root = Rule::new(&mut css, ":root");
    for (name, own) in [
        ("--text", &colours.text),
        ("--quiet", &colours.quiet),
        ("--line", &colours.line),
        ("--link", &colours.link),
        ("--code", &colours.soft),
    ] {
        root.put(name, own.as_ref().map(colour));
    }
    let size = design.body.as_ref().and_then(|body| body.size);
    root.put(
        "--em",
        Some(format!("{}rem", size.unwrap_or(USUAL) / USUAL)),
    );
    drop(root);
    let _ = writeln!(
        css,
        "@media print{{:root{{--em:{}pt}}*{{-webkit-print-color-adjust:exact;print-color-adjust:exact}}}}",
        size.unwrap_or(USUAL)
    );
    body(&mut css, design.body.as_ref());
    // On backgrounds of their own, whatever the colour of a heading or quote around them.
    Rule::new(&mut css, "kbd,mark").put("color", Some("var(--text)"));
    // Not that of a box around it.
    Rule::new(&mut css, ".box").put("--title", Some("var(--colour)"));
    Rule::new(&mut css, ".box-title").put("color", Some("var(--title)"));
    Rule::new(&mut css, ":is(h1,h2,h3,h4,h5,h6),.title,.subtitle").put("font-family", heading_font);
    Rule::new(&mut css, "code,kbd").put("font-family", code_font);
    if let Some(levels) = &design.headings {
        headings(&mut css, levels);
    }
    if let Some(look) = &design.tables {
        table(&mut css, look);
    }
    if let Some(look) = &design.boxes {
        boxes(&mut css, look);
    }
    if let Some(look) = &design.quotes {
        quote(&mut css, look);
    }
    if let Some(look) = &design.code {
        code(&mut css, look);
    }
    if let Some(look) = &design.captions {
        caption(&mut css, look);
    }
    subtitle(&mut css, design);
    if let Some(factor) = design.spacing {
        stretch(&mut css, design, factor);
    }
    css
}

fn headings(css: &mut String, levels: &Levels<Colour, f64>) {
    for (selector, look) in [
        ("h1,.title", &levels.h1),
        ("h2", &levels.h2),
        ("h3", &levels.h3),
        ("h4", &levels.h4),
        ("h5", &levels.h5),
        ("h6", &levels.h6),
    ] {
        if let Some(look) = look {
            heading(css, selector, look);
        }
    }
}

fn subtitle(css: &mut String, design: &Design) {
    if let Some(look) = &design.subtitle {
        let factor = design.spacing.unwrap_or(1.0);
        let space = |space: Option<f64>| space.map(|space| em(space * factor));
        Rule::new(css, ".subtitle")
            .put("margin-top", space(look.above))
            .put("margin-bottom", space(look.below));
    }
    let title = design
        .headings
        .as_ref()
        .and_then(|levels| levels.h1.as_ref());
    if let Some(title) = title.filter(|look| look.fill.is_some()) {
        // As the title has.
        let beside = format!("calc({} + 4pt)", em(0.3 * title.size.unwrap_or(2.0)));
        Rule::new(css, ".group>.subtitle").put("padding-inline", Some(beside));
    }
}

fn caption(css: &mut String, look: &CaptionLook<Colour>) {
    Rule::new(css, "figcaption").letters(look.size, look.weight, look.italic, look.colour.as_ref());
}

fn body(css: &mut String, body: Option<&BodyLook<Colour, f64>>) {
    Rule::new(css, "body").put("font-size", Some("var(--em)"));
    let Some(body) = body else { return };
    Rule::new(css, "body").put("line-height", body.line_height);
    Rule::new(css, PARAGRAPHS).put("margin-bottom", body.space.map(em));
    let is_justified = body.align.map(|align| align == TextAlign::Justify);
    let justify = is_justified.filter(|is_justified| *is_justified);
    Rule::new(css, "p:not(.title,.box-title,[class]),li")
        .put("text-align", justify.map(|_| "justify"))
        .put("hyphens", justify.map(|_| "auto"));
    if let Some(indent) = body.indent.filter(|indent| *indent > 0.0) {
        // A narrow screen has no room for it.
        let _ = writeln!(
            css,
            "@media print,(min-width:44rem){{{OUTER}>:not(h1,h2,.title,.subtitle,.part,.landscape,.new-page){{margin-inline-start:{}}}}}",
            em(indent)
        );
        // Code runs from left to right there too, so its start is on the other side.
        let _ = writeln!(
            css,
            "@media print,(min-width:44rem){{[dir=rtl] {OUTER}>pre{{margin-inline:0 {}}}}}",
            em(indent)
        );
    }
    if let Some(lead) = &body.lead {
        Rule::new(
            css,
            // Also if a page starts between them.
            &format!(
                "{OUTER}>:is(h1+p:not(.subtitle),h1+.subtitle+p),\
                {OUTER}>:is(h1,h1+.subtitle)+:is(.landscape,.new-page)>p:first-child:not(.subtitle),\
                {OUTER}>:is(h1,h1+.subtitle)+.landscape>.new-page:first-child>p:first-child"
            ),
        )
        .put("font-size", lead.size.map(em))
        .put("line-height", lead.size.map(|_| "1.45"))
        .put("color", lead.colour.as_ref().map(colour));
    }
}

/// What the blocks of a page are in.
const OUTER: &str = ":is(main,.part,.landscape,.new-page)";

/// The spaces of `page.css` that a design may leave as they are: those of paragraphs, above and below headings, and lines.
const SPACE: f64 = 1.0;
const AROUND_HEADING: [f64; 2] = [1.6, 0.6];
const LINE_HEIGHT: f64 = 1.6;

/// Makes all spaces larger or smaller.
fn stretch(css: &mut String, design: &Design, factor: f64) {
    let rounded = |number: f64| (number * 1000.0).round() / 1000.0;
    // What the page has by itself is of the size of the text there.
    let space = |own: Option<f64>, usual: f64| {
        own.map_or_else(
            || format!("{}em", rounded(usual * factor)),
            |own| em(rounded(own * factor)),
        )
    };
    let body = design.body.as_ref();
    let height = body
        .and_then(|body| body.line_height)
        .unwrap_or(LINE_HEIGHT);
    let height = rounded(1.0 + (height - 1.0) * factor);
    Rule::new(css, "body").put("line-height", Some(height));
    Rule::new(css, PARAGRAPHS).put(
        "margin-bottom",
        Some(space(body.and_then(|body| body.space), SPACE)),
    );
    let levels = design.headings.clone().unwrap_or_default();
    let levels = [
        levels.h1, levels.h2, levels.h3, levels.h4, levels.h5, levels.h6,
    ];
    for (index, look) in levels.into_iter().enumerate() {
        let look = look.unwrap_or_default();
        let [above, below] = AROUND_HEADING;
        Rule::new(css, &format!("h{}", index + 1))
            .put("margin-top", Some(space(look.above, above)))
            .put("margin-bottom", Some(space(look.below, below)));
    }
}

fn heading(css: &mut String, selector: &str, look: &HeadingLook<Colour, f64>) {
    let is_centred = look.align.map(|align| match align {
        HeadingAlign::Start => "start",
        HeadingAlign::Center => "center",
    });
    let mut rule = Rule::new(css, selector);
    rule.letters(look.size, look.weight, look.italic, look.colour.as_ref())
        .put("text-align", is_centred)
        .put(
            "letter-spacing",
            look.letter_spacing.map(|space| format!("{space}em")),
        )
        .put(
            "line-height",
            look.size.filter(|size| *size >= 2.0).map(|_| "1.1"),
        )
        .put("margin-top", look.above.map(em))
        .put("margin-bottom", look.below.map(em))
        .put("background", look.fill.as_ref().map(colour))
        .put(
            "padding",
            look.fill
                .as_ref()
                .map(|_| "calc(0.25em + 2pt) calc(0.3em + 4pt)"),
        );
    for (side, own) in [("top", &look.line_above), ("bottom", &look.line_below)] {
        if let Some(own) = own.as_ref().filter(|line| line.width != Some(0.0)) {
            rule.put(&format!("border-{side}"), Some(line(own, "currentcolor")));
            if look.fill.is_none() {
                rule.put(&format!("padding-{side}"), Some("0.25em"));
            }
        }
    }
    drop(rule);
    if look.fill.is_some() {
        on_block(css, selector);
    }
}

/// What is in text on a block of colour, where links and backgrounds of their own colours may be unreadable.
fn on_block(css: &mut String, selector: &str) {
    let _ = writeln!(css, ":is({selector}) a{{color:inherit}}");
    let _ = writeln!(css, ":is({selector}) code{{background:none}}");
}

fn table(css: &mut String, look: &TableLook<Colour, f64>) {
    let width = look.width.map(|width| match width {
        TableWidth::Auto => "auto",
        TableWidth::Full => "100%",
    });
    let own = |given: Option<&Line<Colour, f64>>| {
        given.map_or_else(
            || "0.75pt solid var(--line)".into(),
            |given| line(given, "var(--line)"),
        )
    };
    let edge = own(look.line.as_ref());
    let is = |lines: TableLines| (look.lines == Some(lines)).then_some(&edge);
    Rule::new(css, "table")
        .put("width", width)
        .put("border-block", is(TableLines::Ends));
    if look.align == Some(HeadingAlign::Center) {
        Rule::new(css, "table:not(.left,.right)").put("margin-inline", Some("auto"));
    }
    Rule::new(css, "th,td")
        .put("border", look.lines.map(|_| "0"))
        .put("border", is(TableLines::All))
        .put(
            "border",
            look.line
                .as_ref()
                .filter(|_| look.lines.is_none())
                .map(|_| &edge),
        )
        .put("border-bottom", is(TableLines::Rows));
    if let Some(header) = &look.header {
        let below = header.line.as_ref().filter(|line| line.width != Some(0.0));
        Rule::new(css, "th")
            .put("background", header.fill.as_ref().map(colour))
            .put("color", header.colour.as_ref().map(colour))
            .put("border-bottom", below.map(|below| own(Some(below))));
        if header.fill.is_some() {
            on_block(css, "th");
        }
    }
    Rule::new(css, "tbody tr:nth-child(even)").put("background", look.stripes.as_ref().map(colour));
}

fn boxes(css: &mut String, look: &BoxesLook<Colour, f64>) {
    let border = look.border.as_ref().map(|border| {
        if border.width == Some(0.0) {
            "0".into()
        } else {
            line(border, "var(--colour)")
        }
    });
    Rule::new(css, ".box")
        .put("border-block", border.as_ref())
        .put("border-inline-end", border.as_ref())
        .put("border-inline-start", border.as_ref())
        .put(
            "border-inline-start",
            look.bar
                .filter(|bar| *bar > 0.0)
                .map(|bar| format!("{bar}pt solid var(--colour)")),
        )
        .put(
            "border-inline-start-width",
            look.bar.filter(|bar| *bar <= 0.0 && border.is_none()),
        )
        .put(
            "background",
            look.tint.filter(|is_tinted| !is_tinted).map(|_| "none"),
        )
        .put("border-radius", points(look.radius));
    if look.title_fill == Some(true) {
        Rule::new(css, ".box-title")
            .put("margin", Some("-0.8em -1em 0.8em"))
            .put("padding", Some("0.35em 1em"))
            .put("border-bottom", border.as_ref())
            .put("background", Some("var(--colour)"));
    }
}

fn quote(css: &mut String, look: &QuoteLook<Colour, f64>) {
    let bar = look.bar.as_ref().map(|bar| {
        if bar.width == Some(0.0) {
            "0".into()
        } else {
            line(bar, "var(--line)")
        }
    });
    Rule::new(css, "blockquote")
        .letters(look.size, look.weight, look.italic, look.colour.as_ref())
        .put("border-inline-start", bar)
        .put("padding-inline-start", look.indent.map(em));
}

fn code(css: &mut String, look: &CodeLook<Colour, f64>) {
    let edge = look.line.as_ref().map_or_else(
        || "0.75pt solid var(--line)".into(),
        |own| line(own, "var(--line)"),
    );
    let is = |border: CodeBorder| (look.border == Some(border)).then_some(&edge);
    Rule::new(css, "pre")
        .put("background", look.fill.as_ref().map(colour))
        .put("border", is(CodeBorder::All))
        .put("border-block", is(CodeBorder::Ends))
        .put("border-radius", points(look.radius));
}
