//! What a design puts around a document: headers, footers, a logo, a cover, and what is above the title.

use std::{collections::HashSet, mem, path::Path};

use jiff::{Timestamp, tz::TimeZone};
use md_export_contract::{
    Align, Asset, Attributes, Band, BandImage, CONTENTS, COVER, Colour, Data, DesignFile,
    HeadingAlign, Kind, Logo, Look, Manifest, Node, PageNumber, Part, Piece, Running, RunningText,
    SUBTITLE, Slots, SubtitleLook, TITLE, Tone, Weight, Width,
};
use serde_json::Value;

use crate::{
    Assets, Directory, Error, Metadata, boxes,
    colours::Colours,
    controls,
    designs::{Drawn, SIZES, line, within},
    headings::{collect_ids, text},
    html::is_note,
    images,
    variables::{self, Values},
};

/// What the logo is called among the pictures, which plugins cannot call theirs.
const LOGO: &str = "logo";
/// Of a logo in a header, in points: 9mm.
const LOGO_HEIGHT: f64 = 25.5;
const LOGO_HEIGHTS: std::ops::RangeInclusive<f64> = 4.0..=100.0;
/// Of the text of a header or footer, of that of the document.
const BAND_SIZE: f64 = 0.85;
/// Characters of a name in one, so that it fits beside others. All of it is on the first page.
const LONGEST: usize = 70;
/// Above what is on a cover, as a multiple of the size of text.
const COVER_SPACE: f64 = 14.0;
/// Of the subtitle, as a multiple of the size of text.
const SUBTITLE_SIZE: f64 = 1.25;
const PIXELS_PER_POINT: f64 = 96.0 / 72.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Frame {
    logo: Option<Picture>,
    header: Option<Template>,
    footer: Option<Template>,
    has_cover: bool,
    above_title: Option<[Vec<Item>; 3]>,
    /// Of the block that the title is on.
    fill: Option<Colour>,
    /// Of the text on that.
    ink: Option<Colour>,
    is_centred: bool,
    subtitle: Option<SubtitleLook<Colour>>,
}

#[derive(Clone, Debug, PartialEq)]
struct Picture {
    asset: Asset,
    alt: String,
    height: f64,
}

/// A header or footer before it is known what the document says. The band has no pieces.
#[derive(Clone, Debug, PartialEq)]
struct Template {
    slots: [Vec<Item>; 3],
    band: Band,
}

