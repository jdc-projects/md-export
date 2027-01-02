use std::collections::BTreeMap;

use pdf_extract::{
    Dictionary, Document, Object, ObjectId, content::Content as Operations, decode_text_string,
};

use super::{
    Content, Part, Reader, UNKNOWN, marks_apart,
    order::{self, Expected, Spot, Spots, Starts, is_right_to_left},
    place_name,
};
use crate::{Result, pdf::places};

/// The text of each marked part of a page, by page and number.
pub(super) type Marked = BTreeMap<(ObjectId, i64), String>;

pub(super) struct Pdf {
    pub(super) content: Content,
    /// The text of the page on which each place is, by name.
    pub(super) pages: BTreeMap<String, String>,
    pub(super) first_page: String,
}

/// Reads it as a screen reader does: by its tags.
pub(super) fn read(
    data: &[u8],
    is_unknown: &dyn Fn(char) -> bool,
    expected: &Expected,
) -> Result<Pdf> {
    let pdf = Document::load_mem(data)?;
    let (mut marked, mut spots) = (Marked::new(), Spots::new());
    for page in pdf.page_iter() {
        read_page(&pdf, page, &mut marked, &mut spots)?;
    }
    for text in marked.values_mut() {
        *text = text.replace(is_unknown, UNKNOWN);
    }
    let (_, starts) = walk(&pdf, &marked)?;
    order::sort(&pdf, &spots, &mut marked, expected, &starts);
    let (content, _) = walk(&pdf, &marked)?;
    let text_of = |page| {
        let own = marked.range((page, 0)..=(page, i64::MAX));
        marks_apart(&own.map(|(_, text)| text.as_str()).collect::<String>())
    };
    let places = places(&pdf)?.into_iter();
    let pages = places
        .map(|(name, page)| (place_name(&name), text_of(page)))
        .collect();
    let first_page = pdf.page_iter().next().map_or_default(text_of);
    Ok(Pdf {
        content,
        pages,
        first_page,
    })
}

fn walk(pdf: &Document, marked: &Marked) -> Result<(Content, Starts)> {
    let mut walk = Walk {
        pdf,
        marked,
        starts: Starts::new(),
        pages: pdf.page_iter().collect(),
        reader: Reader::default(),
        depth: 0,
        is_note_start: false,
    };
    if let Ok(root) = pdf.catalog()?.get_deref(b"StructTreeRoot", pdf) {
        walk.children(root.as_dict()?, None)?;
    }
    Ok((walk.reader.finish(), walk.starts))
}

fn read_page(pdf: &Document, page: ObjectId, marked: &mut Marked, spots: &mut Spots) -> Result<()> {
    let fonts = pdf.get_page_fonts(page)?;
    let content = Operations::decode(&pdf.get_page_content(page)?)?;
    let mut font = None;
    let mut encodings = BTreeMap::new();
    let mut place = Place {
        page,
        marked,
        spots,
        open: vec![],
        letters: vec![],
        is_backwards: false,
        moved: vec![[1., 0., 0.]],
        size: 0.,
    };
    for operation in &content.operations {
        let operands = &operation.operands;
        match &*operation.operator {
            "q" => place.moved.extend(place.moved.last().copied()),
            "Q" => drop(place.moved.pop()),
            "cm" => place.shift(operands)?,
            "ET" => place.end_text(),
            "BMC" => place.open.push(Mark {
                is_backwards: operands[0].as_name()? == b"ReversedChars",
                ..Mark::default()
            }),
            "BDC" => place.open(operands)?,
            "EMC" => drop(place.open.pop()),
            "Tf" => {
                let name = operands[0].as_name()?;
                if !encodings.contains_key(name) {
                    let font = fonts.get(name).ok_or("an unknown font")?;
                    encodings.insert(name.to_vec(), Letters::of(font, pdf)?);
                }
                font = Some(name.to_vec());
                place.size = operands[1].as_float()?;
            }
            "Tj" | "TJ" if place.open.iter().any(|mark| mark.given.is_some()) => place.add_given(),
            "Tj" | "TJ" => {
                let font = font.as_ref().and_then(|font| encodings.get(font));
                let font = font.ok_or("text without a font")?;
                let parts = match &operands[0] {
                    Object::Array(parts) => parts,
                    _ => operands,
                };
                let parts = parts.iter().filter_map(|part| part.as_str().ok());
                place.add(parts.flat_map(|part| font.read(part)).collect());
            }
            _ => {}
        }
    }
    Ok(())
}

