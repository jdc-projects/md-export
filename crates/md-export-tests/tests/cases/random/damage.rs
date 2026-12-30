//! Makes documents that nobody would write, from the pages of the corpus.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
};

use proptest::{
    collection::vec,
    prelude::*,
    sample::{Index, select},
};

use crate::Result;

/// What parsers trip over.
const PARTS: [&str; 34] = [
    "```",
    "~~~",
    "`",
    "$$",
    "$",
    "|",
    "| - |\n",
    "> ",
    "- ",
    "1. ",
    "\t",
    "    ",
    "\n",
    "\n\n",
    "\r",
    "\r\n",
    "\0",
    "\u{feff}",
    "\u{202e}",
    "[^1]",
    "[^1]: ",
    "[!NOTE]",
    "](",
    "![](",
    "[",
    "<",
    "</",
    "<div>",
    "</div>",
    "<table><tr>",
    "<!--",
    "&#0;",
    "---\n",
    "\\",
];
/// Longer ones only make it slow.
const LONGEST: usize = 6000;

#[derive(Clone, Debug)]
pub(super) enum Damage {
    Cut(Index, usize),
    Copy(Index, usize, Index),
    Insert(Index, &'static str),
}

/// The pages of the corpus without diagrams, as a mistake in one is an error, and rightly so.
pub(super) fn pages(cases: &Path) -> Result<Vec<String>> {
    let mut found = vec![];
    for suite in ["corpus", "designs"] {
        for case in fs::read_dir(cases.join(suite))? {
            let path = case?.path();
            let path = if path.is_dir() {
                path.join("page.md")
            } else {
                path
            };
            if path.extension() != Some("md".as_ref()) || !path.exists() {
                continue;
            }
            let text = fs::read_to_string(path)?;
            if text.len() < LONGEST && !text.contains("mermaid") {
                found.push(text);
            }
        }
    }
    found.sort(); // directories have their own order on each system
    Ok(found)
}

/// So that a new page changes only a few of the documents that a seed gives.
fn page_of(pages: &[String], number: u64) -> &str {
    let rank = |page: &&String| {
        let mut hasher = DefaultHasher::new();
        (number, page).hash(&mut hasher);
        hasher.finish()
    };
    pages.iter().min_by_key(rank).map_or("", String::as_str)
}

pub(super) fn document(pages: Vec<String>) -> impl Strategy<Value = String> {
    let damage = prop_oneof![
        2 => (any::<Index>(), 1..80_usize).prop_map(|(at, length)| Damage::Cut(at, length)),
        1 => (any::<Index>(), 1..200_usize, any::<Index>()).prop_map(|(at, length, to)| Damage::Copy(at, length, to)),
        4 => (any::<Index>(), select(PARTS.to_vec())).prop_map(|(at, part)| Damage::Insert(at, part)),
    ];
    (any::<u64>(), vec(damage, 1..12)).prop_map(move |(number, damages)| {
        let page = page_of(&pages, number);
        let mut text: Vec<char> = page.chars().collect();
        for damage in &damages {
            damage.apply(&mut text);
        }
        text.into_iter().collect()
    })
}

impl Damage {
    fn apply(&self, text: &mut Vec<char>) {
        let range = |at: &Index, length: usize, text: &[char]| {
            let start = at.index(text.len() + 1);
            start..(start + length).min(text.len())
        };
        match self {
            Self::Cut(at, length) => drop(text.drain(range(at, *length, text))),
            Self::Copy(at, length, to) => {
                let part = text[range(at, *length, text)].to_vec();
                let to = to.index(text.len() + 1);
                text.splice(to..to, part);
            }
            Self::Insert(at, part) => {
                let at = at.index(text.len() + 1);
                text.splice(at..at, part.chars());
            }
        }
    }
}
