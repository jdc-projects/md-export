//! Makes the table that Markdown has, a grid of single cells, of one in HTML.

use md_export_contract::{Data, Kind, Node, Position};

use super::{read::Reader, tree::Element};
use crate::{At, Error, limits, transform::fill_rows};

/// The most empty cells that merged and missing ones may leave, as a short document could otherwise ask for any number.
const EMPTY: usize = 500_000;

struct Row<'a> {
    is_head: bool,
    /// Which part of the table it is in, as no cell goes on into the next.
    part: usize,
    cells: Vec<&'a Element>,
    position: Position,
}

impl Reader<'_> {
    pub(super) fn table(&mut self, table: &Element, blocks: &mut Vec<Node>) {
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
        for (index, part) in parts.into_iter().enumerate() {
            if part.name() == "caption" {
                blocks.extend(self.blocks(&part.children));
                continue;
            }
            let found = part.children.iter().map(|id| &elements[*id]);
            rows.extend(found.filter(|row| row.name() == "tr").map(|row| Row {
                is_head: part.name() == "thead",
                part: index,
                cells: {
                    let cells = row.children.iter().map(|id| &elements[*id]);
                    cells
                        .filter(|cell| matches!(cell.name(), "td" | "th"))
                        .collect()
                },
                position: row.position,
            }));
        }
        rows.retain(|row| !row.cells.is_empty());
        let Some(first) = rows.first() else {
            return;
        };
        let is_headless = !first.is_head && first.cells.iter().any(|cell| cell.name() == "td");
        let mut children = self.grid(&rows, is_headless);
        let source = self.source(table).map(|source| source.kind);
        let mut align = match source {
            Some(Kind::Table { align, .. }) => align,
            _ => vec![],
        };
        if self.failed.is_none() {
            fill_rows(&mut align, &mut children);
        }
        blocks.push(Node {
            kind: Kind::Table { align, children },
            position: Some(table.position),
            data: is_headless.then(|| Data {
                headless: true,
                ..Data::default()
            }),
        });
    }

    /// Puts empty cells where others reach over more than one place.
    fn grid(&mut self, rows: &[Row], is_headless: bool) -> Vec<Node> {
        let mut children = vec![];
        let mut grid = Grid::default();
        for (index, row) in rows.iter().enumerate() {
            let is_below = rows
                .get(index + 1)
                .is_some_and(|next| next.part == row.part);
            for (at, cell) in row.cells.iter().enumerate() {
                let node = self.cell(cell, index == 0 && !is_headless);
                let is_last = at + 1 == row.cells.len();
                grid.add(cell, node, is_last, is_below);
            }
            children.push(Node {
                kind: Kind::TableRow {
                    children: grid.end_row(is_below),
                },
                position: Some(row.position),
                data: None,
            });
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
        Node {
            kind: Kind::TableCell {
                children: self.lines(blocks),
            },
            position: Some(cell.position),
            data: None,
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
