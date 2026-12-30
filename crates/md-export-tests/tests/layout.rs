//! What must be true of every page, whatever its design and paper: nothing is off the page, on top of something else or too
//! pale to read. The approved pages show how a few look; this looks for mistakes in all the others.

use std::{env, error::Error, fs, process::Command, thread};

use md_export_tests::{Pages, described};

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
const PAPERS: [&str; 4] = ["a4", "a5", "a6", "presentation-16-9"];

const FRONT: &str = "---
title: Quarterly review of the harbour ferries and of the new terminal building
author: [Ann Longname-Smith, Bob Longername, Carla Longestname, Dmitri Other]
date: 2026-03-04
---
";
const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="40"><rect width="120" height="40" fill="#c8102e"/></svg>"##;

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
fn mistakes(pdf: &[u8], (body, first): (&str, usize)) -> Result<Vec<String>> {
    let Pages { texts, mut wrong } = Pages::read(pdf)?;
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
