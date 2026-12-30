//! How pages look in a real browser, which only a container has everywhere in the same version. `mise run test-looks` makes the
//! pages of the corpus and the designs first.

use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    process::Command,
};

use md_export_tests::{Image, Pages, described};
use pdf_extract::Document;
use quick_xml::{Reader, events::Event};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::ZipArchive;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// Those that people look at. In HTML, each has a picture on a screen and one on a telephone.
const PICTURES: [&str; 8] = [
    "designs-options-plain",
    "designs-modern",
    "designs-bold",
    "designs-formal",
    "designs-compact",
    "designs-swiss",
    "designs-datasheet",
    "designs-pictures-modern",
];
const SCREEN: u32 = 1000;
const TELEPHONE: u32 = 400;

/// What is as it should be, by the page and what is said of it.
const MEANT: [(&str, &str); 2] = [
    // More than a telephone has room for, however little each quote takes.
    ("corpus-mermaid-deepest-400-", "pixels wide"),
    // LibreOffice takes the arrow from another font, and leaves too little room for it.
    ("corpus-emoji: ", "is on \"⇒\""),
];

/// A page as somebody sees it.
#[derive(Serialize)]
struct View {
    name: String,
    page: String,
    width: u32,
    dark: bool,
    /// Where its picture goes, if it has one.
    picture: Option<String>,
}

#[test]
#[ignore = "needs a container and pages: use `mise run test-looks`"]
fn html() -> Result {
    let folder = kept()?;
    let mut views = vec![];
    for name in names(&folder, ".html")? {
        for (width, dark) in [
            (SCREEN, false),
            (SCREEN, true),
            (TELEPHONE, false),
            (TELEPHONE, true),
        ] {
            let shade = if dark { "dark" } else { "light" };
            let view = format!("{name}-{width}-{shade}");
            let has_picture = PICTURES.contains(&name.as_str()) && dark == (width == TELEPHONE);
            views.push(View {
                picture: has_picture.then(|| format!("{view}.png")),
                name: view,
                page: format!("{name}.html"),
                width,
                dark,
            });
        }
    }
    let mut wrong = seen(&folder, &views)?;
    leave_out_meant(&mut wrong);
    let approved = Path::new("looks/html");
    let pictures: Vec<_> = views
        .iter()
        .filter_map(|view| view.picture.as_ref())
        .collect();
    assert_eq!(pictures.len(), 2 * PICTURES.len(), "a page is missing");
    for name in pictures {
        let image = Image::read(&fs::read(folder.join(name))?)?;
        if let Err(problem) = image.approve(&approved.join(name), &made()) {
            wrong.push(problem.to_string());
        }
    }
    result(&wrong)
}

fn leave_out_meant(wrong: &mut Vec<String>) {
    let is_meant = |found: &String| {
        MEANT
            .iter()
            .any(|(page, what)| found.starts_with(page) && found.contains(what))
    };
    wrong.retain(|found| !is_meant(found));
}

fn result(wrong: &[String]) -> Result {
    if wrong.is_empty() {
        return Ok(());
    }
    Err(wrong.join("\n").into())
}

/// What the rules find.
#[test]
#[ignore = "needs a container: use `mise run test-looks`"]
fn html_mistakes_are_found() -> Result {
    let folder = tempfile::tempdir()?;
    let mut views = vec![];
    for (name, page, _) in MISTAKES {
        let page =
            format!("<!doctype html><html lang=en><title>A</title><body>{page}</body></html>");
        fs::write(folder.path().join(format!("{name}.html")), page)?;
        views.push(View {
            name: name.into(),
            page: format!("{name}.html"),
            width: SCREEN,
            dark: false,
            picture: None,
        });
    }
    let wrong = seen(folder.path(), &views)?;
    for (name, _, expected) in MISTAKES {
        let of_page = wrong.iter().filter(|what| what.starts_with(name));
        let of_page: Vec<_> = of_page.collect();
        assert_eq!(of_page.len(), expected.len(), "{name}: {of_page:?}");
        for (what, expected) in of_page.iter().zip(expected) {
            assert!(what.contains(expected), "{what}");
        }
    }
    Ok(())
}

const MISTAKES: [(&str, &str, &[&str]); 5] = [
    (
        "nothing",
        "<p>One <b>two</b><p style='line-height: 1'>three<br>four",
        &[],
    ),
    (
        "scrolled",
        "<div style='display: flex'><pre style='overflow: auto; width: 90px' tabindex=0>One that is long</pre><pre>Two</pre></div>",
        &[],
    ),
    (
        "wide",
        "<table style='width: 1600px'><tr><td>A</table>",
        &["is 1608 pixels wide"],
    ),
    (
        "on",
        "<p>One<p style='margin-top: -34px'>Two",
        &["\"One\" is on \"Two\""],
    ),
    ("pale", "<p style='color: #aaa'>One", &["color-contrast"]),
];

