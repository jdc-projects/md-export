//! What must be true of every page, whatever its design and paper: nothing is off the page, on top of something else or too
//! pale to read. The approved pages show how a few look; this looks for mistakes in all the others.

use std::{error::Error, fmt::Write, fs, thread};

use md_export_tests::{DESIGNS, Image, Pages, described, run};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const PAPERS: [&str; 4] = ["a4", "a5", "a6", "presentation-16-9"];

const FRONT: &str = "---
title: Quarterly review of the harbour ferries and of the new terminal building
subtitle: What went well in the first three months, and what did not
author: [Ann Longname-Smith, Bob Longername, Carla Longestname, Dmitri Other]
date: 2026-03-04
---
";
const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="40"><rect width="120" height="40" fill="#c8102e"/></svg>"##;

/// A design of our users' own, whose quotes are larger than those of any of ours.
const OWN: &str = "version: 1\nextends: formal\nquotes: { size: 2, weight: bold }\n";

/// The PDF of a document with a logo and the design `./own` beside it. `config` has the design and the options.
fn convert(document: &str, config: &str) -> Result<Vec<u8>> {
    let folder = tempfile::tempdir()?;
    fs::create_dir(folder.path().join("own"))?;
    for (name, text) in [
        ("page.md", document),
        ("logo.svg", LOGO),
        ("own/design.yaml", OWN),
        ("md-export.yaml", config),
    ] {
        fs::write(folder.path().join(name), text)?;
    }
    let args = ["convert", "page.md", "--config", "md-export.yaml"];
    let output = run(folder.path(), &args)?;
    if !output.status.success() || !output.stderr.is_empty() {
        return Err(described(&output).into());
    }
    Ok(fs::read(folder.path().join("page.pdf"))?)
}

/// What is wrong with the pages, of which `body` must start on the one counted from 0.
fn mistakes(pdf: &[u8], (body, first): (&str, usize)) -> Result<Vec<String>> {
    let Pages {
        texts, mut wrong, ..
    } = Pages::read(pdf)?;
    let start = texts.iter().position(|page| page.contains(body));
    if start != Some(first) {
        wrong.push(format!("the text starts on page {start:?}, counted from 0"));
    }
    Ok(wrong)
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
fn check(what: &str, document: &str, config: &str, body: (&str, usize)) -> Vec<String> {
    let found = convert(document, config).and_then(|pdf| mistakes(&pdf, body));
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
            check(&format!("{design} on {paper}{cover}"), &document, &config, start)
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
        check(design, &document, &config, ("Diagramsandcharts", 0))
    });
}

/// Each has its number, and is near the end of a page in some.
#[test]
fn a_caption_is_on_the_page_of_what_it_is_of() {
    let mut document = String::new();
    for number in 100..140 {
        let lines = "A line of text\n\n".repeat(number % 7);
        let _ = write!(
            document,
            "{lines}```\ncode{number}\n```\n\n: below{number}\n\n| table{number} |\n| --- |\n| 1 |\n\n: above{number}\n\n"
        );
    }
    check_all(&DESIGNS, |design| {
        let config = format!("{{ version: 1, design: {design} }}");
        let pages = convert(&document, &config).and_then(|pdf| Pages::read(&pdf));
        let texts = match pages {
            Ok(pages) => pages.texts,
            Err(error) => return vec![format!("{design}: {error}")],
        };
        let page_of = |text: &str| texts.iter().position(|page| page.contains(text));
        let pairs = (100..140).flat_map(|number| {
            [("code", "below"), ("table", "above")]
                .map(|(thing, caption)| (format!("{thing}{number}"), format!("{caption}{number}")))
        });
        let apart = pairs.filter(|(thing, caption)| {
            page_of(thing).is_none() || page_of(thing) != page_of(caption)
        });
        apart
            .map(|(thing, _)| format!("{design}: {thing} is not with its caption"))
            .collect()
    });
}

#[test]
fn a_caption_is_closer_to_its_picture_than_to_what_comes_next() {
    let document = "![A](logo.svg \"Caption\")\n\n![B](logo.svg)\n";
    check_all(&DESIGNS, |design| {
        let config = format!("{{ version: 1, design: {design} }}");
        let page = convert(document, &config).and_then(|pdf| Image::of_pages(&pdf));
        let page = match page {
            Ok(page) => page,
            Err(error) => return vec![format!("{design}: {error}")],
        };
        // Of each row, whether it has some of the picture, or else anything.
        let rows = page.data.chunks_exact(page.width as usize * 4).map(|row| {
            let has = |is: fn(&[u8; 4]) -> bool| row.as_chunks().0.iter().any(is);
            if has(|pixel| pixel[0] > 180 && pixel[1] < 40) {
                'P'
            } else if has(|pixel| pixel[0] < 200) {
                'C'
            } else {
                ' '
            }
        });
        let rows: String = rows.collect();
        let between = rows
            .split_once('P')
            .and_then(|(_, rest)| rest.trim_start_matches('P').split_once('P'));
        let Some((between, _)) = between else {
            return vec![format!("{design}: has no two pictures")];
        };
        let above = between.len() - between.trim_start().len();
        let below = between.len() - between.trim_end().len();
        if between.trim().is_empty() || above >= below {
            return vec![format!("{design}: {above} above and {below} below")];
        }
        vec![]
    });
}

