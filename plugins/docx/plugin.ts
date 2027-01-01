// Writes the document as a Word file.
import {
  Document,
  Footer,
  Header,
  type ISectionOptions,
  Packer,
  PageNumber,
  Paragraph,
  TextRun,
} from "docx";
import type {
  Metadata,
  RenderRequest,
} from "../../crates/md-export-contract/types/1/render-request.ts";
import type { RenderResponse } from "../../crates/md-export-contract/types/1/render-response.ts";
import { setNow } from "../shared/clock.ts";
import { answer, lines } from "../shared/messages.ts";
import { withPictures } from "./archive.ts";
import { type Block, finish, onNewPage } from "./blocks.ts";
import { embeddedIn, fontTable } from "./fonts.ts";
import { childrenOf, type Options, type Prepared, Preparing, type View } from "./prepared.ts";
import { footerPlace, otherStyles, points, stylesOf } from "./styles.ts";
import { isRightToLeft, textRuns } from "./text.ts";
import { Theme } from "./theme.ts";
import { Writer } from "./write.ts";
import { drawBand } from "./write/running.ts";
import { escape } from "./xml.ts";

// The library marks files with the time, and links with random names. All it needs of those is that they differ in a file.
setNow(Date.UTC(1980, 0, 1));
let last = 0;
Math.random = () => {
  last = (last * 16_807 + 11) % 2_147_483_647;
  return last / 2_147_483_647;
};

/** The library has no language, nor a date of one's own. */
const properties = ({ title, authors, lang }: Metadata, date: string) => {
  const time = new Date(date).toISOString().replace(/\.\d+/, "");
  const parts = [
    title && `<dc:title>${escape(title)}</dc:title>`,
    authors.length && `<dc:creator>${escape(authors.join("; "))}</dc:creator>`,
    lang && `<dc:language>${escape(lang)}</dc:language>`,
    `<dcterms:created xsi:type="dcterms:W3CDTF">${time}</dcterms:created>`,
    `<dcterms:modified xsi:type="dcterms:W3CDTF">${time}</dcterms:modified>`,
  ];
  return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">${parts.filter(Boolean).join("")}</cp:coreProperties>`;
};

const pageOf = (options: Options, isReversed: boolean, isTurned: boolean) => {
  const margin = points(options.margin);
  const further = points(options.margin + options.indent);
  return {
    size: {
      width: points(options.width),
      height: points(options.height + options.top.margin + options.bottom.margin),
      // With which the library swaps both.
      ...(isTurned && { orientation: "landscape" as const }),
    },
    margin: {
      top: points(options.top.margin),
      right: isReversed ? further : margin,
      bottom: points(options.bottom.margin),
      left: isReversed ? margin : further,
      header: points(options.top.start),
      footer: options.page_numbers ? footerPlace(options) : points(options.bottom.start),
      gutter: 0,
    },
  };
};

const pageNumbers = () => {
  const children = [PageNumber.CURRENT, " / ", PageNumber.TOTAL_PAGES];
  return new Footer({
    children: [new Paragraph({ style: "Footer", children: [new TextRun({ children })] })],
  });
};

/** The document in runs whose pages are turned the same way. A part of a combined document can be in several. */
const runsOf = (nodes: View[], canTurn: boolean) => {
  const pieces = nodes.flatMap((node) => {
    if (node.type !== "part") return [{ node, isStart: false, isEnd: false }];
    const children = node.children.length ? node.children : [undefined];
    return children.map((child, index) => ({
      node: child,
      isStart: index === 0,
      isEnd: index === children.length - 1,
    }));
  });
  const runs: { isTurned: boolean; pieces: typeof pieces }[] = [];
  for (const piece of pieces) {
    const isTurned = canTurn && piece.node?.data?.landscape === true;
    const last = runs.at(-1);
    if (last?.isTurned === isTurned) last.pieces.push(piece);
    else runs.push({ isTurned, pieces: [piece] });
  }
  return runs.length ? runs : [{ isTurned: false, pieces }];
};

/** `id` is a name that no other document has. */
const write = async (prepared: Prepared, request: RenderRequest, id: string) => {
  const { date, metadata, parts, fonts = [] } = request;
  const { root, options, design, header, footer } = prepared;
  const theme = new Theme(design, options);
  const own = await embeddedIn(theme.fonts, fonts);
  const isReversed = metadata.lang !== null && isRightToLeft(metadata.lang);
  const writer = new Writer(prepared, theme, id, isReversed);
  const nodes = childrenOf(root);
  const isCombined = Boolean(parts?.length);
  const role = nodes[0]?.data?.role;
  const hasTitle = role === "cover" || role === "title";
  const title = (isCombined && !hasTitle && metadata.title?.trim()) || undefined;
  const front = title ? [new Paragraph({ style: "Title", children: textRuns(title) })] : [];
  const runs = runsOf(nodes, options.turned !== null);
  const sections = runs.map(({ isTurned, pieces }, at): ISectionOptions => {
    writer.turn(isTurned);
    const body = pieces.flatMap(({ node, isStart, isEnd }, index): Block[] => {
      const next = pieces[index + 1]?.node ?? runs[at + 1]?.pieces[0]?.node;
      const blocks = node ? writer.blocks([node], writer.page, isEnd ? undefined : next) : [];
      if (isEnd) blocks.push(...writer.end());
      // A section starts a page anyway.
      const isFirst = index === 0 && (at > 0 || !front.length);
      return isStart && !isFirst ? onNewPage(blocks) : blocks;
    });
    if (at === runs.length - 1) body.push(...writer.end());
    return {
      properties: {
        page: pageOf(options, isReversed, isTurned),
        // A first page of its own, with nothing around it.
        titlePage: (at === 0 && role === "cover") || undefined,
      },
      headers: header ? { default: new Header({ children: drawBand(writer, header, "top") }) } : {},
      footers: footer
        ? { default: new Footer({ children: drawBand(writer, footer, "bottom") }) }
        : options.page_numbers
          ? { default: pageNumbers() }
          : {},
      children: [...(at === 0 ? front : []), ...finish(body)],
    };
  });
  writer.turn(false);
  const footnotes = writer.footnotes();
  const document = new Document({
    fonts: own.length ? own : undefined,
    styles: stylesOf(options, metadata.lang, theme),
    externalStyles: otherStyles(metadata.lang, writer.boxes, theme, options.font_size),
    numbering: writer.lists.options,
    footnotes,
    sections,
  });
  const file = await Packer.toBuffer(document, undefined, [
    { path: "docProps/core.xml", data: properties({ ...metadata, title: prepared.title }, date) },
    { path: "word/fontTable.xml", data: fontTable(document, theme.fonts.code) },
  ]);
  const output = withPictures(file, writer.pictures.files).toString("base64");
  return { output, warnings: writer.warnings };
};

const preparing = new Preparing();
const run = async () => {
  for await (const line of lines(Bun.stdin.stream())) {
    last = 0;
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- md-export made it, by the contract
    const request = JSON.parse(line) as RenderRequest;
    const { prepared, warnings, errors } = await preparing.prepare(line, request.assets);
    const written =
      prepared &&
      (await write(prepared, request, Bun.hash(line).toString(36)).catch((error: unknown) => {
        // As it is not the document's fault, the log says more.
        console.error(error);
        process.exit(1);
      }));
    const response: RenderResponse = {
      contract: 1,
      ...(written && { output: written.output }),
      errors,
      warnings: [...warnings, ...(written?.warnings ?? [])],
    };
    await answer(response);
  }
  process.exit(); // the other program waits for more
};
void run();
