use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
    ptr,
};

use md_export_contract::{Align, DETAILS, Data, Kind, Node, Problem, Style, Width};
use md_export_render::{Places, problem_at};

use crate::{code::highlight, notes::Notes, page::Ids};

/// Others could run code, or start a program.
const SCHEMES: [&str; 8] = [
    "http", "https", "mailto", "tel", "sms", "ftp", "irc", "xmpp",
];
/// Those that have a colour of their own.
const BOXES: [&str; 5] = ["note", "tip", "important", "warning", "caution"];

pub(crate) fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

/// The address of an ID in the page, without what a browser would change in it, or read as something else.
pub(crate) fn link_to(id: &str) -> String {
    let mut link = String::from("#");
    for character in id.chars() {
        if character.is_ascii_control() || matches!(character, ' ' | '%' | '`') {
            let _ = write!(link, "%{:02X}", u32::from(character));
        } else {
            link.push(character);
        }
    }
    escape(&link)
}

/// Draws nodes as HTML.
pub(crate) struct Writer<'a> {
    pub(crate) places: &'a Places,
    pub(crate) ids: &'a Ids,
    pub(crate) notes: &'a Notes<'a>,
    /// The attributes of each image, by the address that nodes use.
    pub(crate) pictures: &'a HashMap<String, String>,
    pub(crate) warnings: Vec<Problem>,
    /// The notes that some text before refers to.
    seen: HashSet<&'a str>,
    /// In the contents, headings have neither links nor notes, nor pictures of any size.
    is_brief: bool,
    /// A link cannot hold another.
    is_in_link: bool,
    /// The box of a task, until its text starts.
    checkbox: &'static str,
    html: String,
}

impl<'a> Writer<'a> {
    pub(crate) fn new(
        places: &'a Places,
        ids: &'a Ids,
        notes: &'a Notes<'a>,
        pictures: &'a HashMap<String, String>,
    ) -> Self {
        Self {
            places,
            ids,
            notes,
            pictures,
            warnings: vec![],
            seen: HashSet::new(),
            is_brief: false,
            is_in_link: false,
            checkbox: "",
            html: String::new(),
        }
    }

    pub(crate) fn take(&mut self) -> String {
        std::mem::take(&mut self.html)
    }

    pub(crate) fn brief(&mut self, heading: &'a Node) {
        self.is_brief = true;
        self.inside(heading);
        self.is_brief = false;
    }

    pub(crate) fn part(&mut self, nodes: &'a [Node]) {
        self.put("<div class=\"part\">\n");
        for node in nodes {
            self.draw(node);
        }
        self.put("</div>\n");
    }

    pub(crate) fn inside(&mut self, node: &'a Node) {
        for child in node.children() {
            self.draw(child);
        }
    }

    fn put(&mut self, html: &str) {
        self.html.push_str(html);
    }

    fn wrap(&mut self, tag: &str, node: &'a Node) {
        let _ = write!(self.html, "<{tag}>");
        self.start(node);
        self.inside(node);
        let _ = write!(self.html, "</{tag}>");
    }

    fn block(&mut self, tag: &str, node: &'a Node) {
        self.wrap(tag, node);
        self.put("\n");
    }

    /// Lets links lead here by the names that HTML gave the node.
    fn start(&mut self, node: &Node) {
        let ids = self.ids.get(&ptr::from_ref(node));
        let ids = ids.filter(|_| !self.is_brief).into_iter().flatten();
        let own = usize::from(matches!(node.kind, Kind::Heading { .. }));
        for id in ids.skip(own) {
            let _ = write!(self.html, "<span id=\"{}\"></span>", escape(id));
        }
    }

