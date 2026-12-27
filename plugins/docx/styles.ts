// The styles of the document. All that it looks like is here, so that changing one in Word changes the document.
import {
  type IBaseParagraphStyleOptions,
  type IParagraphStyleOptions,
  type IStylesOptions,
  UnderlineType,
} from "docx";
import type { Options } from "./prepared.ts";
import { isRightToLeft, withRegion } from "./text.ts";

export const WORD = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
/** Which Word has on Windows and macOS. */
export const CODE_FONT = "Consolas";
/** It looks larger than others. */
const CODE_SCALE = 0.9;
/** As in a PDF, the sizes of headings go with that of the text. */
const HEADINGS = [1.7, 1.35, 1.15, 1, 1, 1];
const INK = "1F2328";
const FAINT = "59636E";
const LINE = "D1D9E0";
/** What a link has, also where it has another style. */
export const LINK_LOOK = { color: "0550AE", underline: { type: UnderlineType.SINGLE } };

/** Those that have a colour of their own, and the colour of any other. */
const BOXES = {
  Note: "0969DA",
  Tip: "1A7F37",
  Important: "8250DF",
  Warning: "9A6700",
  Caution: "CF222E",
};
const OTHER_BOX = "787878";

export const points = (size: number) => Math.round(size * 20);
export const halves = (size: number) => Math.max(2, Math.round(size * 2));

/** The size of code in text of this size, as Word counts it. */
export const codeSize = (size: number) => halves(size * CODE_SCALE);
export const headingSize = (depth: number, size: number) => size * (HEADINGS[depth - 1] ?? 1);

/** The style of a box, and the colour of its title. */
export const boxOf = (name: string) => {
  const known = Object.entries(BOXES).find(([box]) => box.toLowerCase() === name);
  return known ? { style: `Callout${known[0]}`, colour: known[1] } : OTHER;
};
const OTHER = { style: "Callout", colour: OTHER_BOX };

/** What a colour is over white, with this much of it. */
const tint = (colour: string, share: number) =>
  [0, 2, 4]
    .map((at) => 255 - (255 - Number.parseInt(colour.slice(at, at + 2), 16)) * share)
    .map((part) => Math.round(part).toString(16).padStart(2, "0"))
    .join("")
    .toUpperCase();

/** Space around code, in the colour of its background. */
export const CODE_PADDING = 6;
export const QUOTE_INDENT = 12;
const BOX_PADDING = 9;
const CELL_PADDING = { x: 5, y: 3 };
export const cellPadding = (kind: "box" | "table") =>
  points(kind === "box" ? BOX_PADDING : CELL_PADDING.x);

const tableStyle = (id: string, name: string, properties: string) =>
  `<w:style w:type="table" w:customStyle="1" w:styleId="${id}"><w:name w:val="${name}"/><w:basedOn w:val="TableNormal"/><w:uiPriority w:val="99"/>${properties}</w:style>`;
const margins = (x: number, y: number) =>
  `<w:tblCellMar><w:top w:w="${points(y)}" w:type="dxa"/><w:left w:w="${points(x)}" w:type="dxa"/><w:bottom w:w="${points(y)}" w:type="dxa"/><w:right w:w="${points(x)}" w:type="dxa"/></w:tblCellMar>`;
const line = (side: string, colour: string, size = 4) =>
  `<w:${side} w:val="single" w:sz="${size}" w:space="0" w:color="${colour}"/>`;

const boxStyle = (id: string, name: string, colour: string) =>
  tableStyle(
    id,
    name,
    `<w:tblPr><w:tblBorders>${line("left", colour, 24)}</w:tblBorders>${margins(BOX_PADDING, 6)}</w:tblPr><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="${tint(colour, 0.07)}"/></w:tcPr>`,
  );

