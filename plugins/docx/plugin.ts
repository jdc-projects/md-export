// Writes the document as a Word file.
import { Document, Footer, Header, Packer, PageNumber, Paragraph, TextRun } from "docx";
import type {
  Metadata,
  RenderRequest,
} from "../../crates/md-export-contract/types/1/render-request.ts";
import type { RenderResponse } from "../../crates/md-export-contract/types/1/render-response.ts";
import { setNow } from "../shared/clock.ts";
import { answer } from "../shared/messages.ts";
import { finish, onNewPage } from "./blocks.ts";
import { embeddedIn, fontTable } from "./fonts.ts";
import { childrenOf, type Options, prepare, type Prepared } from "./prepared.ts";
import { footerPlace, otherStyles, points, stylesOf } from "./styles.ts";
import { isRightToLeft, textRuns } from "./text.ts";
import { Theme } from "./theme.ts";
import { Writer } from "./write.ts";
import { drawBand } from "./write/running.ts";
import { escape } from "./xml.ts";

const input = await Bun.stdin.text();
// oxlint-disable-next-line typescript/no-unsafe-type-assertion -- md-export made it, by the contract
const { date, metadata, parts, fonts = [] } = JSON.parse(input) as RenderRequest;

// The library marks files with the time, and links with random names. All it needs of those is that they differ.
setNow(Date.UTC(1980, 0, 1));
let last = 0;
Math.random = () => {
  last = (last * 16_807 + 11) % 2_147_483_647;
  return last / 2_147_483_647;
};

/** The library has no language, nor a date of one's own. */
const properties = ({ title, authors, lang }: Metadata) => {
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

const pageOf = (options: Options, isReversed: boolean) => {
  const margin = points(options.margin);
  const further = points(options.margin + options.indent);
  return {
    size: {
      width: points(options.width),
      height: points(options.height + options.top.margin + options.bottom.margin),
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

const write = async (prepared: Prepared) => {
  const { root, options, design, header, footer } = prepared;
  const theme = new Theme(design, options);
  const own = await embeddedIn(theme.fonts, fonts);
  const name = Bun.hash(input).toString(36);
  const isReversed = metadata.lang !== null && isRightToLeft(metadata.lang);
  const writer = new Writer(prepared, theme, name, isReversed);
  const nodes = childrenOf(root);
  const isCombined = Boolean(parts?.length);
  const role = nodes[0]?.data?.role;
  const hasTitle = role === "cover" || role === "title";
  const title = (isCombined && !hasTitle && metadata.title?.trim()) || undefined;
  const front = title ? [new Paragraph({ style: "Title", children: textRuns(title) })] : [];
  const body = nodes.flatMap((node, index) => {
    const blocks = writer.blocks([node], writer.page, nodes[index + 1]);
    if (node.type !== "part") return blocks;
    blocks.push(...writer.end());
    return index || front.length ? onNewPage(blocks) : blocks;
  });
  body.push(...writer.end());
  const footnotes = writer.footnotes();
  const document = new Document({
    fonts: own.length ? own : undefined,
    styles: stylesOf(options, metadata.lang, theme),
    externalStyles: otherStyles(metadata.lang, writer.boxes, theme, options.font_size),
    numbering: writer.lists.options,
    footnotes,
    sections: [
      {
        properties: {
          page: pageOf(options, isReversed),
          // A first page of its own, with nothing around it.
          titlePage: role === "cover" || undefined,
        },
        headers: header
          ? { default: new Header({ children: drawBand(writer, header, "top") }) }
          : {},
        footers: footer
          ? { default: new Footer({ children: drawBand(writer, footer, "bottom") }) }
          : options.page_numbers
            ? { default: pageNumbers() }
            : {},
        children: [...front, ...finish(body)],
      },
    ],
  });
  const file = await Packer.toBuffer(document, undefined, [
    { path: "docProps/core.xml", data: properties({ ...metadata, title: prepared.title }) },
    { path: "word/fontTable.xml", data: fontTable(document, theme.fonts.code) },
  ]);
  return { output: file.toString("base64"), warnings: writer.warnings };
};

const { prepared, warnings, errors } = await prepare(input);
const written =
  prepared &&
  (await write(prepared).catch((error: unknown) => {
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
