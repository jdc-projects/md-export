//! How pages look in a real browser, which only a container has everywhere in the same version. `mise run test-looks` makes the
//! pages of the corpus and the designs first.

use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use md_export_tests::{Image, described};
use serde::{Deserialize, Serialize};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// Those that people look at, of which each has a picture on a screen and one on a telephone.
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
const MEANT: [(&str, &str); 1] = [
    // More than a telephone has room for, however little each quote takes.
    ("corpus-mermaid-deepest-400-", "pixels wide"),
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
    let folder = PathBuf::from(env::var_os("MD_EXPORT_KEEP").ok_or("MD_EXPORT_KEEP is not set")?);
    let mut views = vec![];
    for entry in fs::read_dir(&folder)? {
        let page = entry?.file_name().to_string_lossy().into_owned();
        let Some(name) = page.strip_suffix(".html") else {
            continue;
        };
        for (width, dark) in [
            (SCREEN, false),
            (SCREEN, true),
            (TELEPHONE, false),
            (TELEPHONE, true),
        ] {
            let shade = if dark { "dark" } else { "light" };
            let view = format!("{name}-{width}-{shade}");
            let has_picture = PICTURES.contains(&name) && dark == (width == TELEPHONE);
            views.push(View {
                picture: has_picture.then(|| format!("{view}.png")),
                name: view,
                page: page.clone(),
                width,
                dark,
            });
        }
    }
    let mut wrong = seen(&folder, &views)?;
    for (page, what) in MEANT {
        let before = wrong.len();
        wrong.retain(|found| !(found.starts_with(page) && found.contains(what)));
        assert!(wrong.len() < before, "{page} no longer has {what}");
    }
    let approved = Path::new("looks/html");
    let made = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cases/looks");
    let pictures: Vec<_> = views
        .iter()
        .filter_map(|view| view.picture.as_ref())
        .collect();
    assert_eq!(pictures.len(), 2 * PICTURES.len(), "a page is missing");
    for name in pictures {
        let image = Image::read(&fs::read(folder.join(name))?)?;
        if let Err(problem) = image.approve(&approved.join(name), &made) {
            wrong.push(problem.to_string());
        }
    }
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
        .args([
            "run",
            "--rm",
            "--init",
            "--network",
            "none",
            "--ipc",
            "host",
        ])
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

/// Podman, or else Docker.
fn container() -> Result<Command> {
    for name in ["podman", "docker"] {
        if Command::new(name)
            .arg("info")
            .output()
            .is_ok_and(|output| output.status.success())
        {
            return Ok(Command::new(name));
        }
    }
    Err("needs Podman or Docker, and that it is running".into())
}
