// Headers and footers.
import {
  PageNumber,
  Paragraph,
  type ParagraphChild,
  Table,
  TableCell,
  TableRow,
  TextRun,
} from "docx";
import type { Band, Piece } from "../../../crates/md-export-contract/types/1/render-request.ts";
import { bar } from "../pictures.ts";
import type { Look, Place } from "../place.ts";
import { halves, points } from "../styles.ts";
import { textRuns, widthOf } from "../text.ts";
import type { Writer } from "../write.ts";
import { tablePlace } from "./tables.ts";

const SIDES = ["start", "center", "end"] as const;

/** A header or footer: a table, so that each side has a place of its own however much there is. */
export const drawBand = (writer: Writer, band: Band, side: "top" | "bottom") => {
  const { options } = writer.prepared;
  const { indent } = writer.theme;
  const size = options.font_size * band.size;
  const width = points(writer.line);
  const look = {
    size: halves(size),
    color: band.colour ? writer.theme.colour(band.colour) : writer.theme.tones.quiet,
    bold: band.weight === "bold",
  };
  const slots = [band.left ?? [], band.middle ?? [], band.right ?? []];
  const natural = slots.map((slot) => Math.max(1, widthOfPieces(writer, slot, size)));
  const [left = 1, middle = 1, right = 1] = natural;
  const isCentred = slots[1]?.length;
  const shares = isCentred
    ? [Math.max(left, right), middle, Math.max(left, right)]
    : [left, 0, right];
  const all = shares.reduce((sum, share) => sum + share, 0);
  const cells = slots.flatMap((slot, index) => {
    const share = Math.floor((width * (shares[index] ?? 0)) / all);
    return share ? [{ slot, share, alignment: SIDES[index] }] : [];
  });
  const place: Place = { ...writer.page, size, width: Math.floor(width * 0.4) };
  const line = band.line ? writer.theme.edge(band.line) : undefined;
  const edge = line && { ...line, space: 0 };
  const pad = edge ? { [side === "top" ? "bottom" : "top"]: 100 } : {};
  const table = new Table({
    style: "Columns",
    width: { size: width, type: "dxa" },
    columnWidths: cells.map(({ share }) => share),
    layout: "fixed",
    rows: [
      new TableRow({
        children: cells.map(
          ({ slot, share, alignment }) =>
            new TableCell({
              width: { size: share, type: "dxa" },
              verticalAlign: "center",
              margins: pad,
              ...(edge && { borders: { [side === "top" ? "bottom" : "top"]: edge } }),
              children: [
                new Paragraph({
                  alignment,
                  spacing: { before: 0, after: 0, line: 240 },
                  children: slot.flatMap((piece) =>
                    drawPiece(
                      writer,
                      piece,
                      { ...place, width: Math.min(place.width, share) },
                      look,
                    ),
                  ),
                }),
              ],
            }),
        ),
      }),
    ],
    ...tablePlace(writer, { ...place, indent: -points(indent) }),
  });
  const thick = band.bar?.width ?? (band.bar ? 0.75 : 0);
  const { margin } = options.bottom;
  const { height } = writer.pictures;
  const top = side === "top" ? 0 : options.top.margin + height + margin - thick;
  const color = writer.theme.edge(band.bar, writer.theme.tones.text)?.color;
  const bars = thick && color ? [bar(color, writer.line + 2 * options.margin, thick, top)] : [];
  return [
    ...(slots.some((slot) => slot.length) ? [table] : []),
    new Paragraph({ style: "Gap", children: bars }),
  ];
};

const widthOfPieces = (writer: Writer, pieces: Piece[], size: number) => {
  return pieces.reduce((sum, piece) => {
    if ("text" in piece) return sum + widthOf(piece.text) * size;
    if ("page" in piece) return sum + 2 * size;
    const { url, height } = piece.image;
    const picture = writer.prepared.pictures[url];
    return sum + (picture ? (height * picture.width) / picture.height : 0);
  }, 0);
};

const drawPiece = (writer: Writer, piece: Piece, place: Place, look: Look): ParagraphChild[] => {
  if ("text" in piece) return textRuns(piece.text, look);
  if ("page" in piece) {
    const number = piece.page === "number" ? PageNumber.CURRENT : PageNumber.TOTAL_PAGES;
    return [new TextRun({ ...look, children: [number] })];
  }
  const { url, alt, height } = piece.image;
  const image = {
    type: "image",
    url,
    title: null,
    alt,
    data: { height: (height * 96) / 72 },
  } as const;
  // So that text beside it is at its middle.
  const depth = Math.max(0, height / 2 - place.size * 0.35);
  const picture = writer.pictures.draw(image, place, depth);
  return picture ? [picture] : textRuns(alt, look);
};
