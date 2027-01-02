//! Checks that a document says the same in every format.

mod html;
mod order;
mod pdf;
mod source;
mod word;

use std::collections::{BTreeMap, BTreeSet};

use percent_encoding::percent_decode_str;
use unicode_normalization::{UnicodeNormalization, char::canonical_combining_class};
use url::Url;

use self::order::{Anew, Expected, Spelled};
use crate::{Result, pdf::squeeze};

/// What a document, or a footnote in it, says, without how it looks.
#[derive(Default)]
struct Content {
    /// All of its text, without whitespace, as formats break lines in other places.
    text: String,
    headings: Vec<String>,
    items: Vec<Item>,
    cells: Vec<String>,
    /// How many there are in its tables.
    rows: usize,
    links: Vec<Link>,
    /// Where in the text each place is that a link can lead to.
    places: BTreeMap<String, usize>,
    /// The alternative text of each.
    pictures: Vec<(String, usize)>,
    /// The number of each note that the text refers to, and where.
    references: Vec<(String, usize)>,
    /// By number.
    notes: Vec<Content>,
    /// That of a note.
    number: Option<String>,
    /// Whether something in it has a side of its own, such as a quote.
    has_frames: bool,
}

/// Of a list.
struct Item {
    depth: usize,
    number: Option<u32>,
    at: usize,
    /// Whether the depth is only how far it is from the side, which something else around it can add to.
    is_by_side: bool,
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
    /// All rows that repeat on each page.
    Header,
    Link(String),
    /// A footnote, by its number, which is somewhere else in each format.
    Note(String),
}

/// Collects the content of a file, in the order in which it is read.
#[derive(Default)]
struct Reader {
    found: Content,
    /// With where in the text each starts, and how many pictures there were.
    open: Vec<(Part, usize, usize)>,
    /// What is around each note that is being read.
    around: Vec<Content>,
}

/// An address as a browser writes it, such as `https://example.com/` for `https://example.com`.
fn as_browsers_do(address: &str) -> String {
    let address = address.trim().replace(|c| "\t\n\r".contains(c), "");
    if address.starts_with('#') {
        return address.replace(is_unseen, "");
    }
    // That of a file, from which `https:name` leads to the site `name`, and not to a page beside this one.
    let base = Url::parse("file:///folder/page");
    let whole = base.and_then(|base| base.join(&address));
    let whole = whole.map_or(address, String::from);
    // Some formats encode more signs than they must, but these mean something else when they are not.
    let kept = ["%23", "%25", "%26", "%2B", "%2F", "%3D", "%3F"];
    let whole = kept.iter().fold(whole, |whole, sign| {
        whole.replace(sign, &sign.replace('%', "%25"))
    });
    let whole = percent_decode_str(&whole).decode_utf8_lossy();
    whole.replace(is_unseen, "")
}

/// As links lead to it, see `as_browsers_do`.
fn place_name(name: &str) -> String {
    as_browsers_do(&format!("#{name}"))[1..].into()
}

/// The links that Word alone does without, by how they start.
struct Refused(Vec<String>);

impl Refused {
    fn by(warnings: &str) -> Self {
        let mut found = vec![];
        // An address can have a line break.
        for warning in warnings.split("\n  WARN") {
            let address = REFUSED.iter().find_map(|(cause, start)| {
                let (_, rest) = warning.split_once(cause)?;
                Some(start.to_string() + rest.trim_end())
            });
            found.extend(address.map(|address| as_browsers_do(&address)));
        }
        Self(found)
    }

    fn take_from(&self, content: &mut Content) {
        let is_refused = |link: &Link| self.0.iter().any(|start| link.target.starts_with(start));
        content.links.retain(|link| !is_refused(link));
        content
            .notes
            .iter_mut()
            .for_each(|note| self.take_from(note));
    }
}

impl Reader {
    fn text(&mut self, text: &str) {
        let all = &mut self.found.text;
        let last_letter = all.rfind(|c| canonical_combining_class(c) == 0);
        let mut end = all.split_off(last_letter.unwrap_or(0));
        end.push_str(&squeeze(text).replace(is_unseen, ""));
        // With what was there, as marks have an order that is theirs, whichever way they come.
        all.push_str(&marks_apart(&end));
    }

