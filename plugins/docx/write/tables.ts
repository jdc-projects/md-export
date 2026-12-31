// Tables.
import { TableCell, TableRow } from "docx";
import { type Block, finish } from "../blocks.ts";
import type { Place } from "../place.ts";
import type { Of, View } from "../prepared.ts";
import { cellPadding, halves } from "../styles.ts";
import { columnsOf, stretched } from "../tables.ts";
import type { Writer } from "../write.ts";
import { dotsTo } from "./lines.ts";
import { runsOf } from "./text.ts";

export const tablePlace = (writer: Writer, place: Place) => {
  return {
    ...(place.indent && { indent: { size: place.indent, type: "dxa" } as const }),
    visuallyRightToLeft: writer.isRightToLeft || undefined,
  };
};

export const drawTable = (writer: Writer, node: Of<"table">, place: Place): Block => {
  const rows = node.children.map((row) => ("children" in row ? row.children : []));
  const { columns: own, padding, size } = columnsOf(rows, place, writer.pictures);
  const look = size < place.size ? { size: halves(size) } : {};
  const { width: wide, align: usual, stripes, header } = writer.theme.design.tables ?? {};
  const align = node.data?.align ?? (usual === "center" ? usual : undefined);
  // Programs do not agree on which side a narrow one is, where text runs from right to left.
  const isStretched = wide === "full" || (writer.isRightToLeft && align !== "center");
  const widths = isStretched ? stretched(own, place.width) : own;
  const hasHeader = !node.data?.headless;
  const cells = (row: View[], number: number) => {
    const block = number === 0 && hasHeader ? writer.theme.block(header ?? {}) : undefined;
    writer.startsAt(node.children[number]);
    return widths.map((width, index) => {
      const cell = row[index];
      writer.startsAt(cell);
      const inside = { ...place, indent: 0, size, width: width - 2 * padding, block };
      const children =
        cell && "children" in cell ? runsOf(writer, cell.children, inside, look) : [];
      const paragraph = {
        style: "TableText",
        alignment: writer.side(cell?.data?.align ?? node.align[index]),
        ...(cell && dotsTo(cell, inside)),
        // A header alone at the end of a page says nothing, and LibreOffice would lose the rows after it.
        keepNext: (number === 0 && hasHeader && rows.length > 1) || undefined,
        children,
      };
      return new TableCell({
        width: { size: width, type: "dxa" },
        children: finish([{ paragraph }]),
      });
    });
  };
  return {
    table: {
      style: "DocumentTable",
      tableLook: { firstRow: hasHeader, noHBand: !stripes, noVBand: true },
      width: { size: widths.reduce((all, width) => all + width, 0), type: "dxa" },
      columnWidths: widths,
      ...(padding < cellPadding("table") && { margins: { left: padding, right: padding } }),
      rows: rows.map((row, index) => {
        const isTall = writer.pictures.isIn(row);
        const isHeader = index === 0 && hasHeader;
        return new TableRow({
          children: cells(row, index),
          // It is there again on each page, so one with a picture would leave no room.
          tableHeader: (isHeader && !isTall) || undefined,
          cantSplit: isHeader || isTall || undefined,
        });
      }),
      alignment: isStretched ? undefined : align,
      ...tablePlace(writer, place),
    },
  };
};