/// What the browser says is wrong with each, after its name.
fn seen(folder: &Path, views: &[View]) -> Result<Vec<String>> {
    #[derive(Deserialize)]
    struct Browser {
        version: String,
    }
    let packages = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../node_modules")
        .canonicalize()?;
    let own = fs::read_to_string(packages.join("playwright-core/package.json"))?;
    let Browser { version } = serde_json::from_str(&own)?;
    fs::write(folder.join("pages.json"), serde_json::to_string(views)?)?;
    let folder = folder.canonicalize()?;
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("looks/browser.mjs");
    let output = container()?
        .args(["--ipc", "host"])
        .arg("--volume")
        .arg(format!("{}:/looks/node_modules:ro", packages.display()))
        .arg("--volume")
        .arg(format!("{}:/looks/browser.mjs:ro", script.display()))
        .arg("--volume")
        .arg(format!("{}:/pages", folder.display()))
        .arg(format!("mcr.microsoft.com/playwright:v{version}-noble"))
        .args(["node", "/looks/browser.mjs", "/pages"])
        .output()?;
    if !output.status.success() {
        return Err(described(&output).into());
    }
    let found: BTreeMap<String, Vec<String>> = serde_json::from_slice(&output.stdout)?;
    if found.len() != views.len() {
        return Err("not all pages were seen".into());
    }
    let lines = found
        .into_iter()
        .flat_map(|(name, found)| found.into_iter().map(move |what| format!("{name}: {what}")));
    Ok(lines.collect())
}

/// Runs one with Podman, or else Docker.
fn container() -> Result<Command> {
    for name in ["podman", "docker"] {
        if Command::new(name)
            .arg("info")
            .output()
            .is_ok_and(|output| output.status.success())
        {
            let mut command = Command::new(name);
            command.args(["run", "--rm", "--init", "--network", "none"]);
            return Ok(command);
        }
    }
    Err("needs Podman or Docker, and that it is running".into())
}

/// The image that a `Containerfile` names, where Dependabot looks for new versions.
fn image(name: &str) -> Result<String> {
    let file = fs::read_to_string(format!("looks/{name}/Containerfile"))?;
    let image = file.lines().find_map(|line| line.strip_prefix("FROM "));
    Ok(image.ok_or("names no image")?.into())
}

/// How `LibreOffice` lays out Word files. Word itself can differ.
#[test]
#[ignore = "needs a container and files: use `mise run test-looks`"]
fn word() -> Result {
    let folder = kept()?.canonicalize()?;
    let to = folder.join("word");
    fs::create_dir_all(&to)?;
    let output = container()?
        .args(["--user", "0", "--entrypoint", "sh", "--volume"])
        .arg(format!("{}:/pages", folder.display()))
        .arg(image("word")?)
        .args([
            "-c",
            "soffice --headless --convert-to pdf --outdir /pages/word /pages/*.docx",
        ])
        .output()?;
    if !output.status.success() {
        return Err(described(&output).into());
    }
    let mut wrong = vec![];
    for name in names(&folder, ".docx")? {
        let pdf =
            fs::read(to.join(format!("{name}.pdf"))).map_err(|error| format!("{name}: {error}"))?;
        if PICTURES.contains(&name.as_str()) {
            let approved = format!("looks/word/{name}.png");
            let problem = Image::of_pages(&pdf)?.approve(Path::new(&approved), &made());
            wrong.extend(problem.err().map(|problem| format!("word: {problem}")));
        }
        let pages = Pages::read(&pdf)?;
        let lost = lost(
            &fs::read(folder.join(format!("{name}.docx")))?,
            &pages.texts,
        )?;
        if !lost.is_empty() {
            wrong.push(format!("{name}: has no {lost:?}"));
        }
        let found = pages.wrong;
        wrong.extend(found.into_iter().map(|what| format!("{name}: {what}")));
    }
    leave_out_meant(&mut wrong);
    result(&wrong)
}

/// Where pictures that differ go.
fn made() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("cases/looks")
}

/// The letters of a Word file's text that are not on its pages as often.
fn lost(word: &[u8], pages: &[String]) -> Result<String> {
    let mut left = BTreeMap::<char, usize>::new();
    for letter in pages.iter().flat_map(|page| page.chars()) {
        *left.entry(letter).or_default() += 1;
    }
    let mut text = String::new();
    ZipArchive::new(Cursor::new(word))?
        .by_name("word/document.xml")?
        .read_to_string(&mut text)?;
    let mut is_text = false;
    let mut lost = String::new();
    let mut reader = Reader::from_str(&text);
    loop {
        match reader.read_event()? {
            Event::Start(tag) => is_text = tag.name().as_ref() == "w:t",
            Event::Text(own) if is_text => {
                for letter in own.chars().filter(char::is_ascii_alphanumeric) {
                    match left.get_mut(&letter) {
                        Some(count) if *count > 0 => *count -= 1,
                        _ => lost.push(letter),
                    }
                }
            }
            Event::End(_) => is_text = false,
            Event::Eof => return Ok(lost),
            _ => {}
        }
    }
}

