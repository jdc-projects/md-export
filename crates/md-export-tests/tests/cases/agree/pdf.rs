use std::collections::BTreeMap;

use pdf_extract::{
    Dictionary, Document, Object, ObjectId, content::Content as Operations, decode_text_string,
};

use super::{Content, Part, Reader, is_right_to_left};
use crate::Result;

/// The text of each marked part of a page, by page and number.
type Marked = BTreeMap<(ObjectId, i64), String>;

/// Reads it as a screen reader does: by its tags.
pub(super) fn read(data: &[u8]) -> Result<Content> {
    let pdf = Document::load_mem(data)?;
    let mut marked = Marked::new();
    for page in pdf.page_iter() {
        read_page(&pdf, page, &mut marked)?;
    }
    let mut walk = Walk {
        pdf: &pdf,
        marked: &marked,
        reader: Reader::default(),
        depth: 0,
    };
    if let Ok(root) = pdf.catalog()?.get_deref(b"StructTreeRoot", &pdf) {
        walk.children(root.as_dict()?, None)?;
    }
    Ok(walk.reader.finish())
}

fn read_page(pdf: &Document, page: ObjectId, marked: &mut Marked) -> Result<()> {
    // Text by its characters, even where a font also has names for its shapes.
    let mut fonts: BTreeMap<_, Dictionary> = BTreeMap::new();
    for (name, font) in pdf.get_page_fonts(page)? {
        let mut font = font.clone();
        font.remove(b"Encoding");
        fonts.insert(name, font);
    }
    let content = Operations::decode(&pdf.get_page_content(page)?)?;
    let mut font = None;
    let mut open: Vec<(Option<i64>, bool)> = vec![]; // and whether the text is given for all in it
    let mut encodings = BTreeMap::new();
    for operation in &content.operations {
        let operands = &operation.operands;
        let mut add = |text: &str, open: &[(Option<i64>, bool)]| {
            if let Some(number) = open.iter().rev().find_map(|(number, _)| *number) {
                marked.entry((page, number)).or_default().push_str(text);
            }
        };
        match &*operation.operator {
            "BMC" => open.push((None, false)),
            "BDC" => {
                let given = operands.get(1).and_then(|given| given.as_dict().ok());
                let number = given.and_then(|given| given.get(b"MCID").ok()?.as_i64().ok());
                let text = given.and_then(|given| given.get(b"ActualText").ok());
                open.push((number, text.is_some()));
                if let Some(text) = text {
                    add(&decode_text_string(text)?, &open);
                }
            }
            "EMC" => drop(open.pop()),
            "Tf" => {
                let name = operands[0].as_name()?;
                if !encodings.contains_key(name) {
                    let font = fonts.get(name).ok_or("an unknown font")?;
                    encodings.insert(name.to_vec(), font.get_font_encoding(pdf)?);
                }
                font = Some(name.to_vec());
            }
            "Tj" | "TJ" if !open.iter().any(|(_, is_given)| *is_given) => {
                let font = font.as_ref().and_then(|font| encodings.get(font));
                let font = font.ok_or("text without a font")?;
                let parts = match &operands[0] {
                    Object::Array(parts) => parts,
                    _ => operands,
                };
                let mut text = String::new();
                for part in parts.iter().filter_map(|part| part.as_str().ok()) {
                    text.push_str(&Document::decode_text(font, part)?);
                }
                // It is drawn from left to right in any script.
                if text.chars().any(is_right_to_left) {
                    text = text.chars().rev().collect();
                }
                add(&text, &open);
            }
            _ => {}
        }
    }
    Ok(())
}

struct Walk<'a> {
    pdf: &'a Document,
    marked: &'a Marked,
    reader: Reader,
    /// How many lists it is in.
    depth: usize,
}

