// Boxes, quotes and columns.
import { TableCell, TableRow } from "docx";
import { type Block, finish } from "../blocks.ts";
import { type Place, roomIn } from "../place.ts";
import type { Of, View } from "../prepared.ts";
import {
  barOf,
  cellLook,
  cellPadding,
  FURTHEST,
  type OwnBox,
  points,
  quoteIndent,
  shade,
} from "../styles.ts";
import { textRuns } from "../text.ts";
import type { Writer } from "../write.ts";
import { dotsTo } from "./lines.ts";
import { tablePlace } from "./tables.ts";
import { runsOf } from "./text.ts";

const HEAD_MARGINS = { top: points(3), bottom: points(3) };
/** Above and below what is in one, as in the style of a box. */
const BOX_MARGINS = { top: points(6), bottom: points(6) };
/** How many are in each other, with this one. */
const boxesIn = (node: View): number => {
  const inside = "children" in node ? Math.max(0, ...node.children.map(boxesIn)) : 0;
  return inside + (isBox(node) ? 1 : 0);
};
const isBox = (node: View) =>
  node.type === "blockquote" ||
  (node.type === "containerDirective" &&
    typeof node.data?.marker !== "string" &&
    !hasColumns(node));
const hasColumns = (node: View) =>
  node.type === "containerDirective" && Boolean(node.data?.columns?.length);

/** Word has no paragraph in another, so only quotes of plain text are paragraphs, and others boxes. */
export const drawQuote = (
  writer: Writer,
  node: Of<"blockquote">,
  place: Place,
): Block | Block[] => {
  const isPlain = node.children.every(
    (child) =>
      child.type === "paragraph" &&
      !child.data?.space &&
      !(child.children.length === 1 && child.children[0]?.type === "image"),
  );
  const wanted = points(quoteIndent(writer.prepared.options.font_size, writer.theme));
  const size = place.size * (writer.theme.design.quotes?.size ?? 1);
  // Word has no paragraph whose line is further from its text.
  const isFar = barOf(writer.theme) !== undefined && wanted > points(FURTHEST + 2);
  if (!isPlain || isFar) {
    const pad = writer.theme.design.quotes ? { left: wanted, right: 0 } : undefined;
    return drawBox(writer, node, "QuoteBox", { ...place, size }, [], undefined, pad);
  }
  const room = roomIn(place.width, wanted);
  const indent = { left: place.indent + room };
  const inside = { ...place, width: place.width - room, size };
  return node.children.map((child, index) => {
    writer.startsAt(child);
    return {
      isOpen: index < node.children.length - 1,
      paragraph: {
        style: "Quote",
        children: runsOf(writer, "children" in child ? child.children : [], inside),
        alignment: writer.side(child.data?.align),
        ...((place.indent || room < wanted) && { indent }),
        ...dotsTo(child, place),
      },
    };
  });
};

/** A table of one cell, as Word keeps only the lines of a row on one page. */
export const drawGroup = (
  writer: Writer,
  node: Of<"containerDirective">,
  place: Place,
): Block[] => {
  const inside: View = { ...node, place: null, data: { marker: "" } };
  return drawColumns(writer, { ...node, children: [inside] }, [1], place);
};

export const callout = (writer: Writer, node: Of<"containerDirective">, place: Place): Block => {
  const { style, look } = writer.boxes.add(node.name, node.data?.look);
  return drawBox(writer, node, style, place, titleOf(writer, node, look), look.band);
};

const titleOf = (
  writer: Writer,
  { attributes: { title } }: Of<"containerDirective">,
  { title: color }: OwnBox,
): Block[] => {
  if (!title) return [];
  const children = [...writer.starts(), ...textRuns(title, { color })];
  return [{ paragraph: { style: "CalloutTitle", children } }];
};

