//! Reads XML into a tree.

use std::collections::BTreeMap;

use quick_xml::{
    Reader,
    escape::unescape,
    events::{BytesStart, Event},
};

use crate::Result;

#[derive(Default)]
pub(super) struct Node {
    pub(super) name: String,
    pub(super) attributes: BTreeMap<String, String>,
    pub(super) children: Vec<Node>,
    pub(super) text: String,
}

impl Node {
    pub(super) fn read(xml: &str) -> Result<Self> {
        let mut reader = Reader::from_str(xml);
        let mut open = vec![Self::default()];
        loop {
            match reader.read_event()? {
                Event::Start(tag) => open.push(Self::new(&tag)?),
                Event::Empty(tag) => add(&mut open, Self::new(&tag)?)?,
                Event::End(_) => {
                    let node = open.pop().ok_or("an end without a start")?;
                    add(&mut open, node)?;
                }
                Event::Text(text) => last(&mut open)?.text.push_str(&text),
                Event::GeneralRef(name) => {
                    let text = unescape(&format!("&{};", &*name))?.into_owned();
                    last(&mut open)?.text.push_str(&text);
                }
                Event::Eof => break,
                _ => {}
            }
        }
        let root = open.pop().and_then(|mut all| all.children.pop());
        root.ok_or_else(|| "there is no XML".into())
    }

    fn new(tag: &BytesStart) -> Result<Self> {
        let mut attributes = BTreeMap::new();
        for attribute in tag.attributes() {
            let attribute = attribute?;
            let value = unescape(&attribute.value)?.into_owned();
            attributes.insert(attribute.key.as_ref().to_owned(), value);
        }
        Ok(Self {
            name: tag.name().as_ref().to_owned(),
            attributes,
            ..Self::default()
        })
    }

    pub(super) fn attribute(&self, name: &str) -> &str {
        self.attributes.get(name).map_or("", String::as_str)
    }

    /// This one, and all that are in it, in order.
    pub(super) fn all(&self) -> Vec<&Self> {
        let mut found = vec![self];
        found.extend(self.children.iter().flat_map(Self::all));
        found
    }

    pub(super) fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Self> {
        self.all().into_iter().filter(move |node| node.name == name)
    }

    /// One attribute of all that have a name.
    pub(super) fn values(&self, name: &str, attribute: &str) -> Vec<&str> {
        let nodes = self.all().into_iter().filter(|node| node.name == name);
        nodes.map(|node| node.attribute(attribute)).collect()
    }
}

fn last(open: &mut [Node]) -> Result<&mut Node> {
    open.last_mut().ok_or_else(|| "an end too many".into())
}

fn add(open: &mut [Node], node: Node) -> Result<()> {
    last(open)?.children.push(node);
    Ok(())
}
