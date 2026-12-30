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
use quick_xml::{Reader, events::Event};
use serde::{Deserialize, Serialize};
use zip::{ZipArchive, ZipWriter, result::ZipError, write::SimpleFileOptions};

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
    leave_out_meant(MEANT_IN_HTML, &mut wrong);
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
    let mut wrong = laid_out(&folder)?;
    leave_out_meant(MEANT_IN_WORD, &mut wrong);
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
        let mut file = ZipWriter::new(File::create(folder.path().join(format!("{name}.docx")))?);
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