impl Template {
    fn is_for_logo(&self) -> bool {
        let mut items = self.slots.iter().flatten().peekable();
        let is_logo = |item: &Item| *item == Item::Field(Field::Logo);
        // One that is empty is so on purpose, and also means no page numbers.
        self.band.bar.is_none() && items.peek().is_some() && items.all(is_logo)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Title,
    Subtitle,
    Authors,
    Date,
    Page,
    Pages,
    Logo,
}

const FIELDS: [(&str, Field); 7] = [
    ("title", Field::Title),
    ("subtitle", Field::Subtitle),
    ("authors", Field::Authors),
    ("date", Field::Date),
    ("page", Field::Page),
    ("pages", Field::Pages),
    ("logo", Field::Logo),
];

pub(crate) fn has_field(name: &str) -> bool {
    FIELDS.iter().any(|(known, _)| *known == name)
}

#[derive(Clone, Debug, PartialEq)]
enum Item {
    Text(String),
    Field(Field),
    /// By its name.
    Variable(String),
}

impl Frame {
    /// `file` has the logo by its real path.
    pub(crate) fn read(
        file: &DesignFile,
        colours: &Colours,
        subtitle: Option<SubtitleLook<Colour>>,
    ) -> Drawn<Self> {
        let first = file.headings.as_ref().and_then(|it| it.h1.as_ref());
        let block = first.and_then(|look| look.fill.as_ref());
        let ink = first.and_then(|look| look.colour.as_ref());
        let logo = logo(file.logo.as_ref())?;
        // A place for one is nothing by itself.
        let is_used = |it: &Template| logo.is_some() || !it.is_for_logo();
        let read = |given: &Option<Running>, at| template(given.as_ref(), at, colours);
        Ok(Self {
            header: read(&file.header, "header")?.filter(is_used),
            footer: read(&file.footer, "footer")?.filter(is_used),
            logo,
            has_cover: file.cover == Some(true),
            above_title: file.above_title.as_ref().map(above_title).transpose()?,
            fill: colours.block(block),
            ink: block.and_then(|_| colours.ink_on(ink, block)),
            is_centred: first.and_then(|look| look.align) == Some(HeadingAlign::Center),
            subtitle,
        })
    }
}

fn above_title(slots: &Slots) -> Drawn<[Vec<Item>; 3]> {
    slots_of([&slots.left, &slots.middle, &slots.right], "above_title")
}

fn slots_of(slots: [&Option<String>; 3], at: &str) -> Drawn<[Vec<Item>; 3]> {
    let [left, middle, right] = slots;
    let read = |text: &Option<String>, side: &str| {
        let text = text.as_deref().unwrap_or_default();
        items(text).map_err(|message| format!("{at}.{side}: {message}"))
    };
    Ok([
        read(left, "left")?,
        read(middle, "middle")?,
        read(right, "right")?,
    ])
}

fn items(text: &str) -> Drawn<Vec<Item>> {
    if text.contains(char::is_control) {
        return Err("must be one line".into());
    }
    let mut clean = text.to_owned();
    controls::clean_all([&mut clean]);
    let text = clean.as_str();
    let mut items = vec![];
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        if let Some((name, after)) = variables::at(rest, before.len()) {
            if !before.is_empty() {
                items.push(Item::Text(before.into()));
            }
            items.push(Item::Variable(name.into()));
            rest = after;
            continue;
        }
        let (name, after) = after.split_once('}').ok_or("a { without a } after it")?;
        let field = FIELDS.iter().find(|(known, _)| *known == name.trim());
        let (_, field) = field.ok_or_else(|| {
            let known = FIELDS.map(|(known, _)| format!("{{{known}}}")).join(", ");
            format!("{{{name}}} is not one of {known}")
        })?;
        if !before.is_empty() {
            items.push(Item::Text(before.into()));
        }
        items.push(Item::Field(*field));
        rest = after;
    }
    if !rest.is_empty() {
        items.push(Item::Text(rest.into()));
    }
    Ok(items)
}

fn template(given: Option<&Running>, at: &str, colours: &Colours) -> Drawn<Option<Template>> {
    let Some(Running::Text(text)) = given else {
        return match given {
            Some(Running::Shown(true)) => Err(format!("{at}: must be a table, or false")),
            _ => Ok(None),
        };
    };
    let RunningText {
        left,
        middle,
        right,
        size,
        weight,
        colour,
        line: edge,
        bar,
    } = &**text;
    let quiet = crate::colours::shade("quiet");
    Ok(Some(Template {
        slots: slots_of([left, middle, right], at)?,
        band: Band {
            size: within(*size, SIZES, &format!("{at}.size"))?.unwrap_or(BAND_SIZE),
            weight: *weight,
            colour: colours.ink(Some(colour.as_ref().unwrap_or(&quiet))),
            line: line(edge.as_ref(), colours, &format!("{at}.line"))?,
            bar: line(bar.as_ref(), colours, &format!("{at}.bar"))?,
            ..Band::default()
        },
    }))
}