/// What is around the text that is being read.
#[derive(Default)]
struct Mark {
    /// That of a marked part.
    number: Option<i64>,
    /// The text of all in it, which is empty once it is read.
    given: Option<String>,
    /// Whether its letters go from right to left.
    is_backwards: bool,
}

struct Place<'a> {
    page: ObjectId,
    marked: &'a mut Marked,
    spots: &'a mut Spots,
    open: Vec<Mark>,
    /// Of the text that is being read, by shape.
    letters: Vec<String>,
    /// Whether any of it says that it goes from right to left.
    is_backwards: bool,
    /// The scale and place of all that is drawn now, which [nothing turns](Self::shift), and of what is around it.
    moved: Vec<[f32; 3]>,
    size: f32,
}

impl Place<'_> {
    fn open(&mut self, operands: &[Object]) -> Result<()> {
        let given = operands.get(1).and_then(|given| given.as_dict().ok());
        let text = given.and_then(|given| given.get(b"ActualText").ok());
        self.open.push(Mark {
            number: given.and_then(|given| given.get(b"MCID").ok()?.as_i64().ok()),
            given: text.map(decode_text_string).transpose()?,
            is_backwards: false,
        });
        Ok(())
    }

    fn shift(&mut self, operands: &[Object]) -> Result<()> {
        let number = |index: usize| operands[index].as_float();
        let [scale, x, y] = self.moved.last_mut().ok_or("a place without a start")?;
        *x += *scale * number(4)?;
        *y += *scale * number(5)?;
        *scale *= number(0)?;
        Ok(())
    }

    fn add_given(&mut self) {
        let given = self.open.iter_mut().find_map(|mark| mark.given.as_mut());
        let given = given.map_or_default(std::mem::take);
        self.add(vec![&given]);
    }

    fn add(&mut self, letters: Vec<&str>) {
        self.is_backwards |= self.open.iter().any(|mark| mark.is_backwards);
        self.letters.extend(letters.into_iter().map(Into::into));
        let number = self.open.iter().rev().find_map(|mark| mark.number);
        if let (Some(number), Some([scale, x, y])) = (number, self.moved.last()) {
            let size = scale * self.size;
            let spot = Spot { x: *x, y: *y, size };
            self.spots.entry((self.page, number)).or_insert(spot);
        }
    }

    /// Letters and words are drawn from left to right in any script, and only some say that they are to be read from the end.
    fn end_text(&mut self) {
        let mut letters = std::mem::take(&mut self.letters);
        if std::mem::take(&mut self.is_backwards) || is_right_to_left(&letters.concat()) {
            letters.reverse();
        }
        if let Some(number) = self.open.iter().rev().find_map(|mark| mark.number) {
            let text = self.marked.entry((self.page, number)).or_default();
            text.push_str(&letters.concat());
        }
    }
}

/// What the shapes of a font stand for, by code.
/// Not read by the library, which takes neighbours with the same text for a range that counts up.
struct Letters {
    /// The bytes of a code.
    width: usize,
    texts: BTreeMap<Vec<u8>, String>,
}

impl Letters {
    fn of(font: &Dictionary, pdf: &Document) -> Result<Self> {
        let map = font.get_deref(b"ToUnicode", pdf)?.as_stream()?;
        let map = String::from_utf8(map.decompressed_content()?)?;
        if map.contains("beginbfrange") {
            return Err("a font has ranges of letters, which the tests cannot read yet".into());
        }
        let mut texts = BTreeMap::new();
        for part in map.split("beginbfchar").skip(1) {
            let part = part.split("endbfchar").next().unwrap_or_default();
            let mut values = part.split(['<', '>']).skip(1).step_by(2);
            while let (Some(code), Some(text)) = (values.next(), values.next()) {
                let units = bytes(text)?;
                let units = units
                    .chunks(2)
                    .map(|unit| u16::from_be_bytes([unit[0], unit[1]]));
                texts.insert(
                    bytes(code)?,
                    String::from_utf16(&units.collect::<Vec<_>>())?,
                );
            }
        }
        let width = texts.keys().next().map_or(1, Vec::len);
        Ok(Self { width, texts })
    }

    /// One text for each shape, which can stand for several letters.
    fn read<'a>(&'a self, codes: &'a [u8]) -> impl Iterator<Item = &'a str> {
        let texts = codes.chunks(self.width).map(|code| self.texts.get(code));
        texts.map(|text| text.map_or(UNKNOWN, String::as_str))
    }
}

fn bytes(hex: &str) -> Result<Vec<u8>> {
    let digits = (0..hex.len()).step_by(2);
    digits
        .map(|at| Ok(u8::from_str_radix(&hex[at..at + 2], 16)?))
        .collect()
}

