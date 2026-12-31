use std::{
    collections::{HashMap, HashSet},
    hash::BuildHasher,
};

use md_export_contract::{Inline, Kind, Node, RenderRequest};
use percent_encoding::percent_decode_str;

/// Typst refuses longer ones.
const LONGEST_URL: usize = 8000;

/// The kinds of links that every format keeps. Others could run code, or start a program.
const SCHEMES: [&str; 8] = [
    "http", "https", "mailto", "tel", "sms", "ftp", "irc", "xmpp",
];

/// What the IDs that renderers give by themselves start with. No name of a heading has a colon.
const OWN: [&str; 2] = ["note:", "from:"];

/// Where links in a document can lead: its headings, by the names that the core gives them, and the places that HTML names.
#[derive(Default)]
pub struct Places {
    /// By name. Each is like the name where it can be, so that links from other files lead there too.
    ids: HashMap<String, String>,
    used: HashSet<String>,
}

impl Places {
    /// Lets links lead to a place that is drawn, and gives its ID. They must come in the order of the document: of two with
    /// the same name, only the first gets one, as browsers have it.
    pub fn add(&mut self, name: &str) -> Option<String> {
        if self.ids.contains_key(name) {
            return None;
        }
        let id = self.unused(name);
        self.ids.insert(name.into(), id.clone());
        Some(id)
    }

    /// Unlike other places, a heading has an ID even if no link leads there by its name.
    pub fn add_heading(&mut self, name: &str) -> String {
        self.add(name).unwrap_or_else(|| self.unused(name))
    }

    /// Lets links lead to an ID by one more name, unless it is known.
    pub fn add_name(&mut self, name: &str, id: &str) -> bool {
        let is_new = !self.ids.contains_key(name);
        if is_new {
            self.ids.insert(name.into(), id.into());
        }
        is_new
    }

    fn unused(&mut self, name: &str) -> String {
        let mut id = name.to_owned();
        while OWN.iter().any(|own| id.starts_with(own)) || !self.used.insert(id.clone()) {
            id.insert_str(0, "at:");
        }
        id
    }

    /// The ID of the place that a link leads to, if it is not to somewhere else.
    ///
    /// # Errors
    ///
    /// If it leads nowhere, or is of a kind that no format keeps.
    pub fn target(&self, url: &str) -> Result<Option<String>, String> {
        if url.is_empty() {
            return Err("link without an address".into());
        }
        if url.len() > LONGEST_URL {
            return Err(format!("link longer than {LONGEST_URL} bytes"));
        }
        let Some(name) = url.strip_prefix('#') else {
            return match scheme(url) {
                Some(scheme) if !SCHEMES.contains(&scheme.as_str()) => Err(format!(
                    "link that may run code or start a program: {scheme}:"
                )),
                _ => Ok(None),
            };
        };
        let name = percent_decode_str(name).decode_utf8_lossy();
        let ids = &self.ids;
        let id = ids.get(&*name).or_else(|| ids.get(&name.to_lowercase())); // as GitHub does
        id.cloned()
            .map(Some)
            .ok_or_else(|| format!("link to a place that does not exist: #{name}"))
    }
}

/// What comes before the colon of an address. Programs differ in which characters without a look they skip, and in which
/// spaces before it, so none counts. A space within it makes it a path.
fn scheme(url: &str) -> Option<String> {
    let (scheme, _) = url.split_once(':')?;
    let seen: String = scheme.chars().filter(|it| !is_unseen(*it)).collect();
    let scheme = seen.trim();
    let is_scheme = scheme.starts_with(|first: char| first.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "+-.".contains(character));
    is_scheme.then(|| scheme.to_ascii_lowercase())
}

/// Control characters, those that only say how others are drawn, and those that are none.
fn is_unseen(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{ad}'
                | '\u{34f}'
                | '\u{61c}'
                | '\u{180b}'..='\u{180f}'
                | '\u{200b}'..='\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{feff}'
                | '\u{fff0}'..='\u{fffb}'
                | '\u{fffe}'
                | '\u{ffff}'
                | '\u{e0000}'..='\u{e0fff}'
        )
}

pub fn collect_text<'a, S: BuildHasher>(
    node: &'a Node,
    inline: &HashMap<String, Inline, S>,
    texts: &mut Vec<&'a str>,
) {
    if let Kind::Image { url, alt, .. } = &node.kind
        && inline.contains_key(url)
    {
        texts.extend(alt.as_deref()); // that of a formula is its source, as GitHub has it in the names of headings
    }
    if let Kind::Text { value } | Kind::InlineCode { value } | Kind::Code { value, .. } = &node.kind
    {
        texts.push(value);
    }
    if let Kind::ContainerDirective { attributes, .. } = &node.kind {
        texts.extend(attributes.title.as_deref());
    }
    if let Kind::Break = &node.kind {
        texts.push(" ");
    }
    texts.extend(node.marker());
    for child in node.children() {
        collect_text(child, inline, texts);
    }
}

/// The title that programs and search engines show: the document's own, or else its first heading with text.
#[must_use]
pub fn title_of<S: BuildHasher>(
    request: &RenderRequest,
    inline: &HashMap<String, Inline, S>,
) -> Option<String> {
    let own = request.metadata.title.clone();
    own.filter(|title| !title.trim().is_empty())
        .or_else(|| heading_in(&request.document, inline))
}

/// On one line.
fn heading_in<S: BuildHasher>(node: &Node, inline: &HashMap<String, Inline, S>) -> Option<String> {
    match node.kind {
        Kind::FootnoteDefinition { .. } => None, // it may not be drawn
        Kind::Heading { .. } => {
            let mut texts = vec![];
            collect_text(node, inline, &mut texts);
            let words: Vec<_> = texts
                .concat()
                .split_whitespace()
                .map(String::from)
                .collect();
            Some(words.join(" ")).filter(|text| !text.is_empty())
        }
        _ => node
            .children()
            .iter()
            .find_map(|child| heading_in(child, inline)),
    }
}
