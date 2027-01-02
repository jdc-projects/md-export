//! Checks Word files for what makes Word repair or refuse them, or load something by itself, though the rules of the format
//! allow it. Those rules are checked in `looks/word_format.rs`.

mod approved;
mod tree;

use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fmt::Display,
    fs,
    path::Path,
};

use serde::Deserialize;

use crate::{
    Result,
    html::{SAFE_LINKS, check_characters},
    made,
    pdf::squeeze,
};
pub(crate) use approved::approve;
pub(crate) use tree::Node;

pub(crate) const DOCUMENT: &str = "word/document.xml";
pub(crate) const NOTES: &str = "word/footnotes.xml";
/// The only ones: others can run programs or read files.
const FIELDS: [&str; 6] = ["PAGE", "NUMPAGES", "NOTEREF ", "TOC ", "REF label_", "SEQ "];
/// Word's own limit.
const LONGEST_BOOKMARK: usize = 40;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Expect {
    file: String,
    /// Each must appear in the XML of the parts, as it is.
    has: Vec<String>,
    #[serde(default)]
    absent: Vec<String>,
    /// The width and height of each PNG that must be there.
    #[serde(default)]
    pngs: Vec<[u32; 2]>,
}

impl Expect {
    pub(crate) fn check(&self, folder: &Path) -> Result<Vec<u8>> {
        let path = folder.join(&self.file);
        let data = fs::read(path).map_err(|error| format!("{}: {error}", self.file))?;
        let file = Word::read(&data)?;
        file.check()?;
        let all: String = file.texts.values().map(String::as_str).collect();
        if let Some(missing) = self.has.iter().find(|part| !all.contains(*part)) {
            return Err(format!("the file lacks {missing:?}:\n{all}").into());
        }
        if let Some(extra) = self.absent.iter().find(|part| all.contains(*part)) {
            return Err(format!("the file has {extra:?}:\n{all}").into());
        }
        let pngs = file.pngs();
        if let Some(missing) = self.pngs.iter().find(|size| !pngs.contains(size)) {
            return Err(format!("no PNG is {missing:?}, only {pngs:?}").into());
        }
        Ok(data)
    }
}

/// What must be true of any file, with each text in it.
pub(crate) fn check(data: &[u8], expected: &[&String]) -> Result<()> {
    let file = Word::read(data)?;
    file.check()?;
    let all = file.words();
    match expected.iter().find(|text| !all.contains(&words(text))) {
        Some(missing) => Err(format!("the file lacks the text {missing:?}:\n{all}").into()),
        None => Ok(()),
    }
}

/// An archive has the sum and the sizes of each file twice, and programs differ in where they read them.
fn check_heads(data: &[u8]) -> Result<()> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data))?;
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index)?;
        let start = usize::try_from(file.header_start())?;
        let number = |from: usize| -> Result<u64> {
            let bytes = data.get(start + from..start + from + 4).ok_or("no head")?;
            Ok(u32::from_le_bytes(bytes.try_into()?).into())
        };
        let own = [number(14)?, number(18)?, number(22)?];
        if own != [file.crc32().into(), file.compressed_size(), file.size()] {
            return Err(format!("{} has another sum or size in its head", file.name()?).into());
        }
    }
    Ok(())
}

/// Puts it where `mise run test-looks` finds each file that a test makes, to check it by the rules of the format itself.
pub(crate) fn keep(name: &str, data: &[u8]) -> Result<()> {
    let Some(folder) = env::var_os("MD_EXPORT_KEEP_WORD") else {
        return Ok(());
    };
    Ok(fs::write(
        Path::new(&folder).join(format!("{name}.docx")),
        data,
    )?)
}

/// Those that a case has made in its folder.
pub(crate) fn keep_all(name: &str, folder: &Path) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let own = path.file_name().unwrap_or_default().to_string_lossy();
        let name = format!("{name}-{own}");
        if path.is_dir() {
            keep_all(&name, &path)?;
        } else if extension(&own) == "docx" {
            keep(name.trim_end_matches(".docx"), &fs::read(&path)?)?;
        }
    }
    Ok(())
}

