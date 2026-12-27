//! The elements that the parser makes, by number.

use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
};

use html5ever::{
    Attribute, LocalName, Namespace, QualName,
    interface::{ElemName, ElementFlags, NodeOrText, QuirksMode, TreeSink},
    tendril::StrTendril,
};
use md_export_contract::{Point, Position};

use super::names::is_block;
use crate::{At, Error};

/// The most elements inside each other. No page comes near, and the parser looks through all that are open.
pub(super) const DEPTH: usize = 200;

#[derive(Debug)]
pub(super) struct Element {
    /// `None` for text.
    name: Option<QualName>,
    pub(super) text: StrTendril,
    attributes: Vec<Attribute>,
    pub(super) position: Position,
    pub(super) children: Vec<usize>,
    /// Those that links may lead to it by.
    pub(super) names: Vec<String>,
    /// Whether it is a block, or has one in it.
    pub(super) has_block: bool,
    parent: Option<usize>,
    depth: usize,
}

impl Element {
    /// Empty for text.
    pub(super) fn name(&self) -> &str {
        self.name.as_ref().map_or("", |name| &name.local)
    }

    pub(super) fn attribute(&self, name: &str) -> Option<&str> {
        let mut attributes = self.attributes.iter();
        let found = attributes.find(|attribute| &*attribute.name.local == name)?;
        Some(&found.value)
    }
}

pub(super) struct Tree {
    elements: RefCell<Vec<Element>>,
    /// Where what is being read is.
    pub(super) here: Cell<Position>,
    too_deep: Cell<bool>,
}

impl Tree {
    /// With a document, and an element for the parser to start in.
    pub(super) const START: usize = 1;

    pub(super) fn new() -> Self {
        let start = Point { line: 1, column: 1 };
        let tree = Self {
            elements: RefCell::default(),
            here: Cell::new(Position { start, end: start }),
            too_deep: Cell::new(false),
        };
        for name in ["", "div"] {
            tree.add(Some(html_name(name)), StrTendril::new(), vec![]);
        }
        tree
    }

    pub(super) fn is_too_deep(&self) -> bool {
        self.too_deep.get()
    }

    /// Only for the element that a tag has just made, which is the last. Those that the parser opens again have none.
    pub(super) fn name_last(&self, tag: &LocalName, names: Vec<String>) {
        if let Some(last) = self.elements.borrow_mut().last_mut()
            && last.name() == &**tag
        {
            last.names = names;
        }
    }

    pub(super) fn count(&self) -> usize {
        self.elements.borrow().len()
    }

    fn add(&self, name: Option<QualName>, text: StrTendril, attributes: Vec<Attribute>) -> usize {
        let mut elements = self.elements.borrow_mut();
        elements.push(Element {
            name,
            text,
            attributes,
            position: self.here.get(),
            children: vec![],
            names: vec![],
            has_block: false,
            parent: None,
            depth: 0,
        });
        elements.len() - 1
    }

    fn number(&self, child: NodeOrText<usize>) -> usize {
        match child {
            NodeOrText::AppendNode(child) => child,
            NodeOrText::AppendText(text) => self.add(None, text, vec![]),
        }
    }

    fn put(&self, parent: usize, before: Option<usize>, child: usize) {
        self.remove_from_parent(&child);
        let mut elements = self.elements.borrow_mut();
        let depth = elements[parent].depth + 1;
        let siblings = &mut elements[parent].children;
        // Nearly always the last.
        let at = before.and_then(|before| siblings.iter().rposition(|id| *id == before));
        siblings.insert(at.unwrap_or(siblings.len()), child);
        elements[child].parent = Some(parent);
        elements[child].depth = depth;
        self.too_deep.set(self.too_deep.get() || depth > DEPTH);
    }
}