struct Walk<'a> {
    pdf: &'a Document,
    marked: &'a Marked,
    starts: Starts,
    /// In order.
    pages: Vec<ObjectId>,
    reader: Reader,
    /// How many lists it is in.
    depth: usize,
    /// Whether the next number is the note's own.
    is_note_start: bool,
}

impl<'a> Walk<'a> {
    fn children(&mut self, element: &'a Dictionary, page: Option<ObjectId>) -> Result<()> {
        let page = element
            .get(b"Pg")
            .and_then(Object::as_reference)
            .map_or(page, Some);
        let Ok(children) = element.get_deref(b"K", self.pdf) else {
            return Ok(());
        };
        match children {
            Object::Array(children) => {
                let Some((first, rest)) = children.split_first() else {
                    return Ok(());
                };
                // Typst has a caption first in what is around it, wherever it is on the page.
                let is_below =
                    self.is(first, b"Caption") && self.is_drawn_after(first, rest, page)?;
                let (before, after) = if is_below {
                    (None, Some(first))
                } else {
                    (Some(first), None)
                };
                let all = before.into_iter().chain(rest).chain(after);
                all.into_iter()
                    .try_for_each(|child| self.child(child, page))
            }
            child => self.child(child, page),
        }
    }

    fn is_drawn_after(
        &self,
        child: &'a Object,
        others: &'a [Object],
        page: Option<ObjectId>,
    ) -> Result<bool> {
        let mut first = None;
        for other in others {
            first = first.into_iter().chain(self.drawn(other, page)?).min();
        }
        let own = self.drawn(child, page)?;
        Ok(first.is_some_and(|first| own > Some(first)))
    }

    /// Where its first part is drawn: on which page, and after how many others there.
    fn drawn(&self, child: &'a Object, page: Option<ObjectId>) -> Result<Option<(usize, i64)>> {
        let place = |page: Option<ObjectId>, number| {
            let index = self.pages.iter().position(|own| Some(*own) == page);
            index.map(|index| (index, number))
        };
        let child = match self.pdf.dereference(child)?.1 {
            Object::Integer(number) => return Ok(place(page, *number)),
            Object::Dictionary(child) => child,
            _ => return Ok(None),
        };
        let own = child.get(b"Pg").and_then(Object::as_reference);
        let page = own.map_or(page, Some);
        if let Ok(number) = child.get(b"MCID") {
            return Ok(place(page, number.as_i64()?));
        }
        let Ok(children) = child.get_deref(b"K", self.pdf) else {
            return Ok(None);
        };
        let alone = std::slice::from_ref(children);
        let mut first = None;
        for child in children.as_array().map_or(alone, Vec::as_slice) {
            first = first.into_iter().chain(self.drawn(child, page)?).min();
        }
        Ok(first)
    }

    fn is(&self, child: &Object, kind: &[u8]) -> bool {
        let child = self.pdf.dereference(child).ok();
        let child = child.and_then(|(_, child)| child.as_dict().ok());
        child.is_some_and(|child| {
            child
                .get(b"S")
                .and_then(Object::as_name)
                .is_ok_and(|own| own == kind)
        })
    }

