// The styles of the document. All that it looks like is here, so that changing one in Word changes the document.
import {
  type IBaseParagraphStyleOptions,
  type IParagraphStyleOptions,
  type IStylesOptions,
  UnderlineType,
} from "docx";
import type { HeadingLook } from "../../crates/md-export-contract/types/1/render-request.ts";
import type { Options } from "./prepared.ts";
import { isRightToLeft, withRegion } from "./text.ts";
import type { BoxLook, Edge, Theme } from "./theme.ts";

export const WORD = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
/** Of a style, without the number. Word shortens longer ones. */
const LONGEST_STYLE = 100;
/** It looks larger than others. */
const CODE_SCALE = 0.9;
const LEVELS = [1, 2, 3, 4, 5, 6];
/** The height of a line of most fonts, of the size of text. */
const SINGLE = 1.15;
/** What a link has, also where it has another style. */
export const linkLook = ({ tones }: Theme) => ({
  color: tones.link,
  underline: { type: UnderlineType.SINGLE },
});

/** What a box without a look has. */
const PLAIN = { accent: "quiet" };

export const points = (size: number) => Math.round(size * 20);
export const halves = (size: number) => Math.max(2, Math.round(size * 2));

/** The size of code in text of this size, as Word counts it. */
export const codeSize = (size: number) => halves(size * CODE_SCALE);

/** The styles of the boxes in the document. Each look has one, so that a reader can change all boxes with it at once. */
export class Boxes {
  readonly #styles = new Map<string, { id: string; name: string; look: BoxLook }>();
  /** In small letters. The first is that of the titles of boxes. */
  readonly #ids = new Set(["callouttitle"]);
  readonly #theme;

  constructor(theme: Theme) {
    this.#theme = theme;
  }

