//! Compares what Word is told with an approved text, as no other test looks at each size, colour and distance.

use std::{fmt::Write, path::Path};

use super::Word;
use crate::{Result, approved::compare};

const NAME: &str = "approved-word.xml";
/// Each starts a line, so that a change shows where it is.
const STARTS: [&str; 12] = [
    "<w:abstractNum ",
    "<w:docDefaults>",
    "<w:footnote ",
    "<w:lvl ",
    "<w:num ",
    "<w:p>",
    "<w:sectPr",
    "<w:style ",
    "<w:tbl>",
    "<w:tblStylePr ",
    "<w:tc>",
    "<w:tr>",
];

/// Compares it with the one beside the case, or replaces that if it differs and `MD_EXPORT_APPROVE` is set.
pub(crate) fn approve(data: &[u8], parts: &[String], source: &Path) -> Result<()> {
    if parts.is_empty() {
        return Ok(());
    }
    let made = in_lines(&Word::read(data)?, parts);
    if made.is_empty() {
        return Err(format!("the Word file has no part that starts with any of {parts:?}").into());
    }
    compare(&made, NAME, source)
}

/// The parts whose names start with one of these, such as `header` for `word/header1.xml`, each under its name.
fn in_lines(word: &Word, parts: &[String]) -> String {
    let mut all = String::new();
    for (name, text) in &word.texts {
        let short = name.strip_prefix("word/").unwrap_or(name);
        if parts.iter().any(|part| short.starts_with(part)) {
            let lines = STARTS.iter().fold(text.trim().to_owned(), |text, start| {
                text.replace(start, &format!("\n{start}"))
            });
            let _ = write!(all, "{name}\n{}\n\n", lines.trim());
        }
    }
    all
}
