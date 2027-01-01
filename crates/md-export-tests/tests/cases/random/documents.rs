//! Makes documents of all that Markdown can hold, in each other.

use proptest::{collection::vec, option, prelude::*, sample::select};

#[derive(Clone, Debug)]
pub(super) enum Inline {
    Word(String),
    Marked(&'static str, Vec<Inline>),
    Tag(&'static str, Vec<Inline>),
    Code(String),
    Link(&'static str, Vec<Inline>),
    Picture(String),
    Break,
    Note(Vec<Block>),
}

/// Whether its task is done, if it is one, and what is in it.
type Item = (Option<bool>, Vec<Block>);

#[derive(Clone, Debug)]
pub(super) enum Block {
    Paragraph(Vec<Inline>),
    Heading(usize, Vec<Inline>),
    List {
        /// The number that it starts at, if it has any.
        start: Option<u32>,
        is_loose: bool,
        items: Vec<Item>,
    },
    Quote(Option<&'static str>, Vec<Block>),
    Code(&'static str, String),
    Table(Vec<Vec<Vec<Inline>>>),
    Rule,
    Details(Vec<Inline>, Vec<Block>),
    Div(&'static str, Vec<Block>),
}

/// Some with what Markdown and HTML have a meaning for, and in other scripts.
fn word() -> impl Strategy<Value = String> {
    prop_oneof![
        12 => "[a-z]{3,9}",
        1 => "[A-Z][a-z]{2,40}",
        1 => select(vec![
            "1.", "#", "*", "_", "a_b_c", "&amp;", "&", "<3", "\\*", "`", "|", "[x]", "!", "~", "$5", "http://a.example/b_c",
            "Größe", "Ελλάδα", "Привет", "“quoted”", "it's", "—", "…", "x²", "→", "☀️", "👩‍💻", "a\u{a0}b", "a\u{ad}b", "a\u{200b}b",
        ])
        .prop_map(Into::into),
        1 => select(vec!["שלום", "(עולם)", "שָׁלוֹם", "السلام", "لا،", "،", "«نَعَمْ»،", "شَكْلٌ.", "é̂", "لَا", "سَلَامٌ", "(שָׁ)،", "١٢٣", "a\u{200f}א\u{200e}b"]).prop_map(Into::into),
    ]
}

fn inlines() -> impl Strategy<Value = Vec<Inline>> {
    let leaf = prop_oneof![
        20 => word().prop_map(Inline::Word),
        2 => "[a-z<&*|]{1,12}".prop_map(Inline::Code),
        1 => "[A-Z][a-z]{2,8}".prop_map(Inline::Picture),
        1 => Just(Inline::Break),
    ];
    let inline = leaf.prop_recursive(2, 6, 3, |inner| {
        let inner = vec(inner, 1..3);
        let links = vec![
            "https://example.com/a?b=c&d",
            "#first",
            "mailto:a@example.com",
            "tel:+441234567890",
            "file:///a",
        ];
        prop_oneof![
            (select(vec!["**", "_", "~~"]), inner.clone())
                .prop_map(|(mark, inside)| Inline::Marked(mark, inside)),
            (
                select(vec!["kbd", "sup", "sub", "mark", "b"]),
                inner.clone()
            )
                .prop_map(|(tag, inside)| Inline::Tag(tag, inside)),
            (select(links), inner).prop_map(|(target, inside)| Inline::Link(target, inside)),
        ]
    });
    vec(inline, 1..5)
}

fn leaves() -> impl Strategy<Value = Block> {
    let cell = prop_oneof![6 => inlines(), 1 => Just(vec![])];
    let table = (1..5_usize, 1..5_usize)
        .prop_flat_map(move |(columns, rows)| vec(vec(cell.clone(), columns), rows));
    prop_oneof![
        6 => inlines().prop_map(Block::Paragraph),
        2 => (1..7_usize, inlines()).prop_map(|(level, inside)| Block::Heading(level, inside)),
        1 => (select(vec!["", "rust", "text"]), "([a-z<&*|]{1,9}[ \n]{1,2}){1,6}").prop_map(|(lang, code)| Block::Code(lang, code)),
        2 => table.prop_map(Block::Table),
        1 => Just(Block::Rule),
    ]
}

pub(super) fn document() -> impl Strategy<Value = Vec<Block>> {
    let block = leaves().prop_recursive(4, 12, 3, |inner| {
        let inner = vec(inner, 1..3);
        let items = vec((option::weighted(0.2, any::<bool>()), inner.clone()), 1..4);
        let kinds = option::of(select(vec!["NOTE", "TIP", "WARNING"]));
        let note = (inlines(), inner.clone()).prop_map(|(mut text, note)| {
            text.push(Inline::Note(note));
            Block::Paragraph(text)
        });
        prop_oneof![
            3 => (option::of(0..200_u32), any::<bool>(), items).prop_map(|(start, is_loose, items)| Block::List { start, is_loose, items }),
            2 => (kinds, inner.clone()).prop_map(|(kind, inside)| Block::Quote(kind, inside)),
            1 => (inlines(), inner.clone()).prop_map(|(label, inside)| Block::Details(label, inside)),
            1 => (select(vec!["center", "right"]), inner).prop_map(|(side, inside)| Block::Div(side, inside)),
            2 => note,
        ]
    });
    vec(block, 1..4)
}

/// As Markdown.
pub(super) fn written(blocks: &[Block]) -> String {
    let mut writer = Writer::default();
    let mut lines = writer.blocks(blocks);
    // A note can have others.
    let mut done = 0;
    while let Some(note) = writer.notes.get(done).cloned() {
        done += 1;
        let inside = writer.blocks(&note);
        lines.push(String::new());
        lines.extend(indented(&format!("[^{done}]: "), "    ", inside));
    }
    lines.join("\n") + "\n"
}

#[derive(Default)]
struct Writer {
    notes: Vec<Vec<Block>>,
}

fn indented(first: &str, rest: &str, lines: Vec<String>) -> Vec<String> {
    let lines = lines.into_iter().enumerate();
    let indent = |(index, line): (usize, String)| {
        let line = if index == 0 {
            first.to_owned() + &line
        } else {
            rest.to_owned() + &line
        };
        line.trim_end().to_owned()
    };
    lines.map(indent).collect()
}

impl Writer {
    fn blocks(&mut self, blocks: &[Block]) -> Vec<String> {
        let mut lines = vec![];
        for block in blocks {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.extend(self.block(block));
        }
        lines
    }

    fn block(&mut self, block: &Block) -> Vec<String> {
        match block {
            Block::Paragraph(inside) => self.line(inside, "\\\n").lines().map(Into::into).collect(),
            Block::Heading(level, inside) => {
                vec!["#".repeat(*level) + " " + &self.line(inside, "<br>")]
            }
            Block::List {
                start,
                is_loose,
                items,
            } => {
                let mark = start.map_or("- ".into(), |start| format!("{start}. "));
                let items: Vec<_> = items.iter().map(|item| self.item(&mark, item)).collect();
                let between = if *is_loose {
                    vec![String::new()]
                } else {
                    vec![]
                };
                items.join(&between[..])
            }
            Block::Quote(kind, inside) => {
                let mut lines: Vec<_> = kind.iter().map(|kind| format!("[!{kind}]")).collect();
                lines.extend(self.blocks(inside));
                indented("> ", "> ", lines)
            }
            Block::Code(lang, code) => {
                let mut lines = vec![format!("```{lang}")];
                lines.extend(code.lines().map(Into::into));
                lines.push("```".into());
                lines
            }
            Block::Table(rows) => self.table(rows),
            Block::Rule => vec!["***".into()],
            Block::Details(label, inside) => {
                let label = self.line(label, "<br>");
                let mut lines = vec![
                    format!("<details><summary>{label}</summary>"),
                    String::new(),
                ];
                lines.extend(self.blocks(inside));
                lines.extend([String::new(), "</details>".into()]);
                lines
            }
            Block::Div(side, inside) => {
                let mut lines = vec![format!("<div align=\"{side}\">"), String::new()];
                lines.extend(self.blocks(inside));
                lines.extend([String::new(), "</div>".into()]);
                lines
            }
        }
    }

    fn table(&mut self, rows: &[Vec<Vec<Inline>>]) -> Vec<String> {
        let mut lines = vec![];
        for row in rows {
            let cells = row
                .iter()
                .map(|cell| self.line(cell, "<br>").replace('|', "\\|"));
            lines.push(format!("| {} |", cells.collect::<Vec<_>>().join(" | ")));
        }
        lines.insert(1, "|".to_owned() + &" --- |".repeat(rows[0].len()));
        lines
    }

    fn item(&mut self, mark: &str, (task, inside): &Item) -> Vec<String> {
        let task = match task {
            Some(true) => "[x] ",
            Some(false) => "[ ] ",
            None => "",
        };
        let indent = " ".repeat(mark.len());
        indented(&(mark.to_owned() + task), &indent, self.blocks(inside))
    }

    fn line(&mut self, inlines: &[Inline], line_break: &str) -> String {
        let parts = inlines.iter().map(|inline| match inline {
            Inline::Word(word) => word.clone(),
            Inline::Marked(mark, inside) => format!("{mark}{}{mark}", self.line(inside, "<br>")),
            Inline::Tag(tag, inside) => format!("<{tag}>{}</{tag}>", self.line(inside, "<br>")),
            Inline::Code(code) => format!("`{code}`"),
            Inline::Link(target, inside) => format!("[{}]({target})", self.line(inside, "<br>")),
            Inline::Picture(alt) => format!("![{alt}](icon.svg)"),
            Inline::Break => line_break.into(),
            Inline::Note(note) => {
                self.notes.push(note.clone());
                format!("[^{}]", self.notes.len())
            }
        });
        parts.collect::<Vec<_>>().join(" ")
    }
}