/// Without whitespace, or the numbers of lists, notes and pages, which Word draws.
fn words(text: &str) -> String {
    let is_number = |character: char| character.is_ascii_digit() || "./,•◦▪☐☒☑".contains(character);
    squeeze(text).replace(is_number, "")
}

pub(crate) struct Word {
    data: BTreeMap<String, Vec<u8>>,
    texts: BTreeMap<String, String>,
    pub(crate) parts: BTreeMap<String, Node>,
}

impl Word {
    pub(crate) fn read(data: &[u8]) -> Result<Self> {
        check_heads(data)?;
        let entries = made::entries(std::io::Cursor::new(data))?;
        let count = entries.len();
        let data: BTreeMap<_, _> = entries.into_iter().collect();
        if data.len() != count {
            return Err("two parts have one name".into());
        }
        let mut texts = BTreeMap::new();
        let mut parts = BTreeMap::new();
        for (name, data) in &data {
            if ["xml", "rels"].contains(&extension(name)) {
                let text = String::from_utf8(data.clone())?;
                let root = Node::read(&text).map_err(|error| format!("{name}: {error}"))?;
                parts.insert(name.clone(), root);
                texts.insert(name.clone(), text);
            }
        }
        Ok(Self { data, texts, parts })
    }

    /// The size of each, which is at the start of the file.
    fn pngs(&self) -> Vec<[u32; 2]> {
        let files = self
            .data
            .iter()
            .filter(|(name, _)| extension(name) == "png");
        let side = |data: &[u8], at| {
            data.get(at..at + 4).map_or(0, |side| {
                side.iter().fold(0, |all, byte| all << 8 | u32::from(*byte))
            })
        };
        files
            .map(|(_, data)| [side(data, 16), side(data, 20)])
            .collect()
    }

    pub(crate) fn part(&self, name: &str) -> Result<&Node> {
        self.parts
            .get(name)
            .ok_or_else(|| format!("there is no {name}").into())
    }

    fn check(&self) -> Result<()> {
        for text in self.texts.values() {
            check_characters(text)?;
        }
        for (name, root) in &self.parts {
            check_tables(root).map_err(|error| format!("{name}: {error}"))?;
            check_fields(root)?;
        }
        self.check_types()?;
        self.check_relationships()?;
        self.check_ids()?;
        self.check_names()?;
        self.check_fonts()?;
        self.check_pictures()
    }

    /// Each part has a type, by its name or its extension.
    fn check_types(&self) -> Result<()> {
        let types = self.part("[Content_Types].xml")?;
        let names = types.values("Override", "PartName");
        let extensions = types.values("Default", "Extension");
        for name in self
            .data
            .keys()
            .filter(|name| *name != "[Content_Types].xml")
        {
            if !names.contains(&&*format!("/{name}")) && !extensions.contains(&extension(name)) {
                return Err(format!("{name} has no type").into());
            }
        }
        let is_missing = |name: &&&str| !self.data.contains_key(name.trim_start_matches('/'));
        none("no part is called", names.iter().find(is_missing))
    }

    /// Only links lead out of the file, and each that a part uses is there.
    fn check_relationships(&self) -> Result<()> {
        for (name, root) in self
            .parts
            .iter()
            .filter(|(name, _)| extension(name) == "rels")
        {
            unique("a relationship", root.values("Relationship", "Id"))?;
            let (folder, own) = name.split_once("_rels/").ok_or("a .rels is out of place")?;
            for link in root.named("Relationship") {
                self.check_relationship(folder, link)
                    .map_err(|error| format!("{name}: {error}"))?;
            }
            let Some(part) = self
                .parts
                .get(&format!("{folder}{}", own.trim_end_matches(".rels")))
            else {
                continue;
            };
            let known = root.values("Relationship", "Id");
            let used = part
                .all()
                .into_iter()
                .flat_map(|node| ["r:id", "r:embed", "r:link"].map(|name| node.attribute(name)));
            let missing = used
                .into_iter()
                .find(|id| !id.is_empty() && !known.contains(id));
            none("no relationship is called", missing)?;
        }
        Ok(())
    }