    /// The number of the one that is being read.
    fn note(&self) -> Option<String> {
        self.open.iter().rev().find_map(|(part, ..)| match part {
            Part::Note(number) => Some(number.clone()),
            _ => None,
        })
    }

    /// A title is only shown by some formats.
    fn picture(&mut self, alt: &str, title: &str) {
        let title = if title.is_empty() {
            String::new()
        } else {
            format!(", titled {title:?}")
        };
        let at = self.found.text.len();
        self.found.pictures.push((squeeze(alt) + &title, at));
    }

    /// The number of a note where the text refers to it.
    fn reference(&mut self, number: &str) {
        let at = self.found.text.len();
        self.found.references.push((number.into(), at));
    }

    fn tick(&mut self, is_done: bool) {
        self.text(if is_done { "☑" } else { "☐" });
    }

    fn item(&mut self, depth: usize, number: Option<u32>) {
        let at = self.found.text.len();
        self.found.items.push(Item {
            depth,
            number,
            at,
            is_by_side: false,
        });
    }

    fn place(&mut self, name: &str) {
        // One in the header of a table is where that starts for Word and PDF, as they repeat it.
        let header = self
            .open
            .iter()
            .find(|(part, ..)| matches!(part, Part::Header));
        let at = header.map_or(self.found.text.len(), |(_, from, _)| *from);
        self.found.places.insert(place_name(name), at);
    }

    fn start(&mut self, part: Part) {
        if matches!(part, Part::Note(_)) {
            self.around.push(std::mem::take(&mut self.found));
        }
        let found = &self.found;
        self.open
            .push((part, found.text.len(), found.pictures.len()));
    }

    fn end(&mut self) -> Result<()> {
        let (mut part, from, pictures) = self.open.pop().ok_or("an end without a start")?;
        if let Part::Link(target) = &mut part {
            *target = as_browsers_do(target);
        }
        if let Part::Note(number) = part {
            let around = self.around.pop().ok_or("a note without a start")?;
            let mut note = std::mem::replace(&mut self.found, around);
            note.number = Some(number);
            self.found.notes.append(&mut note.notes); // a note in a note is one of the document's too
            self.found.notes.push(note);
            return Ok(());
        }
        let found = &mut self.found;
        let text = found.text[from..].to_owned();
        let to = found.text.len();
        match part {
            Part::Heading(level) => found.headings.push(format!("{level} {text}")),
            Part::Cell => {
                found.cells.push(format!("{text} in row {}", found.rows));
            }
            // One with nothing in it cannot be seen, and a PDF does not have it.
            Part::Link(_) if text.is_empty() && found.pictures.len() == pictures => {}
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
            Part::Header | Part::Note(_) => {}
        }
        Ok(())
    }

    fn finish(mut self) -> Content {
        self.found.notes.sort_by_key(|note| {
            let number = note.number.as_ref();
            number.and_then(|number| number.parse::<usize>().ok())
        });
        self.found
    }
}

impl Content {
    fn after(&self, at: usize) -> String {
        let after = self.text.get(at..).unwrap_or_default();
        // Without `{:?}`, which writes marks as codes.
        format!("\"{}\"", after.chars().take(20).collect::<String>())
    }

    /// What is at a place, in the document or a note.
    fn at_place(&self, name: &str) -> Option<String> {
        let own = self.places.get(name).map(|at| self.after(*at));
        own.or_else(|| self.notes.iter().find_map(|note| note.at_place(name)))
    }

    /// Outside the text, where that is done for each font.
    fn replace(&mut self, is_unknown: &dyn Fn(char) -> bool) {
        for (alt, _) in &mut self.pictures {
            *alt = alt.replace(is_unknown, UNKNOWN);
        }
        for link in &mut self.links {
            link.target = link.target.replace(is_unknown, UNKNOWN);
        }
        self.notes
            .iter_mut()
            .for_each(|note| note.replace(is_unknown));
    }

    /// As large letters may be in lines of their own, where they are not joined.
    fn join(&mut self) {
        let links = self.links.iter_mut().map(|link| &mut link.text);
        let parts = self.headings.iter_mut().chain(&mut self.cells).chain(links);
        for text in parts.chain([&mut self.text]) {
            *text = order::join(text);
        }
        self.notes.iter_mut().for_each(Self::join);
    }

