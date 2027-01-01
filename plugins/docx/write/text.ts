// Text, links and pictures in a line.
import {
  Bookmark,
  ExternalHyperlink,
  InternalHyperlink,
  type ParagraphChild,
  Tab,
  TextRun,
} from "docx";
import type { Style } from "../../../crates/md-export-contract/types/1/render-request.ts";
import { forXml, hasRightToLeft } from "../../shared/characters.ts";
import { numberIn } from "../counts.ts";
import { addressOf } from "../links.ts";
import { coloured, isKeyAt, styled, stylesOf } from "../look.ts";
import type { Look, Place } from "../place.ts";
import type { Of, View } from "../prepared.ts";
import { codeSize, halves, linkLook, shade } from "../styles.ts";
import { textRuns } from "../text.ts";
import type { Writer } from "../write.ts";
import { field } from "../xml.ts";

/** Longer ones make Word say that the file is broken. */
const LONGEST_TIP = 260;
/** Between keys, as Word would draw one box around both. */
const THIN_SPACE = "\u2009";
/** At both ends of a badge, in its colour. No line breaks there. */
const BADGE_SPACE = "\u202f";
export const textOf = (node: View): string => {
  if ("value" in node) return node.value;
  return "children" in node ? node.children.map(textOf).join("") : "";
};

export const runsOf = (
  writer: Writer,
  nodes: View[],
  place: Place,
  look: Look = {},
): ParagraphChild[] => {
  const starts = writer.starts();
  const runs = nodes.flatMap((node, index) => {
    writer.startsAt(node);
    const runs = [...writer.starts(), ...inline(writer, node, place, look)];
    const isApart = isKeyAt(nodes[index - 1], -1) && isKeyAt(node, 0);
    return isApart ? [new TextRun(THIN_SPACE), ...runs] : runs;
  });
  return [...starts, ...runs];
};

export const inline = (writer: Writer, node: View, place: Place, look: Look): ParagraphChild[] => {
  switch (node.type) {
    case "text":
      return drawText(writer, node, place, look);
    case "inlineCode":
    case "inlineMath":
    case "math":
      return drawText(writer, node, place, look, "Code");
    case "emphasis":
      return runsOf(writer, node.children, place, { ...look, italics: true });
    case "strong":
      return runsOf(writer, node.children, place, { ...look, bold: true });
    case "delete":
      return runsOf(writer, node.children, place, { ...look, strike: true });
    case "break":
      return [new TextRun({ break: 1 })];
    case "link":
      return drawLink(writer, node, place, look);
    case "image":
      return drawImage(writer, node, place, look);
    case "footnoteReference":
      return writer.isInNote
        ? writer.notes.again(node.identifier)
        : writer.notes.refer(node.identifier);
    default:
      return "children" in node ? runsOf(writer, node.children, place, look) : [];
  }
};

const drawText = (
  writer: Writer,
  node: Of<"text" | "inlineCode" | "inlineMath" | "math">,
  place: Place,
  look: Look,
  own = look.style,
) => {
  if (node.data?.filler) return [new TextRun({ children: [new Tab()] })];
  const styles = stylesOf(node);
  const style = styles.includes("kbd") ? "HTMLKeyboard" : own;
  // Text can only have one style.
  const link = look.style === "Hyperlink" && style !== look.style ? linkLook(writer.theme) : {};
  const scale = node.data?.look?.size;
  const around = place.size * (scale ?? 1);
  const isOther = around !== writer.prepared.options.font_size;
  const isCode = style === "HTMLKeyboard" || style === "Code";
  const size = isCode && isOther ? codeSize(around) : scale ? halves(around) : look.size;
  const all = {
    ...styled({ ...look, ...link, style, size }, styles, around),
    ...onBlock(writer, place, look, styles, style),
    ...coloured(node, writer.theme),
  };
  const { fill } = node.data?.look ?? {};
  const pad = (beside = "") =>
    fill
      ? [
          new TextRun({
            ...all,
            text: BADGE_SPACE,
            rightToLeft: hasRightToLeft(beside) || undefined,
          }),
        ]
      : [];
  const runs = counted(writer, node, all) ?? textRuns(node.value, all);
  return [...pad(node.value[0]), ...runs, ...pad(node.value.at(-1))];
};

/** Text with a number that Word counts, or that says what such text does, so that both stay right when the file changes. */
const counted = (
  writer: Writer,
  node: View & { value: string },
  look: Look,
): ParagraphChild[] | undefined => {
  if (writer.isInContents) return undefined;
  const own = writer.counts.of(node);
  if (own) {
    const {
      before,
      field: count,
      number,
    } = numberIn(node.value, own.kind, node.data?.count?.byChapter ?? false);
    const children = [...textRuns(before, look), ...field(count, number, look)];
    return [new Bookmark({ id: own.bookmark, children })];
  }
  const other = node.data?.label && writer.target ? writer.counts.at(writer.target) : undefined;
  return other && field(`REF ${other.bookmark} \\h \\* MERGEFORMAT`, node.value, look);
};

/** On a block of colour, the colours that links and backgrounds have elsewhere may be unreadable. */
const onBlock = (
  writer: Writer,
  { block }: Place,
  look: Look,
  styles: Style[],
  style: string | undefined,
): Look => {
  const isOnOwn = styles.includes("kbd") || styles.includes("mark");
  if (isOnOwn && writer.theme.hasDesign) return { color: writer.theme.tones.text };
  if (!block) return {};
  return {
    ...(look.style === "Hyperlink" && { color: block.ink }),
    ...(style === "Code" && { shading: shade(block.fill) }),
  };
};

const drawImage = (
  writer: Writer,
  node: Of<"image">,
  place: Place,
  look: Look,
): ParagraphChild[] => {
  const picture = writer.pictures.draw(node, place);
  return picture ? [picture] : textRuns(node.alt ?? "", look);
};

const drawLink = (writer: Writer, node: Of<"link">, place: Place, look: Look): ParagraphChild[] => {
  if (writer.isInContents || writer.isInLink) return runsOf(writer, node.children, place, look);
  if (node.data?.page && node.target) {
    const page = `PAGEREF ${writer.bookmark(node.target)} \\h`;
    return field(page, node.children.map(textOf).join(""), look);
  }
  let link: string | undefined;
  try {
    link = node.target === null ? addressOf(node.url) : undefined;
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    writer.warnings.push({ message, line: node.line, file: node.file });
    return runsOf(writer, node.children, place, look);
  }
  writer.isInLink = true;
  writer.target = node.target;
  const children = runsOf(writer, node.children, place, { ...look, style: "Hyperlink" });
  writer.isInLink = false;
  writer.target = null;
  if (link === undefined)
    return [new InternalHyperlink({ anchor: writer.bookmark(node.target ?? ""), children })];
  const tip = forXml(node.title ?? "");
  const tooltip = tip && tip.length <= LONGEST_TIP ? tip : undefined;
  return [new ExternalHyperlink({ link, children, tooltip })];
};