impl Walk<'_> {
    fn children(&mut self, element: &Dictionary, page: Option<ObjectId>) -> Result<()> {
        let page = element
            .get(b"Pg")
            .and_then(Object::as_reference)
            .map_or(page, Some);
        let Ok(children) = element.get_deref(b"K", self.pdf) else {
            return Ok(());
        };
        match children {
            Object::Array(children) => children
                .iter()
                .try_for_each(|child| self.child(child, page)),
            child => self.child(child, page),
        }
    }

    fn child(&mut self, child: &Object, page: Option<ObjectId>) -> Result<()> {
        match self.pdf.dereference(child)?.1 {
            Object::Integer(number) => self.marked(page, *number),
            Object::Dictionary(child) => match child.get(b"Type").and_then(Object::as_name) {
                Ok(b"MCR") => {
                    let own = child.get(b"Pg").and_then(Object::as_reference);
                    self.marked(own.map_or(page, Some), child.get(b"MCID")?.as_i64()?)
                }
                Ok(b"OBJR") => Ok(()),
                _ => self.element(child, page),
            },
            _ => Err("a tag holds something else".into()),
        }
    }

    fn marked(&mut self, page: Option<ObjectId>, number: i64) -> Result<()> {
        let page = page.ok_or("text is on no page")?;
        if let Some(text) = self.marked.get(&(page, number)) {
            self.reader.text(text);
        }
        Ok(())
    }

    fn element(&mut self, element: &Dictionary, page: Option<ObjectId>) -> Result<()> {
        let kind = String::from_utf8_lossy(element.get(b"S")?.as_name()?).into_owned();
        let part = match &*kind {
            "Lbl" => return Ok(()), // the number or dot of an item or note, which others draw
            "Figure" | "Formula" => {
                let alt = element.get(b"Alt").ok().map(decode_text_string);
                match &*alt.transpose()?.unwrap_or_default() {
                    "Done" => self.reader.tick(true),
                    "Not done" => self.reader.tick(false),
                    alt => self.reader.picture(alt, ""),
                }
                return Ok(());
            }
            "L" => {
                self.depth += 1;
                self.children(element, page)?;
                self.depth -= 1;
                return Ok(());
            }
            "LI" => {
                self.reader.item(self.depth);
                return self.children(element, page);
            }
            "TD" | "TH" => Part::Cell,
            "Note" | "FENote" => Part::Note,
            "Link" => {
                let target = self.target(element)?.ok_or("a link leads nowhere")?;
                if target.starts_with('#') && self.is_page_number(element, page)? {
                    return Ok(());
                }
                Part::Link(target)
            }
            kind => match kind.strip_prefix('H').map(str::parse) {
                Some(Ok(level)) => Part::Heading(level),
                _ => return self.children(element, page),
            },
        };
        self.reader.start(part);
        self.children(element, page)?;
        self.reader.end()
    }

    /// Whether it is a link that shows the page it leads to, as those of a table of contents do.
    fn is_page_number(&self, link: &Dictionary, page: Option<ObjectId>) -> Result<bool> {
        let mut own = Walk {
            pdf: self.pdf,
            marked: self.marked,
            reader: Reader::default(),
            depth: 0,
        };
        own.children(link, page)?;
        let text = own.reader.found.text;
        Ok(!text.is_empty() && text.chars().all(|character| character.is_ascii_digit()))
    }

    /// Where the first annotation of a link leads.
    fn target(&self, link: &Dictionary) -> Result<Option<String>> {
        let children = link.get_deref(b"K", self.pdf)?;
        let alone = std::slice::from_ref(children);
        for child in children.as_array().map_or(alone, Vec::as_slice) {
            let Ok(child) = self.pdf.dereference(child)?.1.as_dict() else {
                continue;
            };
            let Ok(annotation) = child.get_deref(b"Obj", self.pdf) else {
                continue;
            };
            let annotation = annotation.as_dict()?;
            if let Ok(action) = annotation.get_deref(b"A", self.pdf) {
                return Ok(Some(decode_text_string(action.as_dict()?.get(b"URI")?)?));
            }
            let place = annotation.get(b"Dest")?;
            let name = match place {
                // UTF-8, and not a text for people.
                Object::String(name, _) | Object::Name(name) => {
                    String::from_utf8_lossy(name).into_owned()
                }
                place => format!("{place:?}"),
            };
            return Ok(Some(format!("#{name}")));
        }
        Ok(None)
    }
}
