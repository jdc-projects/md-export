//! How pages look in a real browser, which only a container has everywhere in the same version. `mise run test-looks` makes the
//! pages of the corpus and the designs first.

use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs::{self, File},
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use md_export_tests::{Image, Pages, described};
use pdf_extract::Document;
use quick_xml::{Reader, events::Event};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::{ZipArchive, ZipWriter, result::ZipError, write::SimpleFileOptions};

#[path = "looks/word_format.rs"]
mod word_format;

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
/// One with page breaks and pages on their side, and which of its pages are so.
const PAGES: (&str, [bool; 4]) = ("corpus-pages", [false, true, true, false]);
const SCREEN: u32 = 1000;
const TELEPHONE: u32 = 400;

/// What is as it should be, by the page and what is said of it.
type Meant = [(&'static str, &'static str)];
const MEANT_IN_HTML: &Meant = &[
    // More than a telephone has room for, however little each quote takes.
    ("corpus-mermaid-deepest-400-", "pixels wide"),
];
const MEANT_IN_WORD: &Meant = &[
    // LibreOffice takes the arrow from another font, and leaves too little room for it.
    ("corpus-emoji: ", "is on \"⇒\""),
    // A keycap is a picture.
    ("corpus-emoji: ", "has no \"1\\u{fe0f}\\u{20e3},\""),
    // The number of the page is in the middle of it.
    (
        "corpus-long-blocks: ",
        "has no \"a-long-word-of-a-paragraph-95\"",
    ),
    // The file is right, but LibreOffice's PDF does not say a letter with the same mark twice as it is there.
    (
        "corpus-marks-between-directions: ",
        "has no \"and\" after \"x\\u{323}\\u{323}\"",
    ),
    // Nor one with a joiner, and it puts letters of a font without them on each other.
    (
        "corpus-letters-of-several-marks: ",
        "has no \"and\" after \"a\\u{200d}\\u{301}x\\u{301}\"",
    ),
    (
        "corpus-letters-of-several-marks: ",
        "is on \"\u{fb2c}\\u{5b8}\"",
    ),
    // Nor one that is turned around.
    ("corpus-direction-forced: ", "has no"),
    // It draws pictures of keycaps, and vowels on signs, several times.
    ("corpus-right-to-left-once", "is on"),
    // Cells side by side go on to the next page.
    ("designs-options-tight: ", "has no \"here\" after \"And\""),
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
    /// Where it goes as a PDF that the browser prints, if anywhere.
    printed: Option<String>,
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
                printed: (name == PAGES.0 && !dark && width == SCREEN)
                    .then(|| format!("{name}-printed.pdf")),
                name: view,
                page: format!("{name}.html"),
                width,
                dark,
            });
        }
    }
    let mut wrong = seen(&folder, &views)?;
    leave_out_meant(MEANT_IN_HTML, &mut wrong);
    wrong.extend(wrong_pages(
        &folder.join(format!("{}-printed.pdf", PAGES.0)),
    )?);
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

/// What is wrong with the number of pages in a PDF of `PAGES`, or with how they are turned.
fn wrong_pages(pdf: &Path) -> Result<Option<String>> {
    let pages = Pages::read(&fs::read(pdf)?)?.are_sideways;
    let is_right = pages == PAGES.1;
    Ok((!is_right).then(|| format!("{}: pages on their side: {pages:?}", pdf.display())))
}