fn logo(given: Option<&Logo>) -> Drawn<Option<Picture>> {
    let (file, alt, height) = match given {
        None | Some(Logo::Shown(false)) => return Ok(None),
        Some(Logo::Shown(true)) => return Err("logo: must be a file, or false".into()),
        Some(Logo::File(file)) => (file, None, None),
        Some(Logo::Picture(picture)) => {
            let file = picture.file.as_ref().ok_or("logo.file: missing")?;
            (file, picture.alt.clone(), picture.height)
        }
    };
    let height = within(height.map(|it| it.0), LOGO_HEIGHTS, "logo.height")
        .map_err(|message| format!("{message} points"))?;
    let path = Path::new(file);
    let fail = |message: &str| format!("logo: {}: {message}", path.display());
    let folder = path.parent().unwrap_or(Path::new(""));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let files = Directory::new(folder, folder).map_err(|error| fail(&error.to_string()))?;
    let name = percent_encoding::utf8_percent_encode(&name, percent_encoding::NON_ALPHANUMERIC);
    let mut root = root(vec![node(Kind::Image {
        url: name.to_string(),
        title: None,
        alt: None,
    })]);
    let mut assets = Assets::new();
    let loaded = images::load(&mut root, &files, &[], &mut assets, &mut vec![]);
    loaded.map_err(|error| match error {
        Error::Document { message, .. } => fail(&message),
        error => fail(&error.to_string()),
    })?;
    let asset = assets.into_values().next();
    let mut alt = alt.unwrap_or_default();
    controls::clean_all([&mut alt]);
    Ok(Some(Picture {
        asset: asset.ok_or_else(|| fail("not a picture that every format can show"))?,
        alt,
        height: height.unwrap_or(LOGO_HEIGHT),
    }))
}

/// What a document says of itself.
struct Said {
    title: Option<String>,
    subtitle: Option<String>,
    /// The subtitle, if it goes with the title that is put before the document.
    below_title: Option<String>,
    authors: Option<String>,
    /// Only if it says one.
    date: Option<String>,
    variables: Values,
}

/// What a renderer shows.
#[derive(Clone, Copy)]
struct Shows {
    /// Whether there are pages, and not one long one.
    pages: bool,
    page_numbers: bool,
}

impl Shows {
    fn of(manifest: &Manifest, options: &Value) -> Self {
        let pages = manifest.is_drawing(Part::Page) && options["pages"] != "together";
        Self {
            pages,
            page_numbers: pages && options["page_numbers"] != false,
        }
    }
}

/// A document that is ready but for what goes around it.
pub(crate) struct Whole<'a> {
    pub(crate) root: &'a mut Node,
    pub(crate) parts: &'a mut [usize],
    pub(crate) assets: &'a mut Assets,
    pub(crate) metadata: &'a Metadata,
    pub(crate) variables: &'a Values,
}

impl Frame {
    /// The names of those that it has.
    pub(crate) fn variables(&self) -> impl Iterator<Item = &str> {
        let bands = [&self.header, &self.footer].into_iter().flatten();
        let slots = bands
            .map(|band| &band.slots)
            .chain(&self.above_title)
            .flatten();
        slots.flatten().filter_map(|item| match item {
            Item::Variable(name) => Some(name.as_str()),
            _ => None,
        })
    }