const tableStyles = () => [
  tableStyle(
    "DocumentTable",
    "Document Table",
    `<w:tblPr><w:tblBorders>${["top", "left", "bottom", "right", "insideH", "insideV"].map((side) => line(side, LINE)).join("")}</w:tblBorders>${margins(CELL_PADDING.x, CELL_PADDING.y)}</w:tblPr><w:tblStylePr w:type="firstRow"><w:rPr><w:b/><w:bCs/></w:rPr><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="F6F8FA"/></w:tcPr></w:tblStylePr>`,
  ),
  tableStyle(
    "QuoteBox",
    "Quote Box",
    `<w:tblPr><w:tblBorders>${line("left", LINE, 18)}</w:tblBorders>${margins(BOX_PADDING, 0)}</w:tblPr>`,
  ),
  boxStyle(OTHER.style, "Callout", OTHER_BOX),
  ...Object.entries(BOXES).map(([name, colour]) =>
    boxStyle(`Callout${name}`, `Callout ${name}`, colour),
  ),
];

const heading = (depth: number, size: number): IBaseParagraphStyleOptions => ({
  name: `heading ${depth}`,
  basedOn: "Normal",
  next: "Normal",
  quickFormat: true,
  uiPriority: 9,
  paragraph: {
    keepNext: true,
    keepLines: true,
    outlineLevel: depth - 1,
    spacing: {
      before: points(size * (depth < 3 ? 1.6 : 1.2)),
      after: points(size * 0.5),
      line: 252,
    },
  },
  run: {
    size: halves(headingSize(depth, size)),
    bold: true,
    italics: depth === 5,
    color: depth === 6 ? FAINT : INK,
  },
});

/** Each is based on Normal. */
const paragraphStyles = (options: Options, isReversed: boolean): IParagraphStyleOptions[] => {
  const size = options.font_size;
  const [codeInk, codeFill] = options.dark_code ? ["E6EDF3", "0D1117"] : [INK, "F6F8FA"];
  const edge = { style: "single", size: 4, space: CODE_PADDING, color: codeFill } as const;
  const bar = { style: "single", size: 18, space: QUOTE_INDENT - 2, color: LINE } as const;
  const bullets = { contextualSpacing: true, spacing: { after: points(size * 0.7) } };
  const styles: Array<Omit<IParagraphStyleOptions, "basedOn">> = [
    {
      id: "Quote",
      name: "Quote",
      uiPriority: 29,
      quickFormat: true,
      paragraph: {
        indent: { left: points(QUOTE_INDENT) },
        // Where a line starts, which Word swaps for an indent but not for a border.
        border: { [isReversed ? "right" : "left"]: bar },
      },
    },
    { id: "ListBullet", name: "List Bullet", uiPriority: 99, paragraph: bullets },
    { id: "ListNumber", name: "List Number", uiPriority: 99, paragraph: bullets },
    {
      id: "DetailsLabel",
      name: "Details Label",
      quickFormat: true,
      next: "Normal",
      paragraph: { keepNext: true, spacing: { after: points(size * 0.4) } },
    },
    { id: "ListContinue", name: "List Continue", uiPriority: 99 },
    { id: "TaskList", name: "Task List", quickFormat: true, paragraph: bullets },
    {
      id: "CodeBlock",
      name: "Code Block",
      quickFormat: true,
      paragraph: {
        indent: { left: points(CODE_PADDING), right: points(CODE_PADDING) },
        border: { top: edge, left: edge, bottom: edge, right: edge },
        shading: { type: "clear", color: "auto", fill: codeFill },
        spacing: {
          before: points(size * 0.8),
          after: points(size * 1.2),
          line: 252,
        },
      },
      run: { font: CODE_FONT, size: codeSize(size), color: codeInk, noProof: true },
    },
    {
      id: "Formula",
      name: "Formula",
      quickFormat: true,
      paragraph: { alignment: "center" },
    },
    {
      id: "TableText",
      name: "Table Text",
      quickFormat: true,
      paragraph: { spacing: { before: 0, after: 0, line: 252 } },
    },
    {
      id: "CalloutTitle",
      name: "Callout Title",
      quickFormat: true,
      next: "Normal",
      paragraph: { keepNext: true, spacing: { after: points(size * 0.3) } },
      run: { bold: true },
    },
    {
      id: "HorizontalLine",
      name: "Horizontal Line",
      next: "Normal",
      paragraph: {
        border: { bottom: { style: "single", size: 6, space: 1, color: LINE } },
        spacing: { before: 0, after: points(size * 1.1), line: 120, lineRule: "exact" },
      },
      run: { size: 4 },
    },
    {
      id: "Gap",
      name: "Gap",
      paragraph: { spacing: { before: 0, after: 0, line: points(size * 0.7), lineRule: "exact" } },
      run: { size: 4 },
    },
    {
      id: "Footer",
      name: "footer",
      uiPriority: 99,
      paragraph: { alignment: "center", spacing: { before: 0, after: 0, line: 240 } },
      run: { size: footerSize(options), color: FAINT },
    },
    ...HEADINGS.map((_, index) => ({
      id: `TOC${index + 1}`,
      name: `toc ${index + 1}`,
      uiPriority: 39,
      next: "Normal",
      paragraph: {
        indent: { left: points(index * size), right: points(size * 3) },
        rightTabStop: points(options.line),
        spacing: { after: points(size * 0.3) },
      },
    })),
  ];
  return styles.map((style) => ({ ...style, basedOn: "Normal" }));
};