/** A table for each row, as Word would draw the lines of a box that starts on a new page on the page before too. */
export const drawColumns = (
  writer: Writer,
  node: Of<"containerDirective">,
  shares: number[],
  place: Place,
): Block[] => {
  const count = shares.length;
  const gap = Math.min(points(place.size), Math.floor(place.width / (4 * count)));
  const all = shares.reduce((sum, share) => sum + share, 0);
  const room = place.width - gap * (count - 1);
  // An empty column between two keeps boxes apart.
  const widths = shares.flatMap((share, index) => [
    ...(index ? [gap] : []),
    Math.floor((room * share) / all),
  ]);
  return Array.from({ length: Math.ceil(node.children.length / count) }, (_, row) => {
    const children = widths.map((width, index) =>
      drawCell(
        writer,
        index % 2 ? undefined : node.children[row * count + index / 2],
        width,
        place,
      ),
    );
    return {
      table: {
        style: "Columns",
        width: { size: widths.reduce((sum, width) => sum + width, 0), type: "dxa" },
        columnWidths: widths,
        layout: "fixed",
        rows: [new TableRow({ children, cantSplit: true })],
        ...tablePlace(writer, place),
      },
    };
  });
};

/** A box is the cell itself, so that all in a row are as tall. */
const drawCell = (writer: Writer, node: View | undefined, size: number, place: Place) => {
  const width = { size, type: "dxa" } as const;
  if (!node) return new TableCell({ width, children: finish([], 0) });
  const inside = { ...place, indent: 0, width: size, isTight: false };
  if (node.type !== "containerDirective" || !isBox(node))
    return new TableCell({ width, children: finish(writer.blocks([node], inside), 0) });
  writer.startsAt(node);
  const { own, cell } = cellLook(node.data?.look, writer.theme);
  // A cell has one background, so that of the title is only as wide as its paragraph.
  const title = titleOf(writer, node, own).map((block): Block =>
    own.band && "paragraph" in block
      ? { paragraph: { ...block.paragraph, shading: shade(own.band) } }
      : block,
  );
  const pad = Math.min(cellPadding("box"), Math.floor(size / 4 / boxesIn(node)));
  const blocks = [...title, ...writer.blocks(node.children, { ...inside, width: size - 2 * pad })];
  const margins = { ...BOX_MARGINS, left: pad, right: pad };
  return new TableCell({ width, ...cell, margins, children: finish(blocks, 0) });
};

/** A table of one cell, which can hold anything. */
const drawBox = (
  writer: Writer,
  node: Extract<View, { children: View[] }>,
  style: string,
  place: Place,
  title: Block[] = [],
  band?: string,
  pad = { left: cellPadding("box"), right: cellPadding("box") },
): Block => {
  const width = { size: place.width, type: "dxa" } as const;
  // Boxes in this one need room too.
  const most = Math.floor(place.width / 4 / boxesIn(node));
  const left = Math.min(pad.left, most);
  const right = Math.min(pad.right, most);
  const inside = { ...place, indent: 0, width: place.width - left - right, isTight: false };
  const own = writer.blocks(node.children, inside);
  // A title on a block of colour is a row of its own.
  const isApart = band !== undefined && title.length > 0;
  const cell = new TableCell({ width, children: finish(isApart ? own : [...title, ...own], 0) });
  const head =
    isApart &&
    new TableRow({
      children: [
        new TableCell({
          width,
          shading: shade(band),
          margins: HEAD_MARGINS,
          children: finish(title, 0),
        }),
      ],
      cantSplit: true,
    });
  return {
    table: {
      style,
      width,
      columnWidths: [place.width],
      layout: "fixed",
      ...((left < pad.left || right < pad.right) && { margins: { left, right } }),
      // Columns that have to go on the next page would leave a sliver of the box on this one.
      rows: [
        ...(head ? [head] : []),
        new TableRow({
          children: [cell],
          cantSplit: Boolean(node.data?.group) || node.children.some(hasColumns),
        }),
      ],
      ...tablePlace(writer, place),
    },
  };
};