    pub(crate) fn draw(&mut self, node: &'a Node) {
        // Others have it inside, as the first in a page or box has no space above.
        if let Kind::ThematicBreak
        | Kind::Text { .. }
        | Kind::InlineCode { .. }
        | Kind::Break
        | Kind::Link { .. }
        | Kind::Image { .. }
        | Kind::FootnoteReference { .. } = node.kind
        {
            self.start(node);
        }
        match &node.kind {
            Kind::Root { .. } => self.inside(node),
            Kind::Paragraph { .. } => self.paragraph(node),
            Kind::Heading { depth, .. } => self.heading(node, *depth),
            Kind::ThematicBreak => self.put("<hr/>\n"),
            Kind::Blockquote { .. } => self.block("blockquote", node),
            Kind::List { .. } => self.list(node),
            Kind::Code { lang, value, .. } => {
                let code = highlight(value, lang.as_deref());
                // So that the keyboard can scroll it.
                self.put("<pre tabindex=\"0\">");
                self.start(node);
                let _ = writeln!(self.html, "<code>{code}</code></pre>");
            }
            Kind::Text { value } | Kind::Html { value } => self.text(node, &escape(value)),
            Kind::Emphasis { .. } => self.wrap("em", node),
            Kind::Strong { .. } => self.wrap("strong", node),
            Kind::Delete { .. } => self.wrap("del", node),
            Kind::InlineCode { value } | Kind::Math { value } | Kind::InlineMath { value } => {
                self.text(node, &format!("<code>{}</code>", escape(value)));
            }
            Kind::Break => self.put(if self.is_brief { " " } else { "<br/>\n" }),
            Kind::Link { url, title, .. } => self.link(node, url, title.as_deref()),
            Kind::Image { url, title, alt } => {
                let alt = alt.as_deref().unwrap_or_default();
                self.image(url, title.as_deref(), alt, node.data.as_ref());
            }
            Kind::FootnoteReference { identifier } => self.reference(identifier),
            Kind::Table { align, .. } => self.table(node, align),
            Kind::ContainerDirective {
                name, attributes, ..
            } if name == DETAILS => {
                self.details(node, attributes.title.as_deref(), attributes.open);
            }
            Kind::ContainerDirective {
                name, attributes, ..
            } => self.container(node, name, attributes.title.as_deref()),
            // Notes are at the end, and the others inside what draws them.
            Kind::FootnoteDefinition { .. }
            | Kind::ListItem { .. }
            | Kind::TableRow { .. }
            | Kind::TableCell { .. } => {}
        }
    }

    fn text(&mut self, node: &Node, html: &str) {
        let style = node.data.as_ref().map(|data| &data.style[..]);
        let names = style.unwrap_or_default().iter().map(|style| match style {
            Style::Sub => "sub",
            Style::Sup => "sup",
            Style::Kbd => "kbd",
            Style::Mark => "mark",
        });
        for name in names.clone() {
            let _ = write!(self.html, "<{name}>");
        }
        self.put(html);
        for name in names.rev() {
            let _ = write!(self.html, "</{name}>");
        }
    }

    /// The first of its nodes is what always shows, if it is marked so.
    fn details(&mut self, node: &'a Node, title: Option<&str>, open: bool) {
        self.put(if open {
            "<details open=\"\">\n<summary>"
        } else {
            "<details>\n<summary>"
        });
        self.start(node);
        let label = node.children().first().filter(|first| first.is_label());
        match label {
            Some(label) if matches!(label.kind, Kind::Paragraph { .. }) => {
                self.start(label);
                self.inside(label);
            }
            Some(label) => self.draw(label),
            None => self.put(&escape(title.unwrap_or("Details"))),
        }
        self.put("</summary>\n");
        for child in &node.children()[usize::from(label.is_some())..] {
            self.draw(child);
        }
        self.put("</details>\n");
    }

    fn paragraph(&mut self, node: &'a Node) {
        let is_formula = matches!(node.children(), [only] if self.is_inline(only));
        let class = side(node.align());
        self.put(&if is_formula && class.is_empty() {
            "<p class=\"formula\">".into()
        } else {
            format!("<p{class}>")
        });
        self.start_text();
        self.start(node);
        self.inside(node);
        self.put("</p>\n");
    }

    fn is_inline(&self, node: &Node) -> bool {
        let Kind::Image { url, .. } = &node.kind else {
            return false;
        };
        let picture = self.pictures.get(url);
        picture.is_some_and(|picture| picture.contains(" class=\"inline\""))
    }

    fn heading(&mut self, node: &'a Node, depth: u8) {
        let ids = self.ids.get(&ptr::from_ref(node));
        let id = escape(ids.and_then(|ids| ids.first()).map_or("", String::as_str));
        let _ = write!(self.html, "<h{depth} id=\"{id}\"{}>", side(node.align()));
        self.start(node);
        self.inside(node);
        let _ = writeln!(self.html, "</h{depth}>");
    }