    fn check_relationship(&self, folder: &str, link: &Node) -> Result<()> {
        let target = link.attribute("Target");
        if link.attribute("TargetMode") == "External" {
            return check_link(link.attribute("Type"), target);
        }
        // How Word has it if a picture leads to a place in the document.
        if let Some(name) = target.strip_prefix('#') {
            let names = self.part(DOCUMENT)?.values("w:bookmarkStart", "w:name");
            return none(
                "no bookmark is called",
                (!names.contains(&name)).then_some(name),
            );
        }
        let is_there = self.data.contains_key(&format!("{folder}{target}"));
        none("no part is called", (!is_there).then_some(target))
    }

    fn check_ids(&self) -> Result<()> {
        let parts = [self.part(DOCUMENT)?, self.part(NOTES)?];
        let of = |name: &str, attribute: &str| -> Vec<&str> {
            parts
                .iter()
                .flat_map(|part| part.values(name, attribute))
                .collect()
        };
        unique("a drawing", of("wp:docPr", "id"))?;
        let starts = of("w:bookmarkStart", "w:id");
        if unique("a bookmark", starts)? != unique("a bookmark", of("w:bookmarkEnd", "w:id"))? {
            return Err("a bookmark has no start or end".into());
        }
        let names = unique("a bookmark", of("w:bookmarkStart", "w:name"))?;
        none(
            "a bookmark cannot be called",
            names.iter().find(|name| !is_bookmark(name)),
        )?;
        // A link to another file leads to a place that is not in this one.
        let links = parts.iter().flat_map(|part| part.named("w:hyperlink"));
        let mut anchors = links
            .filter(|link| link.attribute("r:id").is_empty())
            .map(|link| link.attribute("w:anchor"));
        none(
            "no bookmark is called",
            anchors.find(|name| !names.contains(name)),
        )?;
        let fields = parts.iter().flat_map(|part| part.named("w:instrText"));
        let mut places = fields.filter_map(|field| {
            let mut words = field.text.split_whitespace();
            match words.next()? {
                "NOTEREF" | "PAGEREF" | "REF" => words.next(),
                "TOC" => words.skip_while(|word| *word != "\\b").nth(1),
                _ => None,
            }
        });
        none(
            "no bookmark is called",
            places.find(|name| !names.contains(name)),
        )
    }

    /// Styles, lists and notes are elsewhere than the text that uses them.
    fn check_names(&self) -> Result<()> {
        let styles = unique(
            "a style",
            self.part("word/styles.xml")?.values("w:style", "w:styleId"),
        )?;
        let numbering = self.part("word/numbering.xml")?;
        let lists = unique("a list", numbering.values("w:num", "w:numId"))?;
        let shapes = unique(
            "a list",
            numbering.values("w:abstractNum", "w:abstractNumId"),
        )?;
        let shape = numbering.values("w:abstractNumId", "w:val");
        none(
            "no list is called",
            shape.iter().find(|id| !shapes.contains(*id)),
        )?;
        for part in self.parts.values() {
            for name in ["w:pStyle", "w:rStyle", "w:tblStyle"] {
                let used = part.values(name, "w:val");
                none(
                    "no style is called",
                    used.iter().find(|name| !styles.contains(*name)),
                )?;
            }
            let used = part.values("w:numId", "w:val");
            none(
                "no list is called",
                used.iter().find(|id| !lists.contains(*id)),
            )?;
        }
        let notes = self.part(NOTES)?;
        let known = unique("a note", notes.values("w:footnote", "w:id"))?;
        let used = unique(
            "a note",
            self.part(DOCUMENT)?.values("w:footnoteReference", "w:id"),
        )?;
        none(
            "no note is called",
            used.iter().find(|id| !known.contains(*id)),
        )?;
        none(
            "a note is in another",
            notes.named("w:footnoteReference").next().map(|_| ""),
        )
    }

