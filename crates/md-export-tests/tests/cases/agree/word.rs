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
        numbers: [0; 9],
        number: String::new(),
        contents: None,
    };
    walk.node(file.part(DOCUMENT)?)?;
    walk.links = notes.map_or_default(targets);
    if let Some(notes) = file.parts.get(NOTES) {
        // Those with a type are the lines above the notes.
        let is_own = |note: &&Node| note.attribute("w:type").is_empty();
        for note in notes.named("w:footnote").filter(is_own) {
            walk.reader.start(Part::Note);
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
    /// How many numbered headings of each level there were in the part above.
    numbers: [usize; 9],
    /// That of the heading that starts, which Word works out.
    number: String,
    /// The first level of the table of contents that it is in.
    contents: Option<usize>,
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
                let state = node.values("w14:checked", "w14:val");
                self.reader.tick(state.first() == Some(&"1"));
                return Ok(());
            }
            // The number of a note, or the comma between two.
            "w:r" if node.values("w:rStyle", "w:val") == ["FootnoteReference"] => return Ok(()),
            "w:sdt" => {
                self.contents = None;
                self.children(node)?;
                self.contents = None;
                return Ok(());
            }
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
                Part::Link(match link {
                    Some(target) => target.clone(),
                    None => format!("#{}", node.attribute("w:anchor")),
                })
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
                self.reader.item(depth + 1);
            }
            return Ok(Some(level.parse()?));
        }
        if let Some(level) = style.strip_prefix("TOC") {
            let level: usize = level.parse()?;
            let first = *self.contents.get_or_insert(level);
            self.reader.item(level + 1 - first);
        } else if style == "TaskList" {
            let side = |name| -> Result<usize> {
                Ok(node.values("w:ind", name).first().unwrap_or(&"0").parse()?)
            };
            let (left, hanging) = (side("w:left")?, side("w:hanging")?);
            self.reader.item(left / hanging.max(1));
        } else if let Some(depth) = in_list.filter(|_| !is_label) {
            self.reader.item(depth + 1);
        }
        Ok(None)
    }

    /// Boxes are tables of one cell for Word, but not for whoever reads them.
    fn table(&mut self, table: &Node) -> Result<()> {
        let styles = table.values("w:tblStyle", "w:val");
        if styles.first() != Some(&"DocumentTable") {
            return self.children(table);
        }
        for cell in table.children.iter().flat_map(|row| &row.children) {
            if cell.name == "w:tc" {
                self.reader.start(Part::Cell);
                self.children(cell)?;
                self.reader.end()?;
            }
        }
        Ok(())
    }
}
