//! Checks that a document says the same in every format.

mod html;
mod pdf;
mod source;
mod word;

use std::collections::BTreeMap;

use crate::{Result, pdf::squeeze};

/// What a document, or a footnote in it, says, without how it looks.
#[derive(Default)]
struct Content {
    /// All of its text, without whitespace, as formats break lines in other places.
    text: String,
    headings: Vec<String>,
    items: Vec<Item>,
    cells: Vec<String>,
    links: Vec<Link>,
    /// Where in the text each place is that a link can lead to.
    places: BTreeMap<String, usize>,
    /// The alternative text of each.
    pictures: Vec<String>,
    /// Sorted, as they come in the order of the text, or of the notes.
    notes: Vec<Content>,
}

/// Of a list.
struct Item {
    depth: usize,
    at: usize,
}

struct Link {
    /// With `#` before it for a place in the document.
    target: String,
    to: usize,
    text: String,
}

enum Part {
    Heading(usize),
    Cell,
    Link(String),
    /// A footnote, which is somewhere else in each format.
    Note,
}

/// Collects the content of a file, in the order in which it is read.
#[derive(Default)]
struct Reader {
    found: Content,
    open: Vec<(Part, usize)>,
    /// What is around each note that is being read.
    around: Vec<Content>,
}

impl Reader {
    fn text(&mut self, text: &str) {
        self.found.text.push_str(&squeeze(text));
    }

    /// A title is only shown by some formats.
    fn picture(&mut self, alt: &str, title: &str) {
        let title = if title.is_empty() {
            String::new()
        } else {
            format!(", titled {title:?}")
        };
        self.found.pictures.push(squeeze(alt) + &title);
    }

    fn tick(&mut self, is_done: bool) {
        self.text(if is_done { "☑" } else { "☐" });
    }

    fn item(&mut self, depth: usize) {
        let at = self.found.text.len();
        self.found.items.push(Item { depth, at });
    }

    fn place(&mut self, name: &str) {
        self.found.places.insert(name.into(), self.found.text.len());
    }

    fn start(&mut self, part: Part) {
        if matches!(part, Part::Note) {
            self.around.push(std::mem::take(&mut self.found));
        }
        self.open.push((part, self.found.text.len()));
    }

    fn end(&mut self) -> Result<()> {
        let (mut part, from) = self.open.pop().ok_or("an end without a start")?;
        if let Part::Link(target) = &mut part
            && target.matches('/').count() == 3
            && target.ends_with('/')
        {
            target.pop(); // `https://example.com/` is `https://example.com`
        }
        if matches!(part, Part::Note) {
            let around = self.around.pop().ok_or("a note without a start")?;
            let mut note = std::mem::replace(&mut self.found, around);
            self.found.notes.append(&mut note.notes); // a note in a note is one of the document's too
            self.found.notes.push(note);
            return Ok(());
        }
        let found = &mut self.found;
        let text = found.text[from..].to_owned();
        let to = found.text.len();
        match part {
            Part::Heading(level) => found.headings.push(format!("{level} {text}")),
            Part::Cell => found.cells.push(text),
            Part::Link(target) => {
                let last = found.links.last_mut();
                // Formats split links where the style changes.
                match last.filter(|last| last.target == target && last.to == from) {
                    Some(last) => {
                        last.to = to;
                        last.text.push_str(&text);
                    }
                    None => found.links.push(Link { target, to, text }),
                }
            }
            Part::Note => {}
        }
        Ok(())
    }

    fn finish(mut self) -> Content {
        self.found.notes.sort_by(|a, b| a.text.cmp(&b.text));
        self.found
    }
}

impl Content {
    fn after(&self, at: usize) -> String {
        let after = self.text.get(at..).unwrap_or_default();
        format!("{:?}", after.chars().take(20).collect::<String>())
    }

    /// What is at a place, in the document or a note.
    fn at_place(&self, name: &str) -> Option<String> {
        let own = self.places.get(name).map(|at| self.after(*at));
        own.or_else(|| self.notes.iter().find_map(|note| note.at_place(name)))
    }

    /// Everything, as lines to compare. A link's place is told by what is there, as formats name places in their own ways:
    /// `at_place` gives it.
    fn facts(&self, at_place: &dyn Fn(&str) -> Option<String>) -> [(&'static str, Vec<String>); 5] {
        let links = self.links.iter().map(|link| {
            let target = match link.target.strip_prefix('#') {
                Some(name) => at_place(name)
                    .map_or(format!("{name}, which is not there"), |after| {
                        format!("the place before {after}")
                    }),
                None => link.target.clone(),
            };
            format!("{:?} to {target}", link.text)
        });
        let items = self.items.iter().map(|item| {
            let Item { depth, at } = item;
            format!("{} at {at}, in {depth} lists", self.after(*at))
        });
        [
            ("headings", self.headings.clone()),
            ("items", items.collect()),
            ("cells", self.cells.clone()),
            ("links", links.collect()),
            ("pictures", self.pictures.clone()),
        ]
    }
}

/// Differences that are meant, by case, and what they start with.
const MEANT: [(&str, &str); 4] = [
    // The option `contents` is only for HTML.
    ("cover-contents", ""),
    // Its lines are a table of contents that Word's own could not hold, so they are paragraphs there.
    ("contents-odd", "Word: items:"),
    // The title is a caption in Word, a tooltip in HTML and not in PDF: https://github.com/jdc-projects/md-export/issues/239
    ("picture-title", ""),
    // Word has no list without a mark before its items.
    ("boxes", "Word: items:"),
];

/// Warnings about the fonts that a format draws with, which others leave to the program that shows them.
const OF_FONTS: [&str; 2] = [
    "drawn with fonts from this computer",
    "drawn as boxes, as no font has them",
];

/// The same document in each format.
pub(crate) struct Files<'a> {
    pub(crate) html: (&'a str, &'a str),
    /// And what the formats warned about.
    pub(crate) pdf: (&'a [u8], &'a str),
    pub(crate) word: (&'a [u8], &'a str),
    /// The warnings of the image, if there is one.
    pub(crate) png: Option<&'a str>,
}