    /// Puts the cover and what is above the title into the document, and gives the header and footer.
    pub(crate) fn put_around(
        &self,
        whole: &mut Whole<'_>,
        manifest: &Manifest,
        options: &Value,
    ) -> [Option<Band>; 2] {
        let metadata = whole.metadata;
        let shows = Shows::of(manifest, options);
        let is_combined = !whole.parts.is_empty();
        let given = metadata.title.as_deref().and_then(one_line);
        let subtitle = metadata.subtitle.as_deref().and_then(one_line);
        let is_title = |node: &Node| match &given {
            Some(given) => one_line(&text(node, whole.assets)).as_ref() == Some(given),
            None => subtitle.is_some(),
        };
        let first = place_of_title(whole.root, is_title).filter(|_| !is_combined);
        // Where there is something before the title.
        let own_place = || {
            let is_free = !is_combined && first.is_none() && !(self.has_cover && given.is_some());
            let mut children = whole.root.children().iter();
            let own = |node: &Node| is_level_1(node) && is_title(node);
            children.position(own).filter(|_| is_free)
        };
        let own_place = own_place();
        let own = || one_line(&text(&whole.root.children()[first?], whole.assets));
        let authors: Vec<_> = metadata
            .authors
            .iter()
            .filter_map(|it| one_line(it))
            .collect();
        let said = Said {
            title: given.or_else(own),
            below_title: subtitle.clone().filter(|_| own_place.is_none()),
            subtitle,
            variables: whole.variables.clone(),
            authors: Some(authors.join(", ")).filter(|authors| !authors.is_empty()),
            date: metadata
                .date
                .map(|date| shown_date(date, metadata.lang.as_deref())),
        };
        if let Some(logo) = &self.logo {
            whole.assets.insert(LOGO.into(), logo.asset.clone());
        }
        self.dress(whole.root);
        if let (Some(place), Some(text), Some(children)) =
            (own_place, &said.subtitle, whole.root.children_mut())
        {
            let mut subtitle = self.dressed(text.clone(), false);
            turn_as(&mut subtitle, &children[place]);
            children.insert(place + 1, subtitle);
        }
        let front = if self.has_cover {
            self.cover(&said, whole.root, first, shows)
        } else {
            self.title_block(&said, whole.root, first, shows)
        };
        let has_front = front.is_some();
        put_before(whole, front.unwrap_or_default(), first, manifest);
        // Without pages, a title or cover right below says the same.
        let is_beside_title = !shows.pages && (has_front || is_combined || first.is_some());
        let is_beside_cover = !shows.pages && has_front && self.has_cover;
        self.bands(&said, shows, is_beside_title, is_beside_cover)
    }

    /// The header and the footer.
    fn bands(
        &self,
        said: &Said,
        shows: Shows,
        is_beside_title: bool,
        is_beside_cover: bool,
    ) -> [Option<Band>; 2] {
        let band = |template: &Option<Template>| {
            let template = template.as_ref()?;
            Some(self.band(template, said, shows, is_beside_title))
        };
        let mut header = band(&self.header);
        if let Some(header) = header.as_mut().filter(|_| is_beside_cover) {
            clear(header);
        }
        let header = header.filter(|band| !is_empty(band) || band.bar.is_some());
        // Without one, a renderer would add page numbers of its own.
        let footer = band(&self.footer).or_else(|| {
            let has_number = header.as_ref().is_some_and(has_page);
            has_number.then(Band::default)
        });
        [header, footer]
    }

    fn band(&self, template: &Template, said: &Said, shows: Shows, is_beside_title: bool) -> Band {
        let [left, middle, right] = template.slots.each_ref().map(|items| {
            let pieces = self.fill(items, said, shows, is_beside_title);
            pieces.into_iter().map(cut).collect()
        });
        let mut band = Band {
            left,
            middle,
            right,
            ..template.band.clone()
        };
        if is_empty(&band) {
            clear(&mut band);
        }
        band
    }

    /// What is in one slot. `is_beside_title` leaves out the title and the subtitle, which are then right below or above.
    fn fill(&self, items: &[Item], said: &Said, shows: Shows, is_beside_title: bool) -> Vec<Piece> {
        let mut pieces = Pieces::default();
        for item in items {
            match item {
                Item::Text(text) => pieces.add_own(text),
                Item::Field(Field::Title | Field::Subtitle) if is_beside_title => pieces.add(None),
                Item::Variable(name) => {
                    let text = said.variables.get(name).cloned();
                    // Only for a try, or with a warning.
                    let text = text.unwrap_or_else(|| format!("{{{{{name}}}}}"));
                    pieces.add(one_line(&text).map(|text| Piece::Text { text }));
                }
                Item::Field(field) => pieces.add(self.piece(*field, said, shows)),
            }
        }
        pieces.all.into_iter().map(|(piece, _)| piece).collect()
    }