    fn list(&mut self, node: &'a Node) {
        let Kind::List {
            ordered,
            start,
            spread,
            children,
        } = &node.kind
        else {
            return;
        };
        let tag = if *ordered { "ol" } else { "ul" };
        let _ = write!(self.html, "<{tag}");
        if let Some(start) = start.filter(|start| *ordered && *start != 1) {
            let _ = write!(self.html, " start=\"{start}\"");
        }
        self.put(">\n");
        for (index, item) in children.iter().enumerate() {
            let is_task = !checkbox(item).is_empty();
            self.put(if is_task && !ordered {
                "<li class=\"task\">"
            } else {
                "<li>"
            });
            if index == 0 {
                self.start(node);
            }
            self.start(item);
            self.checkbox = checkbox(item);
            self.item(item, *spread);
            self.put("</li>\n");
        }
        let _ = writeln!(self.html, "</{tag}>");
    }

    /// The paragraphs of a list without space between its items are not paragraphs in HTML.
    fn item(&mut self, item: &'a Node, spread: bool) {
        let is_paragraph = |node: &Node| matches!(node.kind, Kind::Paragraph { .. });
        if !item.children().first().is_some_and(is_paragraph) {
            self.start_text();
        }
        let mut after_text = false;
        for child in item.children() {
            let is_text = is_paragraph(child);
            if spread || !is_text || after_text || child.align().is_some() {
                self.draw(child);
            } else {
                self.start_text();
                self.start(child);
                self.inside(child);
                self.put("\n");
            }
            after_text = is_text;
        }
    }

    fn start_text(&mut self) {
        let checkbox = std::mem::take(&mut self.checkbox);
        self.put(checkbox);
    }

    fn link(&mut self, node: &'a Node, url: &str, title: Option<&str>) {
        if self.is_brief || self.is_in_link {
            return self.inside(node);
        }
        let target = match self.places.target(url) {
            Ok(Some(id)) => link_to(&id),
            Ok(None) => escape(url),
            Err(message) => return self.without_link(node, message),
        };
        if let Some(scheme) = scheme(url)
            && !SCHEMES.contains(&scheme.as_str())
        {
            let message = format!("link that a browser may run or not know: {scheme}:");
            return self.without_link(node, message);
        }
        let _ = write!(self.html, "<a href=\"{target}\"");
        self.title(title);
        self.put(">");
        self.is_in_link = true;
        self.inside(node);
        self.is_in_link = false;
        self.put("</a>");
    }

    fn without_link(&mut self, node: &'a Node, message: String) {
        self.warnings.push(problem_at(node, message));
        self.inside(node);
    }

    fn title(&mut self, title: Option<&str>) {
        if let Some(title) = title {
            let _ = write!(self.html, " title=\"{}\"", escape(title));
        }
    }

    fn image(&mut self, url: &str, title: Option<&str>, alt: &str, data: Option<&Data>) {
        let alt = escape(alt);
        let Some(picture) = self.pictures.get(url) else {
            return self.put(&alt);
        };
        if self.is_brief && !picture.contains(" class=\"inline\"") {
            return self.put(&alt);
        }
        let _ = write!(self.html, "<img {picture} alt=\"{alt}\"");
        self.title(title);
        if let Some(size) = data.and_then(size)
            && !picture.contains(" class=\"inline\"")
        {
            let _ = write!(self.html, " style=\"{size}\"");
        }
        self.put("/>");
    }

    fn reference(&mut self, name: &'a str) {
        let Some(number) = self.notes.number(name).filter(|_| !self.is_brief) else {
            return;
        };
        // No heading has a colon in its name.
        let from = if self.seen.insert(name) {
            format!(" id=\"from:{number}\"")
        } else {
            String::new()
        };
        if self.is_in_link {
            let _ = write!(self.html, "<sup{from}>{number}</sup>");
            return;
        }
        let _ = write!(
            self.html,
            "<sup{from}><a href=\"#note:{number}\" role=\"doc-noteref\">{number}</a></sup>"
        );
    }

    /// The notes, each with a way back to the text.
    pub(crate) fn all_notes(&mut self) {
        let notes = self.notes;
        if notes.drawn.is_empty() {
            return;
        }
        self.put("<section class=\"notes\" role=\"doc-endnotes\">\n<ol>\n");
        for (number, (_, note)) in (1..).zip(&notes.drawn) {
            let back = format!(
                " <a href=\"#from:{number}\" role=\"doc-backlink\" aria-label=\"Back to {number}\">\u{21a9}\u{fe0e}</a>"
            );
            let _ = write!(self.html, "<li id=\"note:{number}\">");
            self.inside(note);
            if self.html.ends_with("</p>\n") {
                self.html.truncate(self.html.len() - "</p>\n".len());
                self.put(&back);
                self.put("</p>\n");
            } else {
                self.put(&back);
            }
            self.put("</li>\n");
        }
        self.put("</ol>\n</section>\n");
    }