/** Small enough for the margin. */
const footerSize = ({ font_size: size, margin }: Options) =>
  halves(Math.min(size, margin / 2) * 0.9);
/** How far the page number is from the edge of the paper, for it to be in the middle of the margin. */
export const footerPlace = (options: Options) =>
  Math.max(0, points((options.margin - footerSize(options) * 0.65) / 2));

const isReversed = (language: string | null) => language !== null && isRightToLeft(language);

/** Those that the library has no way to write. */
export const otherStyles = (language: string | null) => {
  const styles = [
    `<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/>${isReversed(language) ? "<w:pPr><w:bidi/></w:pPr>" : ""}</w:style>`,
    '<w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/><w:unhideWhenUsed/></w:style>',
    ...tableStyles(),
  ];
  return `<w:styles xmlns:w="${WORD}">${styles.join("")}</w:styles>`;
};

export const stylesOf = (options: Options, language: string | null): IStylesOptions => {
  const size = options.font_size;
  const font = {
    ascii: options.font,
    hAnsi: options.font,
    cs: options.font,
    eastAsia: options.font,
  };
  const region = language === null ? undefined : withRegion(language);
  const [heading1, heading2, heading3, heading4, heading5, heading6] = HEADINGS.map((_, index) =>
    heading(index + 1, size),
  );
  return {
    default: {
      document: {
        run: {
          font,
          size: halves(size),
          language: region ? { value: region, eastAsia: region, bidirectional: region } : undefined,
        },
        paragraph: { spacing: { after: points(size * 0.7), line: 271 } },
      },
      title: {
        name: "Title",
        basedOn: "Normal",
        next: "Normal",
        quickFormat: true,
        uiPriority: 10,
        paragraph: { keepNext: true, spacing: { before: 0, after: points(size * 1.4), line: 252 } },
        run: { size: halves(size * 2.2), bold: true, color: INK },
      },
      heading1,
      heading2,
      heading3,
      heading4,
      heading5,
      heading6,
      caption: {
        name: "caption",
        basedOn: "Normal",
        next: "Normal",
        uiPriority: 35,
        quickFormat: true,
        run: { size: halves(size * 0.9), italics: false, color: FAINT },
      },
      hyperlink: { run: LINK_LOOK },
      footnoteText: {
        paragraph: { spacing: { after: points(size * 0.2), line: 240 } },
        run: { size: halves(size * 0.9) },
      },
    },
    paragraphStyles: paragraphStyles(options, isReversed(language)),
    characterStyles: [
      {
        id: "Code",
        name: "Code",
        basedOn: "DefaultParagraphFont",
        quickFormat: true,
        run: {
          font: CODE_FONT,
          size: codeSize(size),
          noProof: true,
          shading: { type: "clear", color: "auto", fill: "EFF1F3" },
        },
      },
      {
        id: "HTMLKeyboard",
        name: "HTML Keyboard",
        basedOn: "DefaultParagraphFont",
        uiPriority: 99,
        run: {
          font: CODE_FONT,
          size: codeSize(size),
          noProof: true,
          border: { style: "single", size: 4, space: 0, color: "AFB8C1" },
          shading: { type: "clear", color: "auto", fill: "F6F8FA" },
        },
      },
    ],
  };
};