  /** The style of a box, and the colour of its title. */
  add(box: string, look: BoxLook | null | undefined) {
    const own = look && Object.values(look).some(Boolean) ? look : undefined;
    const key = own ? JSON.stringify([box, own]) : "";
    const style = this.#styles.get(key) ?? this.#name(own ? box : "", own ?? PLAIN);
    this.#styles.set(key, style);
    return { style: style.id, look: boxLook(style.look, this.#theme) };
  }

  /** After the box, with a number if others called the same have another look. */
  #name(box: string, look: BoxLook) {
    const words = box.match(/[\p{L}\p{N}]+/gu) ?? [];
    const own = words.map((word) => word.charAt(0).toUpperCase() + word.slice(1)).join(" ");
    const base = [..."Callout ", ...own].slice(0, LONGEST_STYLE).join("").trim();
    const idOf = (name: string) => name.replaceAll(" ", "");
    let name = base;
    for (let count = 2; this.#ids.has(idOf(name).toLowerCase()); count++) name = `${base} ${count}`;
    this.#ids.add(idOf(name).toLowerCase());
    return { id: idOf(name), name, look };
  }

  get styles() {
    return [...this.#styles.values()].map(({ id, name, look }) =>
      boxStyle(id, name, boxLook(look, this.#theme)),
    );
  }
}

/** What a colour is over white, with this much of it. */
const tint = (colour: string, share: number) =>
  [0, 2, 4]
    .map((at) => 255 - (255 - Number.parseInt(colour.slice(at, at + 2), 16)) * share)
    .map((part) => Math.round(part).toString(16).padStart(2, "0"))
    .join("")
    .toUpperCase();

/** Of the size of text. */
export const GAP_HEIGHT = 0.7;
/** Space around code, in the colour of its background. */
export const CODE_PADDING = 6;
const QUOTE_INDENT = 12;
export const quoteIndent = (size: number, { design: { quotes } }: Theme) =>
  typeof quotes?.indent === "number" ? quotes.indent * size : QUOTE_INDENT;
/** Beside a heading on a block of colour. */
export const FILL_PADDING = 6;
/** Word has no line further from the text, in points. */
export const FURTHEST = 31;
const LEFT = "left" as const;
/** For what is not justified where the text is. */
const startOf = ({ design: { body } }: Theme) =>
  body?.align === "justify" ? { alignment: LEFT } : {};
/** For letters of all kinds. */
const everywhere = (font: string) => ({ ascii: font, hAnsi: font, cs: font, eastAsia: font });
const headingFont = ({ fonts }: Theme) =>
  fonts.heading === fonts.body ? {} : { font: everywhere(fonts.heading) };
const BOX_PADDING = 9;
const CELL_PADDING = { x: 5, y: 3 };
export const cellPadding = (kind: "box" | "table") =>
  points(kind === "box" ? BOX_PADDING : CELL_PADDING.x);

const tableStyle = (id: string, name: string, properties: string) =>
  `<w:style w:type="table" w:customStyle="1" w:styleId="${id}"><w:name w:val="${name}"/><w:basedOn w:val="TableNormal"/><w:uiPriority w:val="99"/>${properties}</w:style>`;
const margins = (x: number, y: number, left = x) =>
  `<w:tblCellMar><w:top w:w="${points(y)}" w:type="dxa"/><w:left w:w="${points(left)}" w:type="dxa"/><w:bottom w:w="${points(y)}" w:type="dxa"/><w:right w:w="${points(x)}" w:type="dxa"/></w:tblCellMar>`;
const line = (side: string, edge: Edge | undefined) =>
  edge ? `<w:${side} w:val="single" w:sz="${edge.size}" w:space="0" w:color="${edge.color}"/>` : "";
const shading = (fill: string | undefined) =>
  fill ? `<w:shd w:val="clear" w:color="auto" w:fill="${fill}"/>` : "";

/** `title` is the colour of the title, and `band` that behind it. */
const boxLook = (look: BoxLook, theme: Theme) => {
  const own = theme.design.boxes ?? {};
  const accent = look.accent ? theme.colour(look.accent) : undefined;
  const border = look.border
    ? theme.edge({ colour: look.border })
    : own.border && accent && theme.edge(own.border, accent);
  const bar = accent && theme.edge({ width: own.bar ?? 3 }, accent);
  const isTinted = accent && own.tint !== false;
  const title = look.title ? theme.colour(look.title) : accent;
  return {
    border: border || undefined,
    bar: bar || undefined,
    fill: look.fill ? theme.colour(look.fill) : isTinted ? tint(accent, 0.07) : undefined,
    title: title ?? theme.tones.text,
    band: own.title_fill ? accent : undefined,
  };
};
export type OwnBox = ReturnType<typeof boxLook>;

export const shade = (fill: string) => ({ type: "clear", color: "auto", fill }) as const;

/** What a cell has that is a box itself. */
export const cellLook = (look: BoxLook | null | undefined, theme: Theme) => {
  const own = boxLook(look && Object.values(look).some(Boolean) ? look : PLAIN, theme);
  const { border, bar, fill } = own;
  return {
    own,
    cell: {
      borders: { top: border, bottom: border, left: bar ?? border, right: border },
      shading: fill ? shade(fill) : undefined,
    },
  };
};

const boxStyle = (id: string, name: string, { border, bar, fill }: OwnBox) => {
  const lines = [
    line("top", border),
    line("left", bar ?? border),
    line("bottom", border),
    line("right", border),
  ].join("");
  return tableStyle(
    id,
    name,
    `<w:tblPr>${lines && `<w:tblBorders>${lines}</w:tblBorders>`}${margins(BOX_PADDING, 6)}</w:tblPr>${fill ? `<w:tcPr>${shading(fill)}</w:tcPr>` : ""}`,
  );
};

const GRID = ["top", "left", "bottom", "right", "insideH", "insideV"];
/** Those that a table has by the design's `lines`, where Word draws them. */
const LINES: Record<"all" | "rows" | "ends" | "none", string[]> = {
  all: GRID,
  rows: ["bottom", "insideH"],
  ends: ["top", "bottom"],
  none: [],
};

const documentTable = (theme: Theme) => {
  const own = theme.design.tables;
  // As usual, if it says nothing of the lines.
  const edge = theme.edge(own?.line ?? (own?.lines ? undefined : { width: 0.5 }));
  const sides = LINES[own?.lines ?? "all"];
  const lines = GRID.map((side) => (sides.includes(side) ? line(side, edge) : "")).join("");
  const { fill, colour, line: below } = own?.header ?? {};
  const usual = own?.lines ? undefined : "F6F8FA";
  const head = fill ? theme.colour(fill) : usual;
  const ink = colour ? `<w:color w:val="${theme.colour(colour)}"/>` : "";
  const under = below ? `<w:tcBorders>${line("bottom", theme.edge(below))}</w:tcBorders>` : "";
  const stripes = own?.stripes
    ? `<w:tblStylePr w:type="band2Horz"><w:tcPr>${shading(theme.colour(own.stripes))}</w:tcPr></w:tblStylePr>`
    : "";
  return tableStyle(
    "DocumentTable",
    "Document Table",
    `<w:tblPr>${stripes && '<w:tblStyleRowBandSize w:val="1"/>'}${lines && `<w:tblBorders>${lines}</w:tblBorders>`}${margins(CELL_PADDING.x, CELL_PADDING.y)}</w:tblPr><w:tblStylePr w:type="firstRow"><w:rPr><w:b/><w:bCs/>${ink}</w:rPr><w:tcPr>${under}${shading(head)}</w:tcPr></w:tblStylePr>${stripes}`,
  );
};

/** The bar at the side of a quote. */
export const barOf = (theme: Theme) => {
  const { bar } = theme.design.quotes ?? {};
  return theme.edge(bar ?? { width: 2.25 });
};

const quoteBox = (size: number, theme: Theme) => {
  const { weight, italic, colour, size: scale } = theme.design.quotes ?? {};
  const half = halves(size * (scale ?? 1));
  const left = theme.design.quotes ? quoteIndent(size, theme) : BOX_PADDING;
  const bar = line("left", barOf(theme));
  const run = [
    weight === "bold" ? "<w:b/><w:bCs/>" : "",
    italic ? "<w:i/><w:iCs/>" : "",
    colour ? `<w:color w:val="${theme.colour(colour)}"/>` : "",
    scale ? `<w:sz w:val="${half}"/><w:szCs w:val="${half}"/>` : "",
  ].join("");
  return tableStyle(
    "QuoteBox",
    "Quote Box",
    `${run && `<w:rPr>${run}</w:rPr>`}<w:tblPr>${bar && `<w:tblBorders>${bar}</w:tblBorders>`}${margins(theme.design.quotes ? 0 : BOX_PADDING, 0, left)}</w:tblPr>`,
  );
};

const tableStyles = (boxes: Boxes, theme: Theme, size: number) => [
  documentTable(theme),
  quoteBox(size, theme),
  tableStyle("Columns", "Columns", `<w:tblPr>${margins(0, 0)}</w:tblPr>`),
  ...boxes.styles,
];

/** How the letters of a heading or quote look, with the size in points. */
const lettersOf = (
  { weight, italic, colour, letter_spacing: apart }: HeadingLook,
  size: number,
  theme: Theme,
) => ({
  size: halves(size),
  ...(weight && { bold: weight === "bold" }),
  ...(typeof italic === "boolean" && { italics: italic }),
  ...(colour && { color: theme.colour(colour) }),
  ...(apart && { characterSpacing: points(apart * size) }),
});

/** The place of a heading, its lines and the block of colour that it is on. */
const roomOf = (look: HeadingLook, isOut: boolean, theme: Theme) => {
  const fill = look.fill ? theme.colour(look.fill) : undefined;
  const pad = fill === undefined ? 0 : FILL_PADDING;
  const own = (edge: Edge | undefined, space: number) => edge && { ...edge, space };
  const around: Edge | undefined =
    fill === undefined ? undefined : { style: "single", size: 4, color: fill };
  const ink = theme.tones.text;
  const above = look.line_above ? theme.edge(look.line_above, ink) : undefined;
  const below = look.line_below ? theme.edge(look.line_below, ink) : undefined;
  const border = {
    top: own(above ?? around, 3),
    left: own(around, pad),
    bottom: own(below ?? around, 3),
    right: own(around, pad),
  };
  const left = points(pad - (isOut ? theme.indent : 0));
  return {
    ...(look.align && { alignment: look.align === "center" ? ("center" as const) : LEFT }),
    ...(Object.values(border).some(Boolean) && { border }),
    ...(fill !== undefined && { shading: shade(fill) }),
    ...((left || pad) && { indent: { left, right: points(pad) } }),
  };
};

const heading = (depth: number, size: number, theme: Theme): IBaseParagraphStyleOptions => {
  const look = theme.heading(depth);
  const { above, below } = look;
  const stretch = theme.design.spacing ?? 1;
  return {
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
        before: points(size * (above ?? (depth < 3 ? 1.6 : 1.2)) * stretch),
        after: points(size * (below ?? 0.5) * stretch),
        line: 252,
      },
      ...startOf(theme),
      ...roomOf(look, theme.isOut(depth), theme),
    },
    run: {
      ...headingFont(theme),
      bold: true,
      italics: depth === 5,
      color: depth === 6 ? theme.tones.quiet : theme.tones.text,
      ...lettersOf(look, theme.headingSize(depth, size), theme),
    },
  };
};

const quoteStyle = (size: number, isReversed: boolean, theme: Theme) => {
  const own = theme.design.quotes;
  const indent = quoteIndent(size, theme);
  const bar = barOf(theme);
  const space = Math.min(FURTHEST, Math.max(0, Math.round(indent - 2)));
  return {
    paragraph: {
      indent: { left: points(indent) },
      // Where a line starts, which Word swaps for an indent but not for a border.
      ...(bar && { border: { [isReversed ? "right" : "left"]: { ...bar, space } } }),
    },
    ...(own && { run: lettersOf(own, size * (own.size ?? 1), theme) }),
  };
};

const codeStyle = (options: Options, theme: Theme) => {
  const { fill, border, line: given } = theme.design.code ?? {};
  const size = options.font_size;
  const light = fill ? theme.colour(fill) : "F6F8FA";
  const [ink, back] = options.dark_code ? ["E6EDF3", "0D1117"] : [theme.tones.text, light];
  // As wide as the padding, in the colour of the background.
  const pad = { style: "single", size: 4, space: CODE_PADDING, color: back } as const;
  const own = theme.edge(given);
  const edge = own ? { ...own, space: CODE_PADDING } : pad;
  const [ends, sides] = [
    border === "all" || border === "ends" ? edge : pad,
    border === "all" ? edge : pad,
  ];
  return {
    paragraph: {
      ...startOf(theme),
      indent: { left: points(CODE_PADDING), right: points(CODE_PADDING) },
      border: { top: ends, left: sides, bottom: ends, right: sides },
      shading: shade(back),
      spacing: { before: points(size * 0.8), after: points(size * 1.2), line: 252 },
    },
    run: { font: theme.fonts.code, size: codeSize(size), color: ink, noProof: true },
  };
};

/** What is above it is up to the title, as Word adds up the spaces of both. */
const subtitleStyle = (size: number, theme: Theme) => {
  const { subtitle = {} } = theme.design;
  const after = points(size * (subtitle?.below ?? 1) * (theme.design.spacing ?? 1));
  const centred = theme.heading(1).align === "center";
  return {
    paragraph: {
      ...startOf(theme),
      ...(centred && { alignment: "center" as const }),
      ...(theme.isOut(1) && { indent: { left: points(-theme.indent) } }),
      keepNext: true,
      spacing: { after, line: 264 },
    },
    run: {
      ...headingFont(theme),
      ...lettersOf({ colour: "quiet", ...subtitle }, size * (subtitle?.size ?? 1.25), theme),
    },
  };
};

/** Each is based on Normal. */
const paragraphStyles = (
  options: Options,
  isReversed: boolean,
  theme: Theme,
): IParagraphStyleOptions[] => {
  const size = options.font_size;
  const { lead } = theme.design.body ?? {};
  const start = startOf(theme);
  const stretch = theme.design.spacing ?? 1;
  const bullets = { contextualSpacing: true, spacing: { after: points(size * 0.7 * stretch) } };
  const styles: Array<Omit<IParagraphStyleOptions, "basedOn">> = [
    {
      id: "Quote",
      name: "Quote",
      uiPriority: 29,
      quickFormat: true,
      ...quoteStyle(size, isReversed, theme),
    },
    ...(lead
      ? [
          {
            id: "Lead",
            name: "Lead",
            quickFormat: true,
            next: "Normal",
            run: lettersOf({ colour: lead.colour }, size * (lead.size ?? 1), theme),
          },
        ]
      : []),
    {
      id: "Subtitle",
      name: "Subtitle",
      uiPriority: 11,
      quickFormat: true,
      next: "Normal",
      ...subtitleStyle(size, theme),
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
      ...codeStyle(options, theme),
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
      paragraph: { ...start, spacing: { before: 0, after: 0, line: 252 } },
    },
    {
      id: "CalloutTitle",
      name: "Callout Title",
      quickFormat: true,
      next: "Normal",
      paragraph: { ...start, keepNext: true, spacing: { after: points(size * 0.3) } },
      run: { bold: true },
    },
    {
      id: "HorizontalLine",
      name: "Horizontal Line",
      next: "Normal",
      paragraph: {
        border: { bottom: { style: "single", size: 6, space: 1, color: theme.tones.line } },
        spacing: { before: 0, after: points(size * 1.1), line: 120, lineRule: "exact" },
      },
      run: { size: 4 },
    },
    {
      id: "Gap",
      name: "Gap",
      paragraph: {
        spacing: { before: 0, after: 0, line: points(size * GAP_HEIGHT), lineRule: "exact" },
      },
      run: { size: 4 },
    },
    {
      id: "Footer",
      name: "footer",
      uiPriority: 99,
      paragraph: {
        alignment: "center",
        // In the middle of the paper, not of the text.
        ...(theme.indent && { indent: { left: -points(theme.indent) } }),
        spacing: { before: 0, after: 0, line: 240 },
      },
      run: { size: footerSize(options), color: theme.tones.quiet },
    },
    ...[
      ...LEVELS.map((_, index) => ({ id: `TOC${index + 1}`, name: `toc ${index + 1}`, index })),
      { id: "TableofFigures", name: "table of figures", index: 0 },
    ].map(({ id, name, index }) => ({
      id,
      name,
      uiPriority: 39,
      next: "Normal",
      paragraph: {
        ...start,
        indent: { left: points(index * size), right: points(size * 3) },
        rightTabStop: points(options.line - theme.indent),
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
export const otherStyles = (language: string | null, boxes: Boxes, theme: Theme, size: number) => {
  const styles = [
    `<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/>${isReversed(language) ? "<w:pPr><w:bidi/></w:pPr>" : ""}</w:style>`,
    '<w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/><w:unhideWhenUsed/></w:style>',
    ...tableStyles(boxes, theme, size),
  ];
  return `<w:styles xmlns:w="${WORD}">${styles.join("")}</w:styles>`;
};

/** Of a line. Nothing if it is as usual, which is a little less than 1.3 of what the text is tall. */
const heightOf = (own: number | null | undefined, stretch: number) =>
  own || stretch !== 1 ? 1 + ((own || (271 / 240) * SINGLE) - 1) * stretch : undefined;

export const stylesOf = (
  options: Options,
  language: string | null,
  theme: Theme,
): IStylesOptions => {
  const size = options.font_size;
  const { line_height: usual, space, align } = theme.design.body ?? {};
  const stretch = theme.design.spacing ?? 1;
  const height = heightOf(usual, stretch);
  const first = theme.heading(1);
  const { soft } = theme.design.colours ?? {};
  const { captions } = theme.design;
  const region = language === null ? undefined : withRegion(language);
  const [heading1, heading2, heading3, heading4, heading5, heading6] = LEVELS.map((depth) =>
    heading(depth, size, theme),
  );
  return {
    default: {
      document: {
        run: {
          font: everywhere(theme.fonts.body),
          size: halves(size),
          language: region ? { value: region, eastAsia: region, bidirectional: region } : undefined,
        },
        paragraph: {
          spacing: {
            after: points(size * (space ?? 0.7) * stretch),
            line: height ? Math.round((height / SINGLE) * 240) : 271,
          },
          ...(align === "justify" && { alignment: "both" }),
        },
      },
      title: {
        name: "Title",
        basedOn: "Normal",
        next: "Normal",
        quickFormat: true,
        uiPriority: 10,
        paragraph: {
          keepNext: true,
          spacing: { before: 0, after: points(size * 1.4), line: 252 },
          ...startOf(theme),
          ...roomOf(first, theme.isOut(1), theme),
        },
        run: {
          ...headingFont(theme),
          bold: true,
          color: theme.tones.text,
          ...lettersOf(first, size * (first.size ?? 2.2), theme),
        },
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
        paragraph: { spacing: { after: points(size * (space ?? 0.7) * stretch * 1.5) } },
        run: {
          italics: false,
          color: theme.tones.quiet,
          ...lettersOf(captions ?? {}, size * (captions?.size ?? 0.9), theme),
        },
      },
      hyperlink: { run: linkLook(theme) },
      footnoteText: {
        paragraph: { spacing: { after: points(size * 0.2), line: 240 } },
        run: { size: halves(size * 0.9) },
      },
    },
    paragraphStyles: paragraphStyles(options, isReversed(language), theme),
    characterStyles: [
      {
        id: "Code",
        name: "Code",
        basedOn: "DefaultParagraphFont",
        quickFormat: true,
        run: {
          font: theme.fonts.code,
          size: codeSize(size),
          noProof: true,
          shading: shade(soft ? theme.colour(soft) : "EFF1F3"),
        },
      },
      {
        id: "HTMLKeyboard",
        name: "HTML Keyboard",
        basedOn: "DefaultParagraphFont",
        uiPriority: 99,
        run: {
          font: theme.fonts.code,
          size: codeSize(size),
          noProof: true,
          border: { style: "single", size: 4, space: 0, color: "AFB8C1" },
          shading: { type: "clear", color: "auto", fill: "F6F8FA" },
        },
      },
    ],
  };
};