    /// What a field stands for, if there is anything to say.
    fn piece(&self, field: Field, said: &Said, shows: Shows) -> Option<Piece> {
        let text = |text: &Option<String>| text.clone().map(|text| Piece::Text { text });
        let page = |page| shows.page_numbers.then_some(Piece::Page { page });
        match field {
            Field::Title => text(&said.title),
            Field::Subtitle => text(&said.subtitle),
            Field::Authors => text(&said.authors),
            Field::Date => text(&said.date),
            Field::Page => page(PageNumber::Number),
            Field::Pages => page(PageNumber::Count),
            Field::Logo => self.logo.as_ref().map(|logo| Piece::Image {
                image: BandImage {
                    url: format!("asset:{LOGO}"),
                    alt: logo.alt.clone(),
                    height: logo.height,
                },
            }),
        }
    }

    /// A page of its own, or the start of a document without pages.
    fn cover(
        &self,
        said: &Said,
        root: &mut Node,
        first: Option<usize>,
        shows: Shows,
    ) -> Option<Vec<Node>> {
        let titles = self.titles(None, said, root, first).unwrap_or_default();
        if titles.is_empty() && said.authors.is_none() && self.logo.is_none() {
            return None;
        }
        let align = self.is_centred.then_some(Align::Center);
        let line = |text: &Option<String>, size| {
            let text = coloured(text.clone()?, Some(quiet()), Some(size));
            Some(paragraph(vec![text], align))
        };
        let logo = self.picture(2.0).map(|logo| paragraph(vec![logo], align));
        let others = [line(&said.authors, 1.2), line(&said.date, 1.0)];
        let others = others.into_iter().flatten();
        let mut front: Vec<_> = logo.into_iter().chain(titles).chain(others).collect();
        if front.first()?.role() == Some(SUBTITLE) {
            let subtitle = front.remove(0); // which keeps its own role
            let group = with_data(directive(COVER, vec![subtitle]), |data| {
                data.marker = Some(String::new());
            });
            front.insert(0, group);
        }
        let data = front.first_mut()?.data.get_or_insert_default();
        data.role = Some(COVER.into());
        if shows.pages {
            data.space = Some(COVER_SPACE);
        }
        let children = root.children_mut().into_iter().flatten().enumerate();
        let mut others = children.filter(|(place, node)| Some(*place) != first && !is_note(node));
        if let Some((_, next)) = others.next() {
            next.data.get_or_insert_default().new_page = true;
        }
        Some(front)
    }

    /// The title below a line of other things and above the subtitle, if there are any.
    fn title_block(
        &self,
        said: &Said,
        root: &mut Node,
        first: Option<usize>,
        shows: Shows,
    ) -> Option<Vec<Node>> {
        let above = self.above_title.as_ref();
        let above = above.and_then(|slots| self.line_above(slots, said, shows));
        if above.is_none() && said.below_title.is_none() {
            return None;
        }
        let mut titles = self.titles(above, said, root, first)?;
        let data = titles.first_mut()?.data.get_or_insert_default();
        data.role.get_or_insert_with(|| TITLE.into());
        Some(titles)
    }

    fn line_above(&self, slots: &[Vec<Item>; 3], said: &Said, shows: Shows) -> Option<Node> {
        // Text has no number of its page.
        let shows = Shows {
            page_numbers: false,
            ..shows
        };
        let slots = slots
            .each_ref()
            .map(|items| self.fill(items, said, shows, true));
        if slots.iter().all(Vec::is_empty) {
            return None;
        }
        let aligns = [None, Some(Align::Center), Some(Align::Right)];
        let has_middle = !slots[1].is_empty();
        let cells = slots.into_iter().zip(aligns);
        let cells = cells
            .enumerate()
            .filter(|(index, _)| *index != 1 || has_middle);
        let cells: Vec<_> = cells
            .map(|(_, (pieces, align))| paragraph(self.inline(pieces), align))
            .collect();
        Some(with_data(directive("columns", cells), |data| {
            data.columns = vec![1.0; if has_middle { 3 } else { 2 }];
        }))
    }

