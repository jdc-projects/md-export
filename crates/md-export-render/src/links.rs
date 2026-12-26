use std::{
    collections::{HashMap, HashSet},
    hash::BuildHasher,
};

use comrak::html::Anchorizer;
use md_export_contract::{Inline, Kind, Node};
use percent_encoding::percent_decode_str;

/// Typst refuses longer ones.
const LONGEST_URL: usize = 8000;

/// The headings of a document, by the names that GitHub gives them.
#[derive(Default)]
pub struct Headings {
    anchors: Anchorizer,
    drawn: HashSet<String>,
    inline: HashMap<String, Inline>,
}

impl Headings {
    #[must_use]
    pub fn new(inline: HashMap<String, Inline>) -> Self {
        Self {
            inline,
            ..Self::default()
        }
    }

    /// Names a heading. They must come in the order of the document, as names count those that are the same.
    pub fn name(&mut self, heading: &Node) -> String {
        let mut texts = vec![];
        collect_text(heading, &self.inline, &mut texts);
        self.anchors.anchorize(&texts.concat())
    }

    /// Lets links lead to the heading of this name.
    pub fn draw(&mut self, name: &str) {
        self.drawn.insert(name.into());
    }

    /// The heading a link leads to, if it is not to somewhere else.
    ///
    /// # Errors
    ///
    /// If it leads nowhere.
    pub fn target(&self, url: &str) -> Result<Option<String>, String> {
        if url.is_empty() {
            return Err("link without an address".into());
        }
        if url.len() > LONGEST_URL {
            return Err(format!("link longer than {LONGEST_URL} bytes"));
        }
        let Some(name) = url.strip_prefix('#') else {
            return Ok(None);
        };
        let name = percent_decode_str(name).decode_utf8_lossy();
        if self.drawn.contains(&*name) {
            Ok(Some(name.into_owned()))
        } else {
            Err(format!("link to a heading that does not exist: #{name}"))
        }
    }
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
    for child in node.children() {
        collect_text(child, inline, texts);
    }
}
