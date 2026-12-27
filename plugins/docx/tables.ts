// How wide the columns of a table are. Word would work it out, but other programs take what the file says.
import type { View } from "./prepared.ts";
import type { Pictures } from "./pictures.ts";
import type { Place } from "./place.ts";
import { cellPadding, points } from "./styles.ts";
import { widthOf } from "./text.ts";

/** Code and bold text are wider. */
const SLACK = 1.12;

/** In twips, without padding. */
type Needs = {
  /** The widest line, the widest part that should not break, and the widest letter. */
  most: number;
  least: number;
  letter: number;
};

const linesOf = (node: View, pictures: Pictures): string[] => {
  switch (node.type) {
    case "text":
    case "inlineCode":
      return [node.value];
    case "break":
      return ["", ""];
    case "footnoteReference":
      return ["00"];
    case "image":
      return [pictures.sizeOf(node.url, UNLIMITED) ? "" : (node.alt ?? "")];
    default:
      return "children" in node ? joined(node.children, pictures) : [""];
  }
};
const joined = (nodes: View[], pictures: Pictures) =>
  nodes.reduce<string[]>(
    (lines, node) => {
      const [first = "", ...more] = linesOf(node, pictures);
      return [...lines.slice(0, -1), (lines.at(-1) ?? "") + first, ...more];
    },
    [""],
  );

const UNLIMITED = { width: Number.POSITIVE_INFINITY, size: 11 };
const widestPicture = (node: View, pictures: Pictures): number => {
  if (node.type === "image") return points(pictures.sizeOf(node.url, UNLIMITED)?.width ?? 0);
  const children = "children" in node ? node.children : [];
  return Math.max(0, ...children.map((child) => widestPicture(child, pictures)));
};

const needsOf = (cell: View, size: number, pictures: Pictures): Needs => {
  const lines = linesOf(cell, pictures);
  const wide = (text: string) => points(widthOf(text) * size * SLACK);
  const letter = Math.max(points(size / 2), ...Array.from(lines.join(""), wide));
  const picture = widestPicture(cell, pictures);
  const words = lines.flatMap((line) => line.split(/(?<=[-/])|\s+/));
  return {
    most: Math.max(picture, letter, ...lines.map(wide)),
    least: Math.max(Math.min(picture, points(72)), letter, ...words.map(wide)),
    letter,
  };
};

const sum = (numbers: number[]) => numbers.reduce((all, number) => all + number, 0);

/** The columns in twips, at most as wide as the place together, with the padding and text size that leave room for text. */
export const columnsOf = (rows: View[][], { width, size }: Place, pictures: Pictures) => {
  const count = Math.max(...rows.map((cells) => cells.length));
  const columns = Array.from({ length: count }, (_, index) => {
    const needs = rows
      .flatMap((cells) => cells[index] ?? [])
      .map((cell) => needsOf(cell, size, pictures));
    const widest = (of: keyof Needs) => Math.max(...needs.map((need) => need[of]));
    return { most: widest("most"), least: widest("least"), letter: widest("letter") };
  });
  const usual = cellPadding("table");
  const most = columns.map((column) => column.most + 2 * usual);
  if (sum(most) <= width) return { columns: most, padding: usual, size };

  const padding = Math.min(usual, Math.floor(width / count / 8));
  const room = width - 2 * padding * count;
  const widths = shared(columns, room).map((column) => Math.floor(column) + 2 * padding);
  const letters = sum(columns.map((column) => column.letter));
  return { columns: widths, padding, size: size * Math.min(1, room / letters) };
};

/** Gives each column its letters, then its words, then its lines, as far as `room` goes. */
const shared = (columns: Needs[], room: number) => {
  const letters = columns.map((column) => column.letter);
  if (sum(letters) >= room) return letters.map((letter) => (letter * room) / sum(letters));
  // One long word may not take the space of all the others.
  const words = columns.map(({ least, letter }) =>
    Math.max(letter, Math.min(least, (2 * room) / columns.length)),
  );
  return sum(words) >= room
    ? between(letters, words, room)
    : between(
        words,
        columns.map((column) => column.most),
        room,
      );
};

/** From `least`, as much of the way to `most` as `room` lets all of them go. */
const between = (least: number[], most: number[], room: number) => {
  const part = (room - sum(least)) / (sum(most) - sum(least) || 1);
  return least.map((column, index) => column + part * ((most[index] ?? 0) - column));
};

/** The columns in the same proportions, as wide as `width` together. */
export const stretched = (columns: number[], width: number) =>
  columns.map((column) => Math.floor((column * width) / sum(columns)));