    /// Pictures that nothing is said of, which PDFs do not tell of. How they look is compared with the approved pages.
    fn leave_out_decoration(&mut self) {
        self.pictures.retain(|(alt, _)| !alt.is_empty());
        self.notes.iter_mut().for_each(Self::leave_out_decoration);
    }

    fn references_in(&self, whole: &Self) -> Vec<String> {
        let references = self.references.iter();
        references
            .map(|(number, at)| format!("the note {number}, {}, at {at}", whole.note(number)))
            .collect()
    }

    /// How the note with a number starts.
    fn note(&self, number: &str) -> String {
        let is_own = |note: &&Self| note.number.as_deref() == Some(number);
        let note = self.notes.iter().find(is_own);
        note.map_or("nothing".into(), |note| note.after(0))
    }

    /// Takes the depth from another format where it cannot be told, as there are quotes and the like.
    fn lift_items(&mut self, other: &Self) {
        let has_frames = other.has_frames;
        for (own, other) in self.items.iter_mut().zip(&other.items) {
            if own.is_by_side && has_frames {
                own.depth = other.depth;
            }
        }
    }

    /// Everything, as lines to compare. A link's place is told by what is there, as formats name places in their own ways:
    /// `at_place` gives it.
    fn facts(
        &self,
        whole: &Self,
        at_place: &dyn Fn(&str) -> Option<String>,
    ) -> [(&'static str, Vec<String>); 6] {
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
            let Item {
                depth, number, at, ..
            } = item;
            let number = number.map_or("no number".into(), |number| number.to_string());
            format!(
                "{} at {at}, in {depth} lists, with {number}",
                self.after(*at)
            )
        });
        let placed =
            |(what, at): &(String, usize)| format!("{what} at {at}, before {}", self.after(*at));
        [
            ("headings", self.headings.clone()),
            ("items", items.collect()),
            ("cells", self.cells.clone()),
            ("links", links.collect()),
            ("pictures", self.pictures.iter().map(placed).collect()),
            ("references", self.references_in(whole)),
        ]
    }
}

/// Differences that are meant, by case, and what they start with.
const MEANT: [(&str, &str); 18] = [
    // The option `contents` is only for HTML.
    ("cover-contents", "PDF: text:"),
    ("cover-contents", "PDF: items:"),
    ("cover-contents", "PDF: links:"),
    ("cover-contents", "Word: text:"),
    ("cover-contents", "Word: items:"),
    ("cover-contents", "Word: links:"),
    // Its lines are a table of contents that Word's own could not hold, so they are paragraphs there.
    ("contents-odd", "Word: items:"),
    ("contents-depths", "Word: items:"),
    ("numbering-odd", "Word: items:"),
    ("numbering-in-notes", "Word: items:"),
    // Only a browser can show the title of a picture within text, so the others warn.
    ("captions-none", "PDF: pictures:"),
    ("captions-none", "PDF: warnings:"),
    ("captions-none", "PNG: warnings:"),
    ("captions-none", "Word: pictures:"),
    ("captions-none", "Word: warnings:"),
    ("cover-after-contents", "Word: items:"),
    // The word is in a tag that does not end.
    ("html-broken", "lost"),
    // Word has no list without a mark before its items.
    ("boxes", "Word: items:"),
];

/// Warnings about the fonts that a format draws with, which others leave to the program that shows them.
const OF_FONTS: [&str; 2] = [
    "drawn with fonts from this computer",
    "drawn as boxes, as no font has them",
];

/// Warnings about a link that only Word does without, and what they leave out of its address.
const REFUSED: [(&str, &str); 2] = [
    ("link to an address that cannot be read: ", ""),
    ("link to an email address that cannot be read: ", "mailto:"),
];

/// How many at the end of a page tell that a place is there, and not on another.
const FEWEST_LETTERS: usize = 4;

/// In the place of a letter that no font has.
const UNKNOWN: &str = "\u{fffd}";