    /// The title with what is right above and below it, on one block of colour if it has one. A document without a heading for
    /// it, or with several, gets the title that it says it has. Without that, there is only a subtitle, if any.
    fn titles(
        &self,
        above: Option<Node>,
        said: &Said,
        root: &Node,
        first: Option<usize>,
    ) -> Option<Vec<Node>> {
        let title = title(said, root, first);
        let fill = self.fill.clone().filter(|_| title.is_some());
        let subtitle = said.below_title.clone();
        let subtitle = subtitle.map(|text| self.dressed(text, fill.is_some()));
        let Some(title) = title else {
            return subtitle.map(|subtitle| vec![subtitle]);
        };
        let is_alone = above.is_none() && subtitle.is_none();
        let titles: Vec<_> = above.into_iter().chain([title]).chain(subtitle).collect();
        let Some(fill) = fill.filter(|_| !is_alone) else {
            return Some(titles);
        };
        let block = with_data(directive(TITLE, titles), |data| {
            data.role = Some(TITLE.into());
            data.group = true;
            data.look = Some(Look {
                fill: Some(fill),
                ..Look::default()
            });
        });
        Some(vec![block])
    }

    /// Gives the subtitles of the parts of a document their look.
    fn dress(&self, root: &mut Node) {
        for node in root.children_mut().into_iter().flatten() {
            let [
                Node {
                    kind: Kind::Text { value },
                    ..
                },
            ] = node.children()
            else {
                continue;
            };
            if node.role() == Some(SUBTITLE) {
                let file = node.file().map(Into::into);
                let dressed = self.dressed(value.clone(), false);
                *node = with_data(dressed, |data| data.file = file);
            }
        }
    }

    fn dressed(&self, text: String, is_on_block: bool) -> Node {
        let look = self.subtitle.clone().unwrap_or_default();
        let colour = if is_on_block {
            self.ink.clone()
        } else {
            Some(look.colour.unwrap_or_else(quiet))
        };
        let mut inside = coloured(text, colour, Some(look.size.unwrap_or(SUBTITLE_SIZE)));
        if look.italic == Some(true) {
            inside = node(Kind::Emphasis {
                children: vec![inside],
            });
        }
        if look.weight == Some(Weight::Bold) {
            inside = node(Kind::Strong {
                children: vec![inside],
            });
        }
        let align = self.is_centred.then_some(Align::Center);
        with_data(paragraph(vec![inside], align), |data| {
            data.role = Some(SUBTITLE.into());
        })
    }

    fn picture(&self, scale: f64) -> Option<Node> {
        let logo = self.logo.as_ref()?;
        let image = node(Kind::Image {
            url: format!("asset:{LOGO}"),
            title: None,
            alt: Some(logo.alt.clone()),
        });
        let height = logo.height * scale * PIXELS_PER_POINT;
        Some(with_data(image, |data| {
            data.height = Some(height);
            data.width = None::<Width>;
        }))
    }

    fn inline(&self, pieces: Vec<Piece>) -> Vec<Node> {
        let node = |piece| match piece {
            Piece::Text { text } => Some(coloured(text, self.ink.clone(), None)),
            Piece::Image { .. } => self.picture(1.0),
            Piece::Page { .. } => None,
        };
        pieces.into_iter().filter_map(node).collect()
    }
}

/// One without a look, for a part of a document that is not together yet.
pub(crate) fn subtitle(text: String) -> Node {
    with_data(
        paragraph(vec![node(Kind::Text { value: text })], None),
        |data| data.role = Some(SUBTITLE.into()),
    )
}

/// The heading that is the title, taken from the document, or else a new one.
fn title(said: &Said, root: &Node, first: Option<usize>) -> Option<Node> {
    if let Some(first) = first {
        return Some(root.children()[first].clone());
    }
    let title = said.title.clone()?;
    let mut taken = HashSet::new();
    collect_ids(root, &mut taken);
    let mut name = String::from("title-page");
    while taken.contains(&name) {
        name.push('-');
    }
    let heading = node(Kind::Heading {
        depth: 1,
        children: vec![node(Kind::Text { value: title })],
    });
    Some(with_data(heading, |data| data.id = Some(name)))
}