    /// Word hides the start of each with its key, so that nobody takes it for a font to install.
    fn check_fonts(&self) -> Result<()> {
        let table = self.part("word/fontTable.xml")?;
        let links = self.part("word/_rels/fontTable.xml.rels")?;
        let known = links.named("Relationship");
        let files: BTreeMap<_, _> = known
            .map(|link| (link.attribute("Id"), link.attribute("Target")))
            .collect();
        let names = ["Regular", "Bold", "Italic", "BoldItalic"];
        let fonts = names.map(|name| format!("w:embed{name}"));
        for font in fonts.iter().flat_map(|name| table.named(name)) {
            let file = files.get(font.attribute("r:id"));
            let file = file.ok_or("a font has no file")?;
            let data = &self.data[&format!("word/{file}")];
            let key = font.attribute("w:fontKey");
            let digits: String = key.chars().filter(char::is_ascii_hexdigit).collect();
            let key = u128::from_str_radix(&digits, 16)?.to_le_bytes();
            let start: Vec<_> = data.iter().zip(key).map(|(byte, key)| byte ^ key).collect();
            if !start.starts_with(&[0, 1, 0, 0]) {
                return Err(format!("{file} is not a font").into());
            }
        }
        let is_said = !self
            .part("word/settings.xml")?
            .values("w:embedTrueTypeFonts", "")
            .is_empty();
        if is_said == files.is_empty() {
            return Err("the settings do not say whether fonts are in the file".into());
        }
        Ok(())
    }

    /// Each is of a kind that Word knows, and an SVG has a PNG for where Word cannot draw it.
    fn check_pictures(&self) -> Result<()> {
        for (name, data) in self
            .data
            .iter()
            .filter(|(name, _)| name.starts_with("word/media/"))
        {
            let start: &[u8] = match extension(name) {
                "png" => b"\x89PNG\r\n",
                "jpg" => b"\xff\xd8\xff",
                "svg" => b"<svg",
                _ => return Err(format!("{name} is of another kind").into()),
            };
            if !data.starts_with(start) {
                return Err(format!("{name} is not what it is called").into());
            }
            if extension(name) != "svg" {
                image::load_from_memory(data).map_err(|error| format!("{name}: {error}"))?;
            }
            // Only some readers need its end.
            if extension(name) == "png" && !data.ends_with(b"IEND\xaeB`\x82") {
                return Err(format!("{name} does not end").into());
            }
            if extension(name) == "svg" && String::from_utf8_lossy(data).contains("<text") {
                return Err(format!("{name} needs fonts").into());
            }
        }
        self.check_drawn(DOCUMENT)?;
        self.check_drawn(NOTES)
    }

    fn check_drawn(&self, part: &str) -> Result<()> {
        let root = self.part(part)?;
        let links = self.parts.get(
            &part
                .replace("word/", "word/_rels/")
                .replace(".xml", ".xml.rels"),
        );
        let targets: BTreeMap<_, _> = links
            .into_iter()
            .flat_map(|links| links.named("Relationship"))
            .map(|link| (link.attribute("Id"), link.attribute("Target")))
            .collect();
        for picture in root.values("a:blip", "r:embed") {
            if targets
                .get(picture)
                .is_none_or(|target| extension(target) == "svg")
            {
                return Err("an SVG is there by itself".into());
            }
        }
        let is_size = |side: &str| side.parse::<u32>().is_ok_and(|side| side > 0);
        let mut sizes = root
            .named("wp:extent")
            .flat_map(|size| ["cx", "cy"].map(|side| size.attribute(side)));
        none(
            "a picture cannot be as large as",
            sizes.find(|side| !is_size(side)),
        )
    }