fn kept() -> Result<PathBuf> {
    Ok(env::var_os("MD_EXPORT_KEEP")
        .ok_or("MD_EXPORT_KEEP is not set")?
        .into())
}

/// The files with this ending, without it.
fn names(folder: &Path, ending: &str) -> Result<Vec<String>> {
    let mut names = vec![];
    for entry in fs::read_dir(folder)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        names.extend(name.strip_suffix(ending).map(Into::into));
    }
    names.sort();
    Ok(names)
}

/// What a PDF must have for the standard for accessible ones, PDF/UA-1, and ours do not, by the page and the rule.
const NOT_ACCESSIBLE: [(&str, &str); 7] = [
    // Typst marks the header of a table that is there again on the next page as decoration, with the links in it.
    ("corpus-footnote-in-header", "7.18.5-1"),
    ("corpus-footnote-long-in-header", "7.18.5-1"),
    ("designs-bold", "7.18.5-1"),
    ("designs-swiss", "7.18.5-1"),
    // They have letters that no font has, which we warn of.
    ("corpus-mermaid-other-scripts", "7.21.7-1"),
    ("corpus-no-font", "7.21.7-1"),
    ("corpus-no-font", "7.21.8-1"),
];

/// What no file of ours has to follow.
const NOT_OURS: [&str; 3] = [
    // Only a file that says it follows the standard has these: a mark that says so, and one to show its title.
    "5-1", "7.1-10", // The levels of headings are those that the author gave them.
    "7.4.2-1",
];
const NEEDS_TITLE: &str = "7.1-9";

#[test]
#[ignore = "needs a container and files: use `mise run test-looks`"]
fn accessible_pdf() -> Result {
    let folder = kept()?.canonicalize()?;
    let mut wrong = vec![];
    let checked = broken_rules(&folder)?;
    let names = names(&folder, ".pdf")?;
    assert_eq!(checked.len(), names.len(), "not all files were checked");
    for (name, rules) in checked {
        // HTML must have one, so this is there if the document has none, nor a heading.
        let page = fs::read_to_string(folder.join(format!("{name}.html")))?;
        let has_title = !page.contains("<title>Document</title>");
        for (rule, what) in rules {
            let is_meant = |(page, meant): &(&str, &str)| *page == name && *meant == rule;
            let is_meant = NOT_OURS.contains(&rule.as_str())
                || NOT_ACCESSIBLE.iter().any(is_meant)
                || rule == NEEDS_TITLE && !has_title;
            if !is_meant {
                let what: String = what.chars().take(200).collect();
                wrong.push(format!("{name}: {rule}: {what}"));
            }
        }
    }
    result(&wrong)
}

#[test]
#[ignore = "needs a container and files: use `mise run test-looks`"]
fn a_pdf_without_tags_is_found() -> Result {
    let folder = tempfile::tempdir()?;
    let mut pdf = Document::load(kept()?.join("corpus-lists.pdf"))?;
    let catalog = pdf.catalog_mut()?;
    for key in [&b"StructTreeRoot"[..], b"MarkInfo"] {
        catalog.remove(key).ok_or("had no tags")?;
    }
    pdf.save(folder.path().join("a.pdf"))?;
    let found = broken_rules(&folder.path().canonicalize()?)?;
    let is_found = found["a"]
        .iter()
        .any(|(rule, _)| rule.starts_with("7.1-") && !NOT_OURS.contains(&rule.as_str()));
    assert!(is_found, "{found:?}");
    Ok(())
}

/// For each PDF of a folder, the rules it breaks, with what they say.
fn broken_rules(folder: &Path) -> Result<BTreeMap<String, Vec<(String, String)>>> {
    let output = container()?
        .args(["--user", "0", "--volume"])
        .arg(format!("{}:/data:ro", folder.display()))
        .arg(image("pdf")?)
        .args(["--flavour", "ua1", "--format", "json", "/data"])
        .output()?;
    // It fails if any file breaks a rule.
    let report: Value = serde_json::from_slice(&output.stdout).map_err(|_| described(&output))?;
    let jobs = report["report"]["jobs"].as_array().ok_or("no files")?;
    let mut all = BTreeMap::new();
    for job in jobs {
        let path = job["itemDetails"]["name"].as_str().ok_or("no name")?;
        let name = Path::new(path).file_stem().ok_or("no name")?;
        let results = job["validationResult"]
            .as_array()
            .ok_or_else(|| format!("{path} was not checked: {job}"))?;
        let rules = results
            .iter()
            .filter_map(|result| result["details"]["ruleSummaries"].as_array())
            .flatten()
            .filter(|rule| rule["ruleStatus"] == "FAILED")
            .map(|rule| {
                let what = rule["description"].as_str().unwrap_or_default();
                let clause = rule["clause"].as_str().unwrap_or_default();
                (format!("{clause}-{}", rule["testNumber"]), what.to_owned())
            });
        all.insert(name.to_string_lossy().into_owned(), rules.collect());
    }
    Ok(all)
}