/// A slot as it fills. A field with nothing to say takes with it the text beside it, up to a separator.
#[derive(Default)]
struct Pieces {
    /// Each with whether it is text of the template itself.
    all: Vec<(Piece, bool)>,
    is_after_nothing: bool,
}

impl Pieces {
    fn add_own(&mut self, text: &str) {
        let text = match (mem::take(&mut self.is_after_nothing), self.all.is_empty()) {
            (false, _) => text,
            (true, true) => after_separator(text),
            (true, false) => from_separator(text),
        };
        if !text.is_empty() {
            self.all.push((Piece::Text { text: text.into() }, true));
        }
    }

    fn add(&mut self, piece: Option<Piece>) {
        self.is_after_nothing = piece.is_none();
        if let Some(piece) = piece {
            self.all.push((piece, false));
            return;
        }
        if let Some((Piece::Text { mut text }, _)) = self.all.pop_if(|(_, is_own)| *is_own) {
            text.truncate(before_separator(&text).len());
            if !text.is_empty() {
                self.all.push((Piece::Text { text }, true));
            }
        }
    }
}

/// Puts a node on a page that is turned as that of another.
fn turn_as(node: &mut Node, other: &Node) {
    if other.is_landscape() {
        node.data.get_or_insert_default().landscape = Some(true);
    }
}

/// Puts `front` before all, and takes the title away from where it was.
fn put_before(whole: &mut Whole<'_>, front: Vec<Node>, first: Option<usize>, manifest: &Manifest) {
    if front.is_empty() {
        return;
    }
    let mut front = root(front);
    boxes::simplify(&mut front, manifest);
    let mut front = mem::take(front.children_mut().expect("a root has children"));
    let count = front.len();
    let children = whole.root.children_mut().expect("a root has children");
    if let Some(start) = children.iter().find(|node| !is_note(node)) {
        for node in &mut front {
            turn_as(node, start);
        }
    }
    if let Some(first) = first {
        let title = children.remove(first);
        if title.is_on_new_page()
            && let Some(next) = children.get_mut(first)
        {
            next.data.get_or_insert_default().new_page = true;
        }
    }
    children.splice(0..0, front);
    // Those of several documents have no such title.
    for start in whole.parts.iter_mut() {
        *start += count;
    }
}

fn slots(band: &Band) -> [&Vec<Piece>; 3] {
    [&band.left, &band.middle, &band.right]
}

fn is_empty(band: &Band) -> bool {
    slots(band).iter().all(|slot| slot.is_empty())
}

fn has_page(band: &Band) -> bool {
    let mut pieces = slots(band).into_iter().flatten();
    pieces.any(|piece| matches!(piece, Piece::Page { .. }))
}

/// Leaves only the bar.
fn clear(band: &mut Band) {
    *band = Band {
        size: band.size,
        bar: band.bar.take(),
        ..Band::default()
    };
}

/// Where the heading is that is the title of a document: before all but a list of contents, and the only
/// one of its level or the one that `is_title` knows.
fn place_of_title(root: &Node, is_title: impl Fn(&Node) -> bool) -> Option<usize> {
    let children = root.children();
    let count = children.iter().filter(|node| is_level_1(node)).count();
    let is_contents = |node: &Node| {
        let role = node.data.as_ref().and_then(|data| data.role.as_deref());
        role == Some(CONTENTS)
    };
    let mut drawn = children.iter().enumerate();
    let (place, node) = drawn.find(|(_, node)| !is_note(node) && !is_contents(node))?;
    (is_level_1(node) && (count == 1 || is_title(node))).then_some(place)
}

fn is_level_1(node: &Node) -> bool {
    matches!(node.kind, Kind::Heading { depth: 1, .. })
}

/// As a name has it in the middle of other text.
const SEPARATORS: [char; 9] = ['·', '•', '|', '–', '—', ',', ';', '/', ':'];

