//! Compares what was made with an approved text beside the case, for what no other test looks at.

use std::{env, fmt::Write, fs, path::Path};

use base64::{Engine, prelude::BASE64_STANDARD};

use crate::{Result, look};

const PAGE: &str = "approved-page.html";

/// Compares it with the file of this name, or replaces that if it differs and `MD_EXPORT_APPROVE` is set.
pub(crate) fn compare(made: &str, name: &str, source: &Path) -> Result<()> {
    let approved = source.join(name);
    let before = fs::read_to_string(&approved).unwrap_or_default();
    if made == before {
        return Ok(());
    }
    if env::var_os("MD_EXPORT_APPROVE").is_some() {
        return Ok(fs::write(approved, made)?);
    }
    let folder = look::made(source);
    fs::create_dir_all(&folder)?;
    fs::write(folder.join(name), made)?;
    let other = made.lines().zip(before.lines()).find(|(a, b)| a != b);
    let (now, before) = other.unwrap_or(("more or fewer lines", "the approved ones"));
    let folder = folder.display();
    Err(format!("not as approved: see {name} in {folder}\n{now}\ninstead of\n{before}").into())
}

/// Compares what a page has in `<main>`, with each drawing as the text that it is. How the page looks is not in it.
pub(crate) fn compare_page(page: &str, source: &Path) -> Result<()> {
    let (_, main) = page.split_once("<main>").ok_or("a page without <main>")?;
    let (main, _) = main.rsplit_once("</main>").ok_or("<main> does not end")?;
    let mut made = String::new();
    let mut parts = main.trim().split("src=\"data:");
    made.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let (data, rest) = part.split_once('"').ok_or("a picture does not end")?;
        let (kind, data) = data.split_once(',').ok_or("a picture without data")?;
        if kind == "image/svg+xml;base64" {
            let drawing = String::from_utf8(BASE64_STANDARD.decode(data)?)?;
            let drawing = without_data(&drawing).replace("><", ">\n<");
            write!(made, "src=\"\n{}\n\"{rest}", drawing.trim())?;
        } else {
            write!(made, "src=\"{kind}\"{rest}")?;
        }
    }
    made.push('\n');
    compare(&made, PAGE, source)
}

/// Fonts and pictures in a drawing are too long to read.
fn without_data(drawing: &str) -> String {
    let mut parts = drawing.split(";base64,");
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |all, part| {
        let end = part.find(['"', ')', '\'']).unwrap_or(part.len());
        all + ";base64,…" + &part[end..]
    })
}
