use std::collections::{BTreeMap, BTreeSet};

use super::{Content, Part, Reader};
use crate::{
    Result,
    docx::{DOCUMENT, NOTES, Node, Word},
};

/// Fields whose text is a number that Word works out.
const NUMBERS: [&str; 4] = ["PAGE", "NUMPAGES", "NOTEREF", "PAGEREF"];

pub(super) fn read(data: &[u8]) -> Result<Content> {
    let file = Word::read(data)?;
    let links = file.part("word/_rels/document.xml.rels")?;
    let notes = file.parts.get("word/_rels/footnotes.xml.rels");
    let mut walk = Walk {
        links: targets(links),
        reader: Reader::default(),
        fields: vec![],
        of_headings: lists_with(&file, "%1.%2"),
        of_labels: lists_with(&file, "▼"),
        starts: starts(&file)?,
        numbers: [0; 9],
        number: String::new(),
        contents: None,
        is_ticked: false,
    };
    walk.node(file.part(DOCUMENT)?)?;
    walk.links = notes.map_or_default(targets);
    if let Some(notes) = file.parts.get(NOTES) {
        // Those with a type are the lines above the notes.
        let is_own = |note: &&Node| note.attribute("w:type").is_empty();
        for note in notes.named("w:footnote").filter(is_own) {
            walk.reader.start(Part::Note(note.attribute("w:id").into()));
            walk.children(note)?;
            walk.reader.end()?;
        }
    }
    Ok(walk.reader.finish())
}

fn targets(links: &Node) -> BTreeMap<String, String> {
    let links = links.named("Relationship");
    let target = |link: &Node| ["Id", "Target"].map(|name| link.attribute(name).to_owned());
    links.map(|link| target(link).into()).collect()
}

/// The lists with a level that has this before its lines.
fn lists_with(file: &Word, mark: &str) -> BTreeSet<String> {
    let Some(numbers) = file.parts.get("word/numbering.xml") else {
        return BTreeSet::new();
    };
    let looks = numbers.named("w:abstractNum");
    let looks = looks.filter(|look| look.values("w:lvlText", "w:val").contains(&mark));
    let looks: Vec<_> = looks
        .map(|look| look.attribute("w:abstractNumId"))
        .collect();
    let is_one = |number: &&Node| {
        let look = number.values("w:abstractNumId", "w:val");
        look.iter().any(|look| looks.contains(look))
    };
    let found = numbers.named("w:num").filter(is_one);
    found
        .map(|number| number.attribute("w:numId").to_owned())
        .collect()
}

fn starts(file: &Word) -> Result<BTreeMap<(String, usize), u32>> {
    let mut found = BTreeMap::new();
    let Some(numbers) = file.parts.get("word/numbering.xml") else {
        return Ok(found);
    };
    for number in numbers.named("w:num") {
        let look = number.values("w:abstractNumId", "w:val");
        let is_own = |own: &&Node| look.contains(&own.attribute("w:abstractNumId"));
        for level in numbers
            .named("w:abstractNum")
            .filter(is_own)
            .flat_map(|look| look.named("w:lvl"))
        {
            let depth: usize = level.attribute("w:ilvl").parse()?;
            if level.values("w:numFmt", "w:val") == ["decimal"] {
                let start = *level.values("w:start", "w:val").first().unwrap_or(&"1");
                found.insert((number.attribute("w:numId").into(), depth), start.parse()?);
            }
        }
    }
    Ok(found)
}

struct Walk {
    /// Where each link leads, by its number in the file.
    links: BTreeMap<String, String>,
    reader: Reader,
    /// What each field is that has started and not ended.
    fields: Vec<String>,
    /// The lists that number headings, as `1.2`.
    of_headings: BTreeSet<String>,
    /// And those that draw the triangle of what can be folded.
    of_labels: BTreeSet<String>,
    /// The next number of each list that has some, and each depth in it.
    starts: BTreeMap<(String, usize), u32>,
    /// How many numbered headings of each level there were in the part above.
    numbers: [usize; 9],
    /// That of the heading that starts, which Word works out.
    number: String,
    /// The first level of the table of contents that it is in.
    contents: Option<usize>,
    /// Whether the box that comes next has been read.
    is_ticked: bool,
}

impl Walk {
    fn children(&mut self, node: &Node) -> Result<()> {
        node.children.iter().try_for_each(|child| self.node(child))
    }

    fn node(&mut self, node: &Node) -> Result<()> {
        let part = match &*node.name {
            "w:t" => {
                self.text(&node.text);
                return Ok(());
            }
            "w:instrText" | "w:fldChar" => return self.field(node),
            "w14:checkbox" => {
                if !std::mem::take(&mut self.is_ticked) {
                    self.tick(node);
                }
                return Ok(());
            }
            // The number of a note, or the comma between two.
            "w:r" if node.values("w:rStyle", "w:val") == ["FootnoteReference"] => {
                for number in node.values("w:footnoteReference", "w:id") {
                    self.reader.reference(number);
                }
                let is_again = self.fields.iter().any(|field| field.contains("NOTEREF"));
                for number in node.named("w:t").filter(|_| is_again) {
                    self.reader.reference(&number.text);
                }
                let is_mark = |part: &&Node| ["w:fldChar", "w:instrText"].contains(&&*part.name);
                return node
                    .children
                    .iter()
                    .filter(is_mark)
                    .try_for_each(|part| self.field(part));
            }
            "w:sdt" => return self.contents(node),
            "w:bookmarkStart" => {
                self.reader.place(node.attribute("w:name"));
                return Ok(());
            }
            "wp:docPr" => {
                self.reader.picture(node.attribute("descr"), "");
                return Ok(());
            }
            "w:tbl" => return self.table(node),
            "w:hyperlink" => {
                self.number();
                let link = self.links.get(node.attribute("r:id"));
                let place = node.attribute("w:anchor");
                let place = if place.is_empty() {
                    String::new()
                } else {
                    format!("#{place}")
                };
                Part::Link(link.cloned().unwrap_or_default() + &place)
            }
            "w:p" => match self.paragraph(node)? {
                Some(level) => Part::Heading(level),
                None => return self.children(node),
            },
            _ => return self.children(node),
        };
        self.reader.start(part);
        self.children(node)?;
        self.number();
        self.reader.end()
    }