/// What is longer than a page goes on to the next, from the page that it would start on.
#[test]
fn what_has_a_caption_can_be_longer_than_a_page() {
    let lines = |start: &str, end: &str| {
        let lines = (1000..1150).map(|number| format!("{start}line{number}{end}\n"));
        lines.collect::<String>()
    };
    let kinds = [
        format!("First\n\n```text\n{}```\n\n: Caption\n", lines("", "")),
        format!(
            "First\n\n| Header |\n| --- |\n{}\n: Caption\n",
            lines("| ", " |")
        ),
        format!(
            "First\n\n<figure>{}<figcaption>Caption</figcaption></figure>\n",
            lines("<p>", "</p>")
        ),
    ];
    for document in &kinds {
        check_all(&DESIGNS, |design| {
            let config = format!("{{ version: 1, design: {design} }}");
            let pages = convert(document, &config).and_then(|pdf| Pages::read(&pdf));
            let Pages {
                texts, mut wrong, ..
            } = match pages {
                Ok(pages) => pages,
                Err(error) => return vec![format!("{design}: {error}")],
            };
            let whole = texts.concat();
            let lost = (1000..1150).filter(|number| !whole.contains(&format!("line{number}")));
            wrong.extend(lost.map(|number| format!("line {number} is lost")));
            if !texts[0].contains("line1000") || !whole.contains("Caption") {
                wrong.push("does not start on the first page, or has no caption".into());
            }
            wrong.truncate(5);
            wrong.iter().map(|it| format!("{design}: {it}")).collect()
        });
    }
}

/// A table on its own, in a quote and in a list, with as many columns. Its longest word has `length` wide letters.
fn tables(columns: usize, length: usize) -> String {
    let (wide, narrow) = ("W".repeat(length), "i".repeat(length + 3));
    let row = |first: &str, other: &str| {
        let others = format!(" {other} |").repeat(columns - 1);
        format!("| {first} |{others}\n")
    };
    let rows = [
        row(&narrow, "A few words"),
        row("---", "---"),
        row(&wide, &format!("**{wide}** and *more*")),
        row("Id", &wide),
    ];
    let table = |start: &str| rows.each_ref().map(|row| format!("{start}{row}")).concat();
    [
        &table(""),
        "\n",
        &table("> "),
        "\n- In a list\n\n",
        &table("  "),
        "\n",
    ]
    .concat()
}

/// Also where a column is narrower than others, or a word only just fits.
#[test]
fn words_stay_in_their_cells() {
    let lengths = [6, 9, 14, 24];
    let sizes = [1, 2, 4, 7].map(|columns| lengths.map(|length| tables(columns, length)).concat());
    let document = ["paragraph after the title\n\n", &sizes.concat()].concat();
    let kinds = DESIGNS.map(|design| ["a4", "a6"].map(|paper| format!("{design} on {paper}")));
    let kinds = kinds.as_flattened().iter().map(String::as_str);
    let kinds: Vec<_> = kinds.chain(["./own on a4"]).collect();
    check_all(&kinds, |kind| {
        let (design, paper) = kind.split_once(" on ").expect("it has both");
        let config = format!(
            "{{ version: 1, design: {design}, plugins: {{ pdf: {{ options: {{ paper: {paper} }} }} }} }}"
        );
        check(kind, &document, &config, ("paragraphafterthetitle", 0))
    });
}

/// In a design whose tables are as wide as the page, where the first column has most of that.
#[test]
fn a_header_is_on_each_page_of_its_table() -> Result {
    let columns = 11;
    let title = "Words that go on until they fill the wide column, and more ".repeat(2);
    let mut document = format!("|{title}{}\n", "| ab ".repeat(columns - 1));
    let _ = writeln!(document, "{}", "| --- ".repeat(columns));
    for _ in 0..40 {
        let _ = writeln!(document, "{}", "| 1 ".repeat(columns));
    }
    let config = "{ version: 1, design: modern, plugins: { pdf: { options: { paper: presentation-16-9 } } } }";
    let pages = Pages::read(&convert(&document, config)?)?.texts;
    let has_header = |page: &String| page.contains("Wordsthatgoon");
    assert!(pages.len() > 2 && pages.iter().all(has_header), "{pages:?}");
    Ok(())
}

/// In most fonts only the letter has one. This one comes with a Mac.
#[cfg(target_os = "macos")]
#[test]
fn a_letter_is_there_once_in_a_font_whose_marks_have_a_width() -> Result {
    let config = "version: 1\nplugins: { pdf: { options: { font: Geeza Pro } } }\n";
    let pdf = convert("\u{628}\u{64e}\n", config)?;
    let text = Pages::read(&pdf)?.texts.concat();
    assert_eq!(text.matches('\u{628}').count(), 1, "{text:?}");
    Ok(())
}