    fn words(&self) -> String {
        let parts = [DOCUMENT, NOTES]
            .into_iter()
            .filter_map(|name| self.parts.get(name));
        let texts: String = parts
            .flat_map(|part| part.named("w:t"))
            .map(|node| &*node.text)
            .collect();
        words(&texts)
    }
}

fn extension(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or_default()
}

fn check_link(kind: &str, target: &str) -> Result<()> {
    let start = target.split(['/', '?', '#']).next().unwrap_or_default();
    let start = start.to_ascii_lowercase();
    let is_safe = !start.contains(':') || SAFE_LINKS.iter().any(|safe| start.starts_with(safe));
    if kind.ends_with("/hyperlink")
        && is_safe
        && !target.starts_with("//")
        && !target.contains('\\')
    {
        return Ok(());
    }
    Err(format!("a {kind} leads to {target:?}").into())
}

/// Word opens no table with more.
const COLUMNS: usize = 63;
const BLOCKS: [&str; 3] = ["w:p", "w:tbl", "w:sdt"];

fn check_tables(root: &Node) -> Result<()> {
    for node in root.all() {
        if ["w:body", "w:tc", "w:footnote"].contains(&&*node.name) {
            check_blocks(node)?;
        }
        if node.name == "w:tblGrid" && node.children.len() > COLUMNS {
            return Err("a table has too many columns".into());
        }
    }
    Ok(())
}

/// Word repairs a cell that does not end with a paragraph, and joins tables without one between them.
fn check_blocks(node: &Node) -> Result<()> {
    let blocks: Vec<_> = node
        .children
        .iter()
        .map(|child| &*child.name)
        .filter(|name| BLOCKS.contains(name))
        .collect();
    if blocks.windows(2).any(|pair| pair == ["w:tbl", "w:tbl"]) {
        return Err("two tables are not apart".into());
    }
    if blocks.last() == Some(&"w:tbl") || blocks.is_empty() && node.name != "w:body" {
        return Err(format!("<{}> does not end with a paragraph", node.name).into());
    }
    Ok(())
}

/// Each is known, whole, and has text already, as Word asks before it works any out.
fn check_fields(root: &Node) -> Result<()> {
    let is_known = |field: &&Node| {
        FIELDS
            .iter()
            .any(|known| field.text.trim().starts_with(known.trim()))
    };
    let others = ["w:fldSimple", "w:delInstrText"].map(|name| root.named(name).next());
    none(
        "the file has another kind of field",
        others.iter().flatten().next().map(|field| &field.name),
    )?;
    let unknown = root.named("w:instrText").find(|field| !is_known(field));
    none("the file has the field", unknown.map(|field| &field.text))?;
    let mut steps = root.values("w:fldChar", "w:fldCharType").into_iter();
    while let Some(first) = steps.next() {
        if (first, steps.next(), steps.next()) != ("begin", Some("separate"), Some("end")) {
            return Err("a field is not whole".into());
        }
    }
    let asks = root
        .all()
        .into_iter()
        .any(|node| node.name == "w:updateFields" || node.attributes.contains_key("w:dirty"));
    none("Word would ask about", asks.then_some("fields"))
}

fn is_bookmark(name: &str) -> bool {
    let is_part = |character: char| character.is_alphanumeric() || character == '_';
    name.chars().count() <= LONGEST_BOOKMARK
        && name.starts_with(|first: char| first.is_alphabetic() || first == '_')
        && name.chars().all(is_part)
}

fn unique<'a>(what: &str, all: Vec<&'a str>) -> Result<BTreeSet<&'a str>> {
    let mut found = BTreeSet::new();
    for id in all {
        if id.is_empty() || !found.insert(id) {
            return Err(format!("{what} is there twice, or has no name: {id:?}").into());
        }
    }
    Ok(found)
}

fn none(problem: &str, found: Option<impl Display>) -> Result<()> {
    found.map_or(Ok(()), |found| Err(format!("{problem} {found}").into()))
}