    fn child(&mut self, child: &'a Object, page: Option<ObjectId>) -> Result<()> {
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
            let start = (self.reader.note(), self.reader.found.text.len());
            self.starts.entry((page, number)).or_insert(start);
            self.reader.text(text);
        }
        Ok(())
    }

    fn element(&mut self, element: &'a Dictionary, page: Option<ObjectId>) -> Result<()> {
        let kind = String::from_utf8_lossy(element.get(b"S")?.as_name()?).into_owned();
        let part = match &*kind {
            "Lbl" => {
                // The dot of an item, or the number of a note where the text refers to it, or at its own start.
                let number = self.text_of(element, page)?;
                if number.parse::<u32>().is_ok() && !std::mem::take(&mut self.is_note_start) {
                    self.reader.reference(&number);
                }
                return Ok(());
            }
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
            "LI" => return self.item(element, page),
            "TR" => {
                self.reader.found.rows += 1;
                return self.children(element, page);
            }
            "TD" | "TH" => Part::Cell,
            "Note" | "FENote" => {
                self.is_note_start = true;
                let label = self
                    .first(element, b"Lbl")?
                    .ok_or("a note without a number")?;
                Part::Note(self.text_of(label, page)?)
            }
            "Link" => return self.link(element, page),
            kind => match kind.strip_prefix('H').map(str::parse) {
                Some(Ok(level)) => Part::Heading(level),
                _ => return self.children(element, page),
            },
        };
        let depth = self.depth;
        if matches!(part, Part::Note(_)) {
            self.depth = 0; // the lists around a note are not its own
        }
        self.reader.start(part);
        self.children(element, page)?;
        self.depth = depth;
        self.reader.end()
    }

    fn item(&mut self, item: &'a Dictionary, page: Option<ObjectId>) -> Result<()> {
        let label = self.first(item, b"Lbl")?;
        let mut label = label.map_or(Ok(String::new()), |label| self.text_of(label, page))?;
        if label.is_empty() {
            label = self.moved_label(item, page)?;
        }
        self.reader
            .item(self.depth, label.trim_end_matches('.').parse().ok());
        self.children(item, page)
    }

    /// The label of an item whose first line is empty and goes to the next page with what follows. Typst then has it in that line.
    fn moved_label(&self, item: &'a Dictionary, page: Option<ObjectId>) -> Result<String> {
        let Some(body) = self.first(item, b"LBody")? else {
            return Ok(String::new());
        };
        let line = self.inside(body)?.into_iter().next();
        let in_line = line.map_or(Ok(vec![]), |line| self.inside(line))?;
        let label = in_line.into_iter().next().filter(|first| {
            let kind = first.get(b"S").and_then(Object::as_name);
            kind.is_ok_and(|kind| kind == b"Lbl")
        });
        label.map_or(Ok(String::new()), |label| self.text_of(label, page))
    }

    fn link(&mut self, link: &'a Dictionary, page: Option<ObjectId>) -> Result<()> {
        let Some(target) = self.target(link)? else {
            let is_empty = self.text_of(link, page)?.is_empty();
            return if is_empty {
                self.children(link, page)
            } else {
                Err("a link leads nowhere".into())
            };
        };
        if target.starts_with('#') && self.is_page_number(link, page)? {
            return Ok(());
        }
        self.reader.start(Part::Link(target));
        self.children(link, page)?;
        self.reader.end()
    }

    /// Whether it is a link that shows the page it leads to, as those of a table of contents do.
    fn is_page_number(&self, link: &'a Dictionary, page: Option<ObjectId>) -> Result<bool> {
        let text = self.text_of(link, page)?;
        Ok(!text.is_empty() && text.chars().all(|character| character.is_ascii_digit()))
    }

    /// All that is directly in an element but its text.
    fn inside(&self, element: &'a Dictionary) -> Result<Vec<&'a Dictionary>> {
        let Ok(children) = element.get_deref(b"K", self.pdf) else {
            return Ok(vec![]);
        };
        let alone = std::slice::from_ref(children);
        let mut found = vec![];
        for child in children.as_array().map_or(alone, Vec::as_slice) {
            found.extend(self.pdf.dereference(child)?.1.as_dict());
        }
        Ok(found)
    }

    /// The first element of a kind that is in another.
    fn first(&self, element: &'a Dictionary, kind: &[u8]) -> Result<Option<&'a Dictionary>> {
        for child in self.inside(element)? {
            if child
                .get(b"S")
                .and_then(Object::as_name)
                .is_ok_and(|own| own == kind)
            {
                return Ok(Some(child));
            }
            if let Some(found) = self.first(child, kind)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// All of it, also what is left out elsewhere.
    fn text_of(&self, element: &'a Dictionary, page: Option<ObjectId>) -> Result<String> {
        let own = element.get(b"Pg").and_then(Object::as_reference);
        let page = own.map_or(page, Some);
        let Ok(children) = element.get_deref(b"K", self.pdf) else {
            return Ok(String::new());
        };
        let alone = std::slice::from_ref(children);
        let mut found = String::new();
        for child in children.as_array().map_or(alone, Vec::as_slice) {
            match self.pdf.dereference(child)?.1 {
                Object::Integer(number) => {
                    let text = page.and_then(|page| self.marked.get(&(page, *number)));
                    found += text.map_or("", String::as_str);
                }
                Object::Dictionary(child) => found += &self.text_of(child, page)?,
                _ => {}
            }
        }
        Ok(marks_apart(&found))
    }

    /// Where the first annotation of a link leads.
    fn target(&self, link: &'a Dictionary) -> Result<Option<String>> {
        for child in self.inside(link)? {
            let Ok(annotation) = child.get_deref(b"Obj", self.pdf) else {
                continue;
            };
            let annotation = annotation.as_dict()?;
            if let Ok(action) = annotation.get_deref(b"A", self.pdf) {
                let address = action.as_dict()?.get(b"URI")?.as_str()?;
                return Ok(Some(String::from_utf8_lossy(address).into_owned()));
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