/// Whether something about a case is as it should be.
pub(crate) fn is_meant(case: &str, what: &str) -> bool {
    MEANT
        .iter()
        .any(|(name, start)| *name == case && what.starts_with(start))
}

/// Each difference between the formats.
pub(crate) fn differences(files: &Files) -> Result<Vec<String>> {
    let html = html::read(files.html.0)?;
    let pdf = pdf::read(files.pdf.0)?;
    let word = word::read(files.word.0)?;
    let mut found = vec![];
    let in_html = |name: &str| html.at_place(name);
    // PDFs have the same names for places as HTML.
    compare("PDF", (&html, &in_html), (&pdf, &in_html), &mut found);
    let in_word = |name: &str| word.at_place(name);
    compare("Word", (&html, &in_html), (&word, &in_word), &mut found);
    let of_content = |text: &str| -> Vec<String> {
        let lines = text
            .lines()
            .filter(|line| !OF_FONTS.iter().any(|part| line.contains(part)));
        lines
            .filter(|line| !line.is_empty())
            .map(Into::into)
            .collect()
    };
    let here = of_content(files.html.1);
    for (name, there) in [
        ("PDF", Some(files.pdf.1)),
        ("Word", Some(files.word.1)),
        ("PNG", files.png),
    ] {
        let there = there.map(of_content).filter(|there| *there != here);
        found.extend(
            there.map(|there| format!("{name}: warnings: {there:#?}, but in HTML {here:#?}")),
        );
    }
    Ok(found)
}

/// The words of a document in Markdown that are not in the page made from it, with its pictures and warnings.
pub(crate) fn lost(source: &str, page: &str, warnings: &str) -> Result<Vec<String>> {
    let shown = html::all_words(page)? + &squeeze(warnings).to_lowercase();
    let words = source::words(source, warnings).into_iter();
    Ok(words
        .filter(|word| !shown.contains(&word.to_lowercase()))
        .collect())
}

type Side<'a> = (&'a Content, &'a dyn Fn(&str) -> Option<String>);

fn compare(name: &str, html: Side, other: Side, found: &mut Vec<String>) {
    let ((here, here_at), (there, there_at)) = (html, other);
    let text = text_difference(&here.text, &there.text);
    found.extend(text.map(|what| format!("{name}: {what}")));
    let there_facts = there.facts(there_at);
    for ((what, here), (_, there)) in here.facts(here_at).iter().zip(&there_facts) {
        let count = here.len().max(there.len());
        let differs = (0..count).find(|index| here.get(*index) != there.get(*index));
        if let Some(index) = differs {
            let show = |all: &[String]| all.get(index).map_or("nothing".into(), Clone::clone);
            let (here, there) = (show(here), show(there));
            found.push(format!("{name}: {what}: {there}, but in HTML {here}"));
        }
    }
    let (here_count, there_count) = (here.notes.len(), there.notes.len());
    if here_count != there_count {
        found.push(format!(
            "{name}: {there_count} notes, but in HTML {here_count}"
        ));
    }
    for (here, there) in here.notes.iter().zip(&there.notes) {
        compare(name, (here, here_at), (there, there_at), found);
    }
}

fn text_difference(here: &str, there: &str) -> Option<String> {
    // A PDF has the shapes of letters: a line from right to left is in the order in which it is drawn.
    let sorted = |text: &str| {
        let mut letters: Vec<_> = text.chars().collect();
        letters.sort_unstable();
        letters
    };
    if here.chars().any(is_right_to_left) && sorted(here) == sorted(there) {
        return None;
    }
    // And no letter for a shape that no font has.
    let is_same = |(a, b): &(char, char)| a == b || *b == char::REPLACEMENT_CHARACTER;
    let same = here.chars().zip(there.chars()).take_while(is_same).count();
    if same == here.chars().count() && same == there.chars().count() {
        return None;
    }
    let near = |text: &str| -> String {
        let near = text.chars().skip(same.saturating_sub(15));
        near.take(60).collect()
    };
    let (here, there) = (near(here), near(there));
    Some(format!("text: {there:?}, but in HTML {here:?}"))
}

fn is_right_to_left(character: char) -> bool {
    matches!(character, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}')
        && !character.is_numeric()
}
