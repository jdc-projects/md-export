//! Makes the table that Markdown has, a grid of single cells, of one in HTML.

use md_export_contract::{Align, Data, Kind, Node, Position};

use super::{
    places,
    read::{Reader, align_of},
    tree::Element,
};
use crate::{At, Error, captions, limits, transform::fill_rows};

/// The most empty cells that merged and missing ones may leave, as a short document could otherwise ask for any number.
const EMPTY: usize = 500_000;

struct Row<'a> {
    is_head: bool,
    /// Which part of the table it is in, as no cell goes on into the next.
    part: usize,
    cells: Vec<&'a Element>,
    align: Option<Align>,
    names: Vec<String>,
    position: Position,
}

impl<'a> Reader<'a> {
    pub(super) fn table(&mut self, table: &'a Element, blocks: &mut Vec<Node>) {
        let elements = self.elements;
        let mut parts: Vec<_> = table.children.iter().map(|id| &elements[*id]).collect();
        // A browser puts them in this order.
        parts.sort_by_key(|part| match part.name() {
            "caption" => 0,
            "thead" => 1,
            "tfoot" => 3,
            _ => 2,
        });
        let mut rows = vec![];
        let mut around = vec![];
        let mut caption = None;
        for (index, part) in parts.into_iter().enumerate() {
            if part.name() == "caption" {
                let own = self.caption(part);
                // Of two, the first counts, and the other is text.
                match caption {
                    None => caption = own,
                    Some(_) => blocks.extend(own),
                }
                continue;
            }
            let found = part.children.iter().map(|id| &elements[*id]);
            around.extend_from_slice(&part.names);
            rows.extend(found.filter(|row| row.name() == "tr").map(|row| Row {
                is_head: part.name() == "thead",
                part: index,
                cells: cells_of(row, elements),
                align: align_of(row),
                names: around.drain(..).chain(row.names.iter().cloned()).collect(),
                position: row.position,
            }));
        }
        self.waiting.append(&mut drop_empty(&mut rows, around));
        let Some(first) = rows.first() else {
            blocks.extend(caption);
            return;
        };
        let is_headless = !first.is_head && first.cells.iter().any(|cell| cell.name() == "td");
        let source = self.source(table).map(|source| source.kind);
        let mut align = match source {
            Some(Kind::Table { align, .. }) => align,
            _ => vec![],
        };
        let mut children = self.grid(&rows, is_headless, &align);
        if self.failed.is_none() {
            fill_rows(&mut align, &mut children);
            align_columns(&mut align, &mut children);
        }
        let data = Data {
            headless: is_headless,
            align: align_of(table).or(self.align),
            ..Data::default()
        };
        let drawn = Node {
            kind: Kind::Table { align, children },
            position: Some(table.position),
            data: (data != Data::default()).then_some(data),
        };
        blocks.extend(captions::figure(vec![drawn], caption));
    }

    /// Puts empty cells where others reach over more than one place.
    fn grid(&mut self, rows: &[Row], is_headless: bool, columns: &[Option<Align>]) -> Vec<Node> {
        let mut children = vec![];
        let mut grid = Grid::default();
        for (index, row) in rows.iter().enumerate() {
            let is_below = rows
                .get(index + 1)
                .is_some_and(|next| next.part == row.part);
            for (at, cell) in row.cells.iter().enumerate() {
                let around = self.align;
                let column = columns.get(at).copied().flatten();
                self.align = align_of(cell).or(row.align).or(column).or(around);
                let node = self.cell(cell, index == 0 && !is_headless);
                self.align = around;
                let is_last = at + 1 == row.cells.len();
                grid.add(cell, node, is_last, is_below);
            }
            let mut drawn = Node {
                kind: Kind::TableRow {
                    children: grid.end_row(is_below),
                },
                position: Some(row.position),
                data: None,
            };
            places::add(&mut drawn, row.names.clone());
            children.push(drawn);
            if grid.empty > EMPTY {
                break;
            }
        }
        let widest = children.iter().map(|row| row.children().len()).max();
        let wide = grid.wide.iter().find(|(width, _)| Some(*width) < widest);
        let merged = grid.merged.or(wide.map(|(_, position)| *position));
        if merged.is_some() {
            self.warn(merged, "merged cells of a table become single ones".into());
        }
        self.check_size(grid.empty, &children);
        children
    }

    fn check_size(&mut self, empty: usize, rows: &[Node]) {
        let widths = rows.iter().map(|row| row.children().len());
        let widest = widths.clone().max().unwrap_or_default();
        if empty + widest * rows.len() - widths.sum::<usize>() <= EMPTY {
            return;
        }
        let position = rows.first().and_then(|row| row.position);
        self.failed.get_or_insert(Error::Document {
            at: At::line(position.map_or(1, |position| position.start.line)),
            message: format!("table with more than {EMPTY} empty cells"),
        });
    }