/// Takes out what is meant, and adds what was meant but is no longer there.
fn leave_out_meant(meant: &Meant, wrong: &mut Vec<String>) {
    for (page, what) in meant {
        let count = wrong.len();
        wrong.retain(|found| !(found.starts_with(page) && found.contains(what)));
        if wrong.len() == count {
            wrong.push(format!(
                "no longer so, so take it off the list: {page}{what}"
            ));
        }
    }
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
            printed: None,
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

/// Runs one without a network.
fn container() -> Result<Command> {
    container_on("none")
}

/// Runs one with Podman, or else Docker.
fn container_on(network: &str) -> Result<Command> {
    for name in ["podman", "docker"] {
        if Command::new(name)
            .arg("info")
            .output()
            .is_ok_and(|output| output.status.success())
        {
            let mut command = Command::new(name);
            command.args(["run", "--rm", "--init", "--network", network]);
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
    let mut wrong = laid_out(&folder)?;
    leave_out_meant(MEANT_IN_WORD, &mut wrong);
    wrong.extend(wrong_pages(&folder.join(format!("word/{}.pdf", PAGES.0)))?);
    for name in PICTURES {
        let pdf = fs::read(folder.join(format!("word/{name}.pdf")))?;
        let approved = format!("looks/word/{name}.png");
        let problem = Image::of_pages(&pdf)?.approve(Path::new(&approved), &made());
        wrong.extend(problem.err().map(|problem| format!("word: {problem}")));
    }
    result(&wrong)
}

/// Makes a PDF in `word` of each Word file of a folder, and says what is wrong with them, after their names.
fn laid_out(folder: &Path) -> Result<Vec<String>> {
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
    for name in names(folder, ".docx")? {
        let pdf =
            fs::read(to.join(format!("{name}.pdf"))).map_err(|error| format!("{name}: {error}"))?;
        let pages = Pages::read(&pdf)?;
        let lost = lost(
            &fs::read(folder.join(format!("{name}.docx")))?,
            &pages.texts,
        )?;
        wrong.extend(lost.map(|word| format!("{name}: has no {word}")));
        wrong.extend(pages.wrong.iter().map(|what| format!("{name}: {what}")));
    }
    Ok(wrong)
}

#[test]
#[ignore = "needs a container: use `mise run test-looks`"]
fn mistakes_in_word_are_found() -> Result {
    let folder = tempfile::tempdir()?;
    for (name, body, _) in MISTAKES_IN_WORD {
        write_word(folder.path(), name, body)?;
    }
    let wrong = laid_out(&folder.path().canonicalize()?)?;
    for (name, _, expected) in MISTAKES_IN_WORD {
        let of_file: Vec<_> = wrong.iter().filter(|what| what.starts_with(name)).collect();
        assert_eq!(
            of_file.is_empty(),
            expected.is_empty(),
            "{name}: {of_file:?}"
        );
        assert!(
            of_file.iter().all(|what| what.contains(expected)),
            "{of_file:?}"
        );
    }
    Ok(())
}

/// A Word file with only this in it.
fn write_word(folder: &Path, name: &str, body: &str) -> Result {
    let mut file = ZipWriter::new(File::create(folder.join(format!("{name}.docx")))?);
    let document = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml"><w:body>{body}</w:body></w:document>"#
    );
    for (path, text) in [
        ("[Content_Types].xml", TYPES),
        ("_rels/.rels", LINKS),
        ("word/document.xml", &document),
    ] {
        file.start_file(path, SimpleFileOptions::default())?;
        file.write_all(text.as_bytes())?;
    }
    file.finish()?;
    Ok(())
}

const TYPES: &str = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
const LINKS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="a" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

const MISTAKES_IN_WORD: [(&str, &str, &str); 4] = [
    (
        "nothing",
        "<w:p><w:r><w:t>One</w:t></w:r></w:p><w:p><w:r><w:t>Two</w:t></w:r></w:p>",
        "",
    ),
    (
        "on",
        r#"<w:p><w:pPr><w:spacing w:line="60" w:lineRule="exact"/></w:pPr><w:r><w:t>One</w:t><w:br/><w:t>Two</w:t></w:r></w:p>"#,
        "is on",
    ),
    (
        "under",
        r##"<w:p><w:r><w:t>One</w:t></w:r><w:r><w:pict><v:rect style="position:absolute;margin-left:0;margin-top:0;width:90pt;height:40pt;z-index:1" fillcolor="#ffe0c0" stroked="f"/></w:pict></w:r></w:p>"##,
        "is under something",
    ),
    (
        "lost",
        "<w:p><w:r><w:t>One </w:t></w:r><w:r><w:rPr><w:vanish/></w:rPr><w:t>two</w:t></w:r><w:r><w:t> three</w:t></w:r></w:p>",
        "has no \"two\" after \"One\"",
    ),
];

/// Where pictures that differ go.
fn made() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("cases/looks")
}

/// The first word of a Word file, or of a note in it, that is not on its pages after those before it.
fn lost(word: &[u8], pages: &[String]) -> Result<Option<String>> {
    let pages: String = pages.iter().flat_map(|page| letters(page)).collect();
    let mut file = ZipArchive::new(Cursor::new(word))?;
    for part in ["word/document.xml", "word/footnotes.xml"] {
        let mut text = String::new();
        match file.by_name(part) {
            Ok(mut part) => part.read_to_string(&mut text)?,
            Err(ZipError::FileNotFound) => continue,
            Err(error) => return Err(error.into()),
        };
        let lost = texts(&text)?.iter().find_map(|text| lost_of(text, &pages));
        if lost.is_some() {
            return Ok(lost);
        }
    }
    Ok(None)
}

fn lost_of(text: &str, mut pages: &str) -> Option<String> {
    let mut before = "";
    for word in text.split_whitespace() {
        let own: String = letters(word).collect();
        let Some(at) = pages.find(&own) else {
            return Some(format!("{word:?} after {before:?}"));
        };
        pages = &pages[at + own.len()..];
        before = word;
    }
    None
}

/// Those that are in all fonts and written from left to right.
fn letters(text: &str) -> impl Iterator<Item = char> {
    text.chars().filter(char::is_ascii_alphanumeric)
}

/// The text of the document, or of each note.
fn texts(xml: &str) -> Result<Vec<String>> {
    let mut all = vec![String::new()];
    let mut is_text = false;
    let mut reader = Reader::from_str(xml);
    loop {
        let event = reader.read_event()?;
        let last = all.last_mut().ok_or("no text")?;
        match event {
            Event::Start(tag) => match tag.name().as_ref() {
                "w:t" => is_text = true,
                "w:p" => last.push(' '),
                "w:footnote" => all.push(String::new()),
                _ => {}
            },
            Event::Empty(tag) if matches!(tag.name().as_ref(), "w:tab" | "w:br") => last.push(' '),
            Event::Text(own) if is_text => last.push_str(&own),
            Event::End(_) => is_text = false,
            Event::Eof => return Ok(all),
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
const MEANT_IN_PDF: &Meant = &[
    // Typst marks the header of a table that is there again on the next page as decoration, with the links in it.
    ("corpus-footnote-in-header: ", "7.18.5-1: "),
    ("corpus-footnote-long-in-header: ", "7.18.5-1: "),
    ("designs-bold: ", "7.18.5-1: "),
    ("designs-swiss: ", "7.18.5-1: "),
];

/// They have letters that we have no font for, so what the rules for fonts say of them depends on the computer.
const OTHER_FONTS: [&str; 3] = [
    "corpus-mermaid-other-scripts",
    "corpus-other-scripts",
    "corpus-no-font",
];
const ON_FONTS: &str = "7.21.";

/// What no file of ours has to follow.
const NOT_OURS: [&str; 3] = [
    "5-1",     // a mark that it follows the standard
    "7.1-10",  // to show the title in place of the name, which comes with that mark
    "7.4.2-1", // the levels of headings, which are the author's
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
            let is_meant = NOT_OURS.contains(&rule.as_str())
                || rule.starts_with(ON_FONTS) && OTHER_FONTS.contains(&name.as_str())
                || rule == NEEDS_TITLE && !has_title;
            if !is_meant {
                let what: String = what.chars().take(200).collect();
                wrong.push(format!("{name}: {rule}: {what}"));
            }
        }
    }
    leave_out_meant(MEANT_IN_PDF, &mut wrong);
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