fn separator(text: &str, from_end: bool) -> Option<(usize, usize)> {
    let is_one = |found: &(usize, char)| SEPARATORS.contains(&found.1);
    let found = if from_end {
        text.char_indices().rfind(is_one)
    } else {
        text.char_indices().find(is_one)
    };
    let found = found.map(|(at, character)| (at, at + character.len_utf8()));
    let wide = || {
        let at = if from_end {
            text.rfind("  ")
        } else {
            text.find("  ")
        };
        at.map(|at| (at, at + 2))
    };
    found.or_else(wide)
}

fn before_separator(text: &str) -> &str {
    separator(text, true).map_or("", |(at, _)| text[..at].trim_end())
}

/// With the separator, and the space before it.
fn from_separator(text: &str) -> &str {
    separator(text, false).map_or("", |(at, _)| &text[text[..at].trim_end().len()..])
}

fn after_separator(text: &str) -> &str {
    separator(text, false).map_or("", |(_, end)| text[end..].trim_start())
}

/// Without line breaks, if it says anything.
pub(crate) fn one_line(text: &str) -> Option<String> {
    let words: Vec<_> = text.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

fn cut(piece: Piece) -> Piece {
    match piece {
        Piece::Text { text } if text.chars().count() > LONGEST => {
            let start: String = text.chars().take(LONGEST).collect();
            let end = start.rfind(' ').filter(|end| *end > LONGEST / 2);
            let start = start[..end.unwrap_or(start.len())].trim_end();
            Piece::Text {
                text: format!("{start}…"),
            }
        }
        piece => piece,
    }
}

/// In words in English, and else as every language can read it.
fn shown_date(date: Timestamp, lang: Option<&str>) -> String {
    let date = TimeZone::UTC.to_datetime(date).date();
    let is_english = lang.is_none_or(|lang| lang.to_lowercase().split('-').next() == Some("en"));
    let format = if is_english { "%-d %B %Y" } else { "%Y-%m-%d" };
    date.strftime(format).to_string()
}

fn quiet() -> Colour {
    let tone = Tone::try_from(String::from("quiet"));
    Colour::One(tone.expect("a name that the contract has"))
}

fn node(kind: Kind) -> Node {
    Node {
        kind,
        position: None,
        data: None,
    }
}

fn with_data(mut node: Node, change: impl FnOnce(&mut Data)) -> Node {
    change(node.data.get_or_insert_default());
    node
}

fn root(children: Vec<Node>) -> Node {
    node(Kind::Root { children })
}

fn directive(name: &str, children: Vec<Node>) -> Node {
    node(Kind::ContainerDirective {
        name: name.into(),
        attributes: Attributes::default(),
        children,
    })
}

fn paragraph(children: Vec<Node>, align: Option<Align>) -> Node {
    with_data(node(Kind::Paragraph { children }), |data| {
        data.align = align;
    })
}

fn coloured(value: String, colour: Option<Colour>, size: Option<f64>) -> Node {
    with_data(node(Kind::Text { value }), |data| {
        data.look = Some(Look {
            colour,
            size,
            ..Look::default()
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_ends_after_a_word() {
        let cut = |text: String| match cut(Piece::Text { text }) {
            Piece::Text { text } => text,
            _ => unreachable!("it stays text"),
        };
        let word = |length: usize| "x".repeat(length);
        assert_eq!(cut(word(LONGEST)), word(LONGEST));
        assert_eq!(cut(word(LONGEST + 1)), word(LONGEST) + "\u{2026}");
        let two = |first: usize| format!("{} {}", word(first), word(LONGEST));
        let half = LONGEST / 2;
        assert_eq!(cut(two(half + 1)), word(half + 1) + "\u{2026}");
        // Too little would be left.
        let whole = format!("{} {}\u{2026}", word(half), word(LONGEST - half - 1));
        assert_eq!(cut(two(half)), whole);
    }
}