/// Works out what only shows once an element has all its children.
///
/// # Errors
/// If they are too deep, as the parser may have moved some further in.
pub(super) fn settle(elements: &mut [Element], id: usize, depth: usize) -> Result<(), Error> {
    if depth > 2 * DEPTH {
        return Err(too_deep(elements[id].position.start));
    }
    let mut position = elements[id].position;
    let mut has_block = is_block(elements[id].name());
    for index in 0..elements[id].children.len() {
        let child = elements[id].children[index];
        settle(elements, child, depth + 1)?;
        let child = &elements[child];
        has_block |= child.has_block;
        let place = |point: Point| (point.line, point.column);
        position.start =
            std::cmp::min_by_key(position.start, child.position.start, |point| place(*point));
        position.end =
            std::cmp::max_by_key(position.end, child.position.end, |point| place(*point));
    }
    elements[id].position = position;
    elements[id].has_block = has_block;
    Ok(())
}

pub(super) fn too_deep(at: Point) -> Error {
    Error::Document {
        at: At::line(at.line),
        message: "HTML with too many elements inside each other".into(),
    }
}

pub(super) fn html_name(name: &str) -> QualName {
    QualName::new(None, html5ever::ns!(html), LocalName::from(name))
}

/// A copy, as the tree changes while the parser holds it.
#[derive(Debug)]
pub(super) struct Name(QualName);

impl ElemName for Name {
    fn ns(&self) -> &Namespace {
        &self.0.ns
    }

    fn local_name(&self) -> &LocalName {
        &self.0.local
    }
}

impl TreeSink for Tree {
    type Handle = usize;
    type Output = Vec<Element>;
    type ElemName<'a> = Name;

    fn finish(self) -> Vec<Element> {
        self.elements.into_inner()
    }

    fn parse_error(&self, _: Cow<'static, str>) {}

    fn get_document(&self) -> usize {
        0
    }

    fn elem_name(&self, target: &usize) -> Name {
        let name = self.elements.borrow()[*target].name.clone();
        Name(name.unwrap_or_else(|| html_name("")))
    }

    fn create_element(&self, name: QualName, attributes: Vec<Attribute>, _: ElementFlags) -> usize {
        self.add(Some(name), StrTendril::new(), attributes)
    }

    fn create_comment(&self, _: StrTendril) -> usize {
        self.add(None, StrTendril::new(), vec![])
    }

    fn create_pi(&self, _: StrTendril, _: StrTendril) -> usize {
        self.add(None, StrTendril::new(), vec![])
    }

    fn append(&self, parent: &usize, child: NodeOrText<usize>) {
        self.put(*parent, None, self.number(child));
    }

    fn append_based_on_parent_node(
        &self,
        element: &usize,
        previous: &usize,
        child: NodeOrText<usize>,
    ) {
        let has_parent = self.elements.borrow()[*element].parent.is_some();
        if has_parent {
            self.append_before_sibling(element, child);
        } else {
            self.append(previous, child);
        }
    }

    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}

    fn get_template_contents(&self, target: &usize) -> usize {
        *target
    }

    fn same_node(&self, one: &usize, other: &usize) -> bool {
        one == other
    }

    fn set_quirks_mode(&self, _: QuirksMode) {}

    fn append_before_sibling(&self, sibling: &usize, child: NodeOrText<usize>) {
        let parent = self.elements.borrow()[*sibling].parent;
        self.put(
            parent.unwrap_or(Self::START),
            Some(*sibling),
            self.number(child),
        );
    }

    fn add_attrs_if_missing(&self, _: &usize, _: Vec<Attribute>) {}

    fn remove_from_parent(&self, target: &usize) {
        let mut elements = self.elements.borrow_mut();
        let Some(parent) = elements[*target].parent.take() else {
            return;
        };
        let siblings = &mut elements[parent].children;
        if let Some(at) = siblings.iter().rposition(|id| id == target) {
            siblings.remove(at);
        }
    }

    fn reparent_children(&self, from: &usize, to: &usize) {
        let mut elements = self.elements.borrow_mut();
        let children = std::mem::take(&mut elements[*from].children);
        for child in &children {
            elements[*child].parent = Some(*to);
        }
        elements[*to].children.extend(children);
    }
}