/// The same document in each format.
pub(crate) struct Files<'a> {
    pub(crate) html: (&'a str, &'a str),
    /// And what the formats warned about.
    pub(crate) pdf: (&'a [u8], &'a str),
    pub(crate) word: (&'a [u8], &'a str),
    /// The warnings of the image, if there is one.
    pub(crate) png: Option<&'a str>,
}

/// Takes out what is meant for a case, and adds what was meant but is no longer there, of the format `Word:` or of all.
pub(crate) fn leave_out_meant(case: &str, format: &str, found: &mut Vec<String>) {
    let meant = MEANT
        .iter()
        .filter(|(name, start)| *name == case && start.starts_with(format));
    for (_, start) in meant {
        let count = found.len();
        found.retain(|what| !what.starts_with(start));
        if found.len() == count {
            found.push(format!(
                "no longer differs, so take it off the list: {start}"
            ));
        }
    }
}

/// Each difference between Word and HTML, with what each warned about.
pub(crate) fn differences_in_word(html: (&str, &str), word: (&[u8], &str)) -> Result<Vec<String>> {
    let mut found = vec![];
    compare_word(html::read(html.0)?, word::read(word.0)?, word.1, &mut found);
    found.extend(other_warnings("Word", word.1, html.1));
    Ok(found)
}

fn other_warnings(name: &str, there: &str, here: &str) -> Option<String> {
    let [here, there] = [here, there].map(warnings_of_content);
    (there != here).then(|| format!("{name}: warnings: {there:#?}, but in HTML {here:#?}"))
}

/// Each difference between the formats.
pub(crate) fn differences(files: &Files) -> Result<Vec<String>> {
    let mut found = vec![];
    let word = word::read(files.word.0)?;
    compare_word(html::read(files.html.0)?, word, files.word.1, &mut found);
    // A PDF may have another letter, or none, for a shape that no font has, which it warns of.
    let warned = files.pdf.1.lines();
    let unknown = warned.filter_map(|line| Some(line.split_once(OF_FONTS[1])?.1));
    let unknown: String = unknown.collect();
    let is_unknown = |character: char| unknown.contains(character) && !": ".contains(character);
    let mut html = html::read(&files.html.0.replace(is_unknown, UNKNOWN))?;
    html.leave_out_decoration();

    let notes = html.notes.iter();
    let notes = notes.filter_map(|note| Some((note.number.clone()?, Spelled::of(&note.text))));
    let expected = Expected {
        text: Spelled::of(&html.text),
        notes: notes.collect(),
        anew: if files.html.0.contains(['\u{202d}', '\u{202e}']) {
            Anew::Forced
        } else if files.html.0.contains(is_direction) {
            Anew::Anywhere
        } else if files.html.0.contains(" dir=\"rtl\"") {
            Anew::Nowhere
        } else {
            Anew::AtSigns
        },
    };
    let mut pdf = pdf::read(files.pdf.0, &is_unknown, &expected)?;
    pdf.content.replace(&is_unknown);
    pdf.content.join();
    html.join();
    compare_pdf(&html, &pdf, &mut found);

    for (name, there) in [
        ("PDF", Some(files.pdf.1)),
        ("Word", Some(files.word.1)),
        ("PNG", files.png),
    ] {
        found.extend(there.and_then(|there| other_warnings(name, there, files.html.1)));
    }
    Ok(found)
}

fn warnings_of_content(warnings: &str) -> Vec<String> {
    let causes = REFUSED.map(|(cause, _)| cause);
    let only_here = |line: &str| {
        let mut parts = OF_FONTS.iter().chain(&causes);
        parts.any(|part| line.contains(part))
    };
    let lines = warnings
        .lines()
        .filter(|line| line.contains("WARN") && !only_here(line));
    lines.map(Into::into).collect()
}