    fn cell(&mut self, cell: &Element, is_header: bool) -> Node {
        let read = |reader: &mut Self| reader.blocks(&cell.children);
        let blocks = if cell.name() == "th" && !is_header {
            self.within_strong(read)
        } else {
            read(self)
        };
        // Often what is in it says so, instead of the cell.
        let mut aligns = blocks.iter().map(Node::align);
        let first = aligns.next().flatten();
        let align = first.filter(|_| aligns.all(|align| align == first));
        let align = align.or(self.align);
        let mut children = self.lines(blocks);
        let mut names = cell.names.clone();
        let left = std::mem::take(&mut self.waiting);
        match children.last_mut() {
            Some(last) => places::add_end(last, left),
            None => names.extend(left),
        }
        let data = Data {
            align,
            names,
            ..Data::default()
        };
        Node {
            kind: Kind::TableCell { children },
            position: Some(cell.position),
            data: (data != Data::default()).then_some(data),
        }
    }
}

fn cells_of<'a>(row: &Element, elements: &'a [Element]) -> Vec<&'a Element> {
    let cells = row.children.iter().map(|id| &elements[*id]);
    cells
        .filter(|cell| matches!(cell.name(), "td" | "th"))
        .collect()
}

/// Leaves it to the column where all of its cells agree, as in Markdown.
fn align_columns(columns: &mut [Option<Align>], rows: &mut [Node]) {
    for (index, column) in columns.iter_mut().enumerate() {
        let cells = || rows.iter().map(|row| &row.children()[index]);
        // One made to fill a place has none.
        let mut aligns = cells()
            .filter(|cell| cell.position.is_some())
            .map(Node::align);
        let first = aligns.next().flatten();
        let is_same = aligns.all(|align| align == first);
        *column = first.filter(|_| is_same);
        for cells in rows.iter_mut().filter_map(Node::children_mut) {
            let cell = &mut cells[index];
            if let Some(data) = cell.data.as_mut().filter(|_| is_same) {
                data.align = None;
            }
            cell.data = cell.data.take().filter(|data| *data != Data::default());
        }
    }
}

/// The cells of the row being read, and what those before leave to it.
#[derive(Default)]
struct Grid {
    cells: Vec<Node>,
    /// For each column, how many more rows a cell reaches down.
    reach: Vec<usize>,
    /// How many cells it has added.
    empty: usize,
    /// The first cell that takes more than one place.
    merged: Option<Position>,
    /// Cells at the end of a row that may do so, with where they start, as they are often wider than the table.
    wide: Vec<(usize, Position)>,
}

impl Grid {
    fn add(&mut self, cell: &Element, node: Node, is_last: bool, is_below: bool) {
        while self
            .reach
            .get(self.cells.len())
            .is_some_and(|rows| *rows > 0)
        {
            self.skip();
        }
        let start = self.cells.len();
        self.cells.push(node);
        let wide = span(cell, "colspan").clamp(1, limits::COLUMNS);
        let tall = span(cell, "rowspan");
        if is_last && wide > 1 {
            self.wide.push((start + 1, cell.position));
        }
        if !is_last {
            self.cells.resize_with(start + wide, empty_cell);
            self.empty += wide - 1;
        }
        if (!is_last && wide > 1) || (is_below && tall != 1) {
            self.merged = self.merged.or(Some(cell.position));
        }
        let end = self.cells.len();
        self.reach.resize(self.reach.len().max(end), 0);
        // None is until the end.
        self.reach[start..end].fill(tall.checked_sub(1).unwrap_or(usize::MAX));
    }

    /// Leaves empty a place that a cell above may reach into.
    fn skip(&mut self) {
        let rows = &mut self.reach[self.cells.len()];
        *rows = rows.saturating_sub(1);
        self.cells.push(empty_cell());
        self.empty += 1;
    }

    fn end_row(&mut self, is_below: bool) -> Vec<Node> {
        let last = self.reach.iter().rposition(|rows| *rows > 0);
        // Those of this row itself count from the next.
        while last.is_some_and(|last| self.cells.len() <= last) {
            self.skip();
        }
        if !is_below {
            self.reach.clear();
        }
        std::mem::take(&mut self.cells)
    }
}

fn empty_cell() -> Node {
    Node {
        kind: Kind::TableCell { children: vec![] },
        position: None,
        data: None,
    }
}

fn span(cell: &Element, name: &str) -> usize {
    let text = cell.attribute(name).unwrap_or_default().trim_ascii();
    text.parse().unwrap_or(1)
}

/// Drops rows that have no cells. Their names, and `waiting`, go to the next row. Gives those that no row is left for.
fn drop_empty(rows: &mut Vec<Row>, mut waiting: Vec<String>) -> Vec<String> {
    rows.retain_mut(|row| {
        waiting.append(&mut row.names);
        let is_drawn = !row.cells.is_empty();
        if is_drawn {
            row.names = std::mem::take(&mut waiting);
        }
        is_drawn
    });
    waiting
}