    fn table(&mut self, node: &'a Node, align: &[Option<Align>]) {
        // So that the keyboard can scroll one that is too wide.
        self.put("<div class=\"table\" tabindex=\"0\">\n");
        self.start(node);
        let _ = writeln!(self.html, "<table{}>", side(node.align()));
        let is_headless = node.data.as_ref().is_some_and(|data| data.headless);
        for (index, row) in node.children().iter().enumerate() {
            let is_header = index == 0 && !is_headless;
            self.put(if is_header {
                "<thead>\n<tr>"
            } else if index == usize::from(!is_headless) {
                "<tbody>\n<tr>"
            } else {
                "<tr>"
            });
            let tag = if is_header { "th" } else { "td" };
            self.cells(row, align, tag);
            self.put(if is_header {
                "</tr>\n</thead>\n"
            } else {
                "</tr>\n"
            });
        }
        if node.children().len() > usize::from(!is_headless) {
            self.put("</tbody>\n");
        }
        self.put("</table>\n</div>\n");
    }

    fn cells(&mut self, row: &'a Node, align: &[Option<Align>], tag: &str) {
        let sides = align.iter().copied().chain(std::iter::repeat(None));
        for (index, (cell, column)) in row.children().iter().zip(sides).enumerate() {
            let class = side(cell.align().or(column));
            let _ = write!(self.html, "<{tag}{class}>");
            if index == 0 {
                self.start(row);
            }
            self.start(cell);
            self.inside(cell);
            let _ = write!(self.html, "</{tag}>");
        }
    }

    fn container(&mut self, node: &'a Node, name: &str, title: Option<&str>) {
        let class = BOXES.iter().find(|known| **known == name);
        let class = class.map_or(String::new(), |name| format!(" {name}"));
        let _ = writeln!(self.html, "<div class=\"box{class}\">");
        self.start(node);
        if let Some(title) = title {
            let title = escape(title);
            let _ = writeln!(self.html, "<p class=\"box-title\">{title}</p>");
        }
        self.inside(node);
        self.put("</div>\n");
    }
}

fn side(align: Option<Align>) -> &'static str {
    match align {
        None => "",
        Some(Align::Left) => " class=\"left\"",
        Some(Align::Center) => " class=\"center\"",
        Some(Align::Right) => " class=\"right\"",
    }
}

/// The style that gives an image the size that the document asks for. One too wide for the page keeps its shape.
fn size(data: &Data) -> Option<String> {
    let width = data.width.map(|width| match width {
        Width::Pixels(width) => format!("{width}px"),
        Width::Percent { percent } => format!("{percent}%"),
    });
    match (data.width, width, data.height) {
        (Some(Width::Pixels(across)), Some(width), Some(height)) => {
            Some(format!("width:{width};aspect-ratio:{across}/{height}"))
        }
        (_, Some(width), Some(height)) => Some(format!("width:{width};height:{height}px")),
        (_, Some(width), None) => Some(format!("width:{width}")),
        (_, None, Some(height)) => Some(format!("height:{height}px;object-fit:contain")),
        (_, None, None) => None,
    }
}

/// What comes before the colon of an address, read as a browser does.
fn scheme(url: &str) -> Option<String> {
    let url: String = url
        .trim_start_matches(|character: char| character <= ' ')
        .chars()
        .filter(|character| !matches!(character, '\t' | '\n' | '\r'))
        .collect();
    let (scheme, _) = url.split_once(':')?;
    let is_scheme = scheme.starts_with(|first: char| first.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "+-.".contains(character));
    is_scheme.then(|| scheme.to_ascii_lowercase())
}

fn checkbox(item: &Node) -> &'static str {
    match item.kind {
        Kind::ListItem {
            checked: Some(true),
            ..
        } => "<input type=\"checkbox\" disabled=\"\" aria-label=\"Done\" checked=\"\"/> ",
        Kind::ListItem {
            checked: Some(false),
            ..
        } => "<input type=\"checkbox\" disabled=\"\" aria-label=\"Not done\"/> ",
        _ => "",
    }
}