fn compare_word(mut html: Content, mut word: Content, warnings: &str, found: &mut Vec<String>) {
    let refused = Refused::by(warnings);
    refused.take_from(&mut html);
    let html = &html;
    word.lift_items(html);
    for (note, of_html) in word.notes.iter_mut().zip(&html.notes) {
        note.lift_items(of_html);
    }
    // Word has no note in a note, so the text refers to the inner one too.
    let inner = html.notes.iter().flat_map(|note| note.references_in(html));
    let note_of = |reference: &str| {
        reference
            .rsplit_once(", at ")
            .map(|(note, _)| note.to_owned())
    };
    let inner: BTreeSet<_> = inner.map(|reference| note_of(&reference)).collect();
    let in_text = html.references_in(html);
    let own = word.references_in(&word).into_iter();
    let is_kept: Vec<_> = own
        .map(|own| in_text.contains(&own) || !inner.contains(&note_of(&own)))
        .collect();
    let mut is_kept = is_kept.into_iter();
    word.references.retain(|_| is_kept.next().unwrap_or(true));

    let html: Side = (html, html, &|name: &str| html.at_place(name));
    let word: Side = (&word, &word, &|name: &str| word.at_place(name));
    compare("Word", html, word, found);
}

fn compare_pdf(html: &Content, pdf: &pdf::Pdf, found: &mut Vec<String>) {
    // PDFs have the same names for places as HTML, but tell only the page.
    let in_pdf = |name: &str| {
        let page = pdf.pages.get(name)?;
        let expected = html.at_place(name)?;
        let start: String = expected.chars().skip(1).take(8).collect();
        // Without the marks of items and the numbers of notes.
        let letters =
            |text: &str| -> String { text.chars().filter(|c| c.is_alphabetic()).collect() };
        let (page_letters, start_letters) = (letters(page), letters(&start));
        // A cover ends sooner.
        let is_whole = *page == pdf.first_page
            && !page_letters.is_empty()
            && start_letters.starts_with(&page_letters);
        // So does the page of a caption whose table starts on the next.
        let ends_there = (FEWEST_LETTERS..start_letters.chars().count()).any(|count| {
            let start: String = start_letters.chars().take(count).collect();
            page_letters.ends_with(&start)
        });
        let is_there = page_letters.contains(&start_letters) || is_whole || ends_there;
        if is_there {
            return Some(expected);
        }
        Some(format!("something on another page, with {page:?}"))
    };
    let html: Side = (html, html, &|name: &str| html.at_place(name));
    compare("PDF", html, (&pdf.content, &pdf.content, &in_pdf), found);
}

/// The words of a document in Markdown that are not in the page made from it, with its pictures and warnings.
pub(crate) fn lost(source: &str, page: &str, warnings: &str) -> Result<Vec<String>> {
    let shown = html::all_words(page)? + &squeeze(warnings).to_lowercase();
    let words = source::words(source, warnings).into_iter();
    Ok(words
        .filter(|word| !shown.contains(&word.to_lowercase()))
        .collect())
}

/// A document, or a note in it, all of it, and what is at each of its places.
type Side<'a> = (&'a Content, &'a Content, &'a dyn Fn(&str) -> Option<String>);

fn compare(name: &str, html: Side, other: Side, found: &mut Vec<String>) {
    let ((here, here_whole, here_at), (there, there_whole, there_at)) = (html, other);
    let text = text_difference(here, there);
    found.extend(text.map(|what| format!("{name}: {what}")));
    let there_facts = there.facts(there_whole, there_at);
    for ((what, here), (_, there)) in here.facts(here_whole, here_at).iter().zip(&there_facts) {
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
        compare(
            name,
            (here, here_whole, here_at),
            (there, there_whole, there_at),
            found,
        );
    }
}

fn text_difference(here: &Content, there: &Content) -> Option<String> {
    if here.text == there.text {
        return None;
    }
    let same = here.text.chars().zip(there.text.chars());
    let same = same.take_while(|(a, b)| a == b).count();
    let near = |text: &str| -> String {
        let near = text.chars().skip(same.saturating_sub(15));
        near.take(60).collect()
    };
    let (here, there) = (near(&here.text), near(&there.text));
    Some(format!("text: {there:?}, but in HTML {here:?}"))
}

/// As `squeeze`, and with each letter apart from its marks, as it is the same in one character as in several.
fn marks_apart(text: &str) -> String {
    squeeze(text).nfd().collect()
}

/// Formats keep these or not, which nobody can see.
fn is_unseen(character: char) -> bool {
    matches!(
        character,
        '\u{ad}' | '\u{200b}' | '\u{2060}' | '\u{feff}' | '\u{fe0f}'
    ) || is_direction(character)
}

fn is_direction(character: char) -> bool {
    matches!(character, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