    fn text(&mut self, text: &str) {
        let is_number = |field: &String| {
            let name = field.split_whitespace().next().unwrap_or_default();
            NUMBERS.contains(&name)
        };
        if !self.fields.iter().any(is_number) {
            self.number();
            self.reader.text(text);
        }
    }

    /// Notes what a field is, or that it starts or ends.
    fn field(&mut self, node: &Node) -> Result<()> {
        if node.name == "w:instrText" {
            let field = self.fields.last_mut().ok_or("a field has not started")?;
            field.push_str(&node.text);
            return Ok(());
        }
        match node.attribute("w:fldCharType") {
            "begin" => self.fields.push(String::new()),
            "end" => drop(self.fields.pop()),
            _ => {}
        }
        Ok(())
    }

    /// Adds that of the heading, after the names of the place.
    fn number(&mut self) {
        self.reader.text(&std::mem::take(&mut self.number));
    }

    fn number_of(&mut self, list: Option<&str>, depth: usize) -> Option<u32> {
        let next = self.starts.get_mut(&(list?.into(), depth))?;
        *next += 1;
        Some(*next - 1)
    }

    /// Adds the item or number that it starts with. Gives the level of a heading.
    fn paragraph(&mut self, node: &Node) -> Result<Option<usize>> {
        let styles = node.values("w:pStyle", "w:val");
        let style = styles.first().copied().unwrap_or_default();
        let in_list = node.values("w:ilvl", "w:val");
        let in_list = in_list.first().map(|depth| depth.parse::<usize>());
        let in_list = in_list.transpose()?;
        let number = node.values("w:numId", "w:val").first().copied();
        let is_label =
            style == "DetailsLabel" || number.is_some_and(|number| self.of_labels.contains(number));
        if let Some(level) = style.strip_prefix("Heading") {
            let is_number = number.is_some_and(|number| self.of_headings.contains(number));
            if let Some(depth) = in_list.filter(|_| is_number) {
                self.numbers[depth] += 1;
                self.numbers[depth + 1..].fill(0);
                self.number = self.numbers[..=depth]
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(".");
            }
            if let Some(depth) = in_list.filter(|_| !is_number && !is_label) {
                let number = self.number_of(number, depth);
                self.reader.item(depth + 1, number);
            }
            // The box of a task is before its heading, but in the same line.
            self.is_ticked = node.named("w14:checkbox").next().is_some();
            if self.is_ticked && in_list.is_none() {
                self.task(node)?;
            }
            if self.is_ticked {
                self.tick(node);
            }
            return Ok(Some(level.parse()?));
        }
        if let Some(level) = style.strip_prefix("TOC") {
            let level: usize = level.parse()?;
            let first = *self.contents.get_or_insert(level);
            self.reader.item(level + 1 - first, None);
        } else if style == "TableofFigures" {
            self.reader.item(1, None);
        } else if style == "TaskList" {
            self.task(node)?;
        } else if let Some(depth) = in_list.filter(|_| !is_label) {
            let number = self.number_of(number, depth);
            self.reader.item(depth + 1, number);
        }
        Ok(None)
    }

    /// Which can be a table of contents.
    fn contents(&mut self, node: &Node) -> Result<()> {
        self.contents = None;
        self.children(node)?;
        self.contents = None;
        Ok(())
    }

    fn tick(&mut self, node: &Node) {
        let state = node.values("w14:checked", "w14:val");
        self.reader.tick(state.first() == Some(&"1"));
    }

    fn task(&mut self, node: &Node) -> Result<()> {
        let side = |name| -> Result<usize> {
            Ok(node.values("w:ind", name).first().unwrap_or(&"0").parse()?)
        };
        let (left, hanging) = (side("w:left")?, side("w:hanging")?);
        self.reader.item(left / hanging.max(1), None);
        let item = self.reader.found.items.last_mut().ok_or("no item")?;
        item.is_by_side = true;
        Ok(())
    }

    /// Boxes are tables of one cell for Word, but not for whoever reads them.
    fn table(&mut self, table: &Node) -> Result<()> {
        let styles = table.values("w:tblStyle", "w:val");
        if styles.first() != Some(&"DocumentTable") {
            return self.children(table);
        }
        for row in table.children.iter().filter(|part| part.name == "w:tr") {
            self.reader.found.rows += 1;
            for cell in row.children.iter().filter(|part| part.name == "w:tc") {
                self.reader.start(Part::Cell);
                self.children(cell)?;
                self.reader.end()?;
            }
        }
        Ok(())
    }
}
