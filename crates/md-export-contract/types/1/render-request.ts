// Made from the JSON Schema of the same name, by `mise run approve`.

/** What a renderer is given. */
export type RenderRequest = {
  contract: 1;
  kind: "render";
  /** The document's creation date, in RFC 3339 and UTC. */
  date: string;
  format: string;
  /** The plugin's defaults, with the user's options over them. */
  options: unknown;
  document: Node;
  /** If the document is several combined, where each starts among the children of its root. Each belongs on a page of
   * its own, after a list of contents that links to their headings. */
  parts?: Array<number>;
  metadata: Metadata;
  assets: Record<string, Asset>;
  /** Each file of the fonts that the config names in `fonts`, for options that name one of them. */
  fonts?: Array<FontFile>;
  /** How the document is to look, unless the config leaves that to each format. */
  design?: Design | null;
  /** What is at the top of each page, or once at the start if there are no pages. */
  header?: Band | null;
  /** What is at the bottom of each page, or once at the end. If there is one, there are no other page numbers. */
  footer?: Band | null;
  /** The colours that the `lines` of code are in, for a renderer that draws `code`, if there are any. */
  code_colours?: Array<Colour>;
};

/** One node of the document, and what is inside it. */
export type Node = ({
  position?: Position | null;
  data?: Data | null;
}) & ({
  type: "root";
  children: Array<Node>;
} | {
  type: "paragraph";
  children: Array<Node>;
} | {
  type: "heading";
  depth: number;
  children: Array<Node>;
} | {
  type: "thematicBreak";
} | {
  type: "blockquote";
  children: Array<Node>;
} | {
  type: "list";
  ordered: boolean;
  start: number | null;
  spread: boolean;
  children: Array<Node>;
} | {
  type: "listItem";
  checked: boolean | null;
  children: Array<Node>;
} | {
  type: "code";
  lang: string | null;
  meta: string | null;
  value: string;
} | {
  type: "text";
  value: string;
} | {
  type: "emphasis";
  children: Array<Node>;
} | {
  type: "strong";
  children: Array<Node>;
} | {
  type: "delete";
  children: Array<Node>;
} | {
  type: "inlineCode";
  value: string;
} | {
  type: "math";
  value: string;
} | {
  type: "inlineMath";
  value: string;
} | {
  type: "break";
} | {
  type: "link";
  url: string;
  title: string | null;
  children: Array<Node>;
} | {
  type: "image";
  url: string;
  title: string | null;
  alt: string | null;
} | {
  type: "footnoteReference";
  identifier: string;
} | {
  type: "footnoteDefinition";
  identifier: string;
  children: Array<Node>;
} | {
  type: "table";
  align: Array<Align | null>;
  children: Array<Node>;
} | {
  type: "tableRow";
  children: Array<Node>;
} | {
  type: "tableCell";
  children: Array<Node>;
} | {
  type: "containerDirective";
  name: string;
  attributes: Attributes;
  children: Array<Node>;
});

export type Align = "left" | "center" | "right";

export type Attributes = {
  title?: string | null;
  /** For one that a reader can open and close, whether it is open at first. */
  open?: boolean;
};

/** Where a node is in its source file. */
export type Position = {
  start: Point;
  end: Point;
};

/** Both count from 1; columns count characters. */
export type Point = {
  line: number;
  column: number;
};

/** What mdast has no place for. A plugin that does not know one can ignore it. */
export type Data = {
  /** The file a node is from, if not the main document. */
  file?: string | null;
  /** For an image, how wide it is, instead of its own size. With only one of these, it keeps its shape. */
  width?: Width | null;
  /** For an image, how tall it is, in pixels. */
  height?: number | null;
  /** For a table, whether its first row is like the others, and not a header. */
  headless?: boolean;
  /** For a paragraph, heading or cell, where its lines are, and for a table, where that is. A cell has it if it differs
   * from its column. Code has it for what may replace that. */
  align?: Align | null;
  /** For `text` and `inlineCode`, how it looks. */
  style?: Array<Style>;
  /** For the first child of a `containerDirective`, whether it is the heading of that, as in mdast's own. */
  directiveLabel?: boolean;
  /** For a heading, the name that links lead to it by, such as `next-steps` for `#next-steps`. The core gives it. */
  id?: string | null;
  /** For a heading, its number, such as `1.2`, for a renderer that draws `numbers`. In others, the text starts with it. */
  number?: string | null;
  /** The places that start here, which links lead to as they do to headings. Of two with the same name, the first counts. */
  names?: Array<string>;
  /** Those that start after the last line of a `code`. */
  endNames?: Array<string>;
  /** For a `containerDirective`, its colours: without any, it is a plain box. For `text` and `inlineCode`, how it looks. */
  look?: Look | null;
  /** For a list, what is beside each item, and for a `containerDirective`, beside all of it, instead of a box. May be empty. */
  marker?: string | null;
  /** For a `containerDirective`, puts its children beside each other, in columns with these shares of the width. The next
   * row starts after the last column. */
  columns?: Array<number>;
  /** For a `containerDirective`, whether it stays on one page if it fits there. It has no box without a look or title. */
  group?: boolean;
  /** For a block that is in no other, whether it starts a page. */
  newPage?: boolean;
  /** For a block that is in no other, whether it is on a page that is turned to be wider than tall. On an empty paragraph it is
   * for all blocks after that, until another says something else. A renderer gets it on each block, and `newPage` where it starts
   * and ends. */
  landscape?: boolean | null;
  /** For a block, the space before it, more than there is anyway, as a multiple of the size of text. */
  space?: number | null;
  /** For a link to a place in the document, whether it shows the number of the page that it leads to, where there are pages,
   * instead of its text. That may be empty. */
  page?: boolean;
  /** For `text`, whether it is dots up to what follows, which is then at the end of the line, where there are pages. */
  filler?: boolean;
  /** For a paragraph in a `containerDirective`, whether it is the caption of all else in that. Such a box has nothing else to
   * draw. The core puts it first if a table is, and else last. */
  caption?: boolean;
  /** For `text`, asks for a number at its end, after what it says. The core gives the next one of its kind, also across the files
   * of a combined document. */
  count?: Count | null;
  /** For `text` in a link to something with a `count`, such as a caption, whether it says what the text with that does, such as
   * "Figure 2". What the link leads to is what the caption is of, or anything in that. */
  label?: boolean;
  /** For `code` in a language that md-export knows, what it says, in lines of pieces that each have one look, for a renderer
   * that draws `code`. */
  lines?: Array<Array<CodePiece>> | null;
  /** What it is for, such as `collapsible`. Only a hint: it must be right without. */
  role?: string | null;
};

/** In pixels, or as a part of the space there is. */
export type Width = number | {
  percent: number;
};

/** Named after its element in HTML. */
export type Style = "sub" | "sup" | "kbd" | "mark";

/** Any may be left out. */
export type Look = {
  /** The bar at the side of a box, its title and, lightly, its background. */
  accent?: Colour | null;
  /** The background, of a box or of text. */
  fill?: Colour | null;
  /** A line around it. */
  border?: Colour | null;
  /** That of text. */
  colour?: Colour | null;
  /** Of the title of a box, if not `accent`. Only the core gives it, for a design. */
  title?: Colour | null;
  /** How large text is, as a multiple of that around it. */
  size?: number | null;
};

/** The same everywhere, or one for a light page and one for a dark one. */
export type Colour = Tone | {
  light: Tone;
  dark: Tone;
};

/** `#rrggbb`, or the name of one of the document's own colours. */
export type Tone = string;

/** A number that the core gives. */
export type Count = {
  /** Its kind, in lowercase letters, such as `figure`: each has numbers of its own. */
  of: string;
  /** Whether they start again in each chapter, whose number is then before them, such as `2.1`. Chapters are the largest
   * headings, but for a title. */
  byChapter?: boolean;
};

/** Some of a line of code. */
export type CodePiece = {
  text: string;
  /** Where its colour is in `code_colours` of the request, from 0. Without one, it has that of ordinary text. */
  colour?: number | null;
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
};

export type Metadata = {
  title: string | null;
  authors: Array<string>;
  lang: string | null;
};

/** An image a node refers to as `asset:<name>`. */
export type Asset = {
  type: ImageFormat;
  /** In base64. */
  data: string;
  inline?: Inline | null;
};

export type ImageFormat = "image/svg+xml" | "image/png" | "image/jpeg" | "image/webp" | "image/gif";

/** The size of an image that belongs in a line of text, in ems of that text. */
export type Inline = {
  height: number;
  /** How much of the height is below the baseline. */
  depth: number;
};

/** One style of a font. A family may lack some, and then has those closest to them. */
export type FontFile = {
  /** As the config has it. The file itself may use another name. */
  family: string;
  /** From 1 to 1000, where 400 is regular and 700 bold. */
  weight: number;
  style: FontStyle;
  /** Its SPDX identifier, such as `OFL-1.1`, if it is known. */
  licence?: string | null;
  /** Of a TrueType or OpenType file. Left out only when options are checked before the font is installed. */
  path?: string | null;
};

export type FontStyle = "normal" | "italic";

/** A design as plugins get it. What is left out is up to the plugin. Each colour can be used as it is: text is readable where
 * the design has it. Lengths are in points. */
export type Design = {
  colours?: Palette;
  /** For what plugins draw, if the design has colours of its own. */
  pictures?: PictureColours | null;
  heading_font?: string | null;
  body_font?: string | null;
  code_font?: string | null;
  page?: PageLook | null;
  body?: BodyLook | null;
  headings?: Levels | null;
  tables?: TableLook | null;
  boxes?: BoxesLook | null;
  quotes?: QuoteLook | null;
  code?: CodeLook | null;
  captions?: CaptionLook | null;
  subtitle?: SubtitleLook | null;
  /** Whether headings have numbers. The core puts them there, so this is only to know. */
  numbered_headings?: boolean;
  /** What to multiply all spaces in the text by: those above and below headings, those between paragraphs, and what the
   * height of a line is above 1. It also applies to those that the design leaves to the format. */
  spacing?: number | null;
};

/** The colours that the others are made from. As they are exact, not all are readable as text. */
export type Palette = {
  primary?: Colour | null;
  secondary?: Colour | null;
  accent?: Colour | null;
  /** Readable on the page, as `link` and `quiet` are. */
  text?: Colour | null;
  link?: Colour | null;
  quiet?: Colour | null;
  line?: Colour | null;
  /** A background that text is readable on. */
  soft?: Colour | null;
};

/** The colours for diagrams, charts and other pictures. They are for a light page, which all pictures have behind them. Each is
 * a `#rrggbb`. */
export type PictureColours = {
  /** For things that differ, which people can tell apart, the most important first. There is at least one. */
  series: Array<Paint>;
  /** For most things, if they do not differ. */
  main: Paint;
  /** For what is wrong or urgent. */
  alert: Paint;
  text: Tone;
  /** For less important text. */
  quiet: Tone;
  /** For lines that only separate things. */
  line: Tone;
  /** A background for a part of the picture. */
  soft: Tone;
};

/** A colour, and what goes with it, so that nobody needs to work that out. */
export type Paint = {
  /** For shapes. */
  colour: Tone;
  /** The same, or as much darker as a thin line needs to be seen. */
  clear: Tone;
  /** A light background of it, for `text`. */
  pale: Tone;
  /** A stronger one, for `text` too. */
  fill: Tone;
  /** Black or white, for text on `colour`. */
  on: Tone;
};

/** For formats with pages. */
export type PageLook = {
  /** Such as `a4`. */
  paper?: string | null;
  /** On each side. */
  margin?: number | null;
};

/** The text. */
export type BodyLook = {
  /** In points, as all lengths that a plugin gets are. */
  size?: number | null;
  /** From one line to the next, as a multiple of the size of text. */
  line_height?: number | null;
  /** Between paragraphs, besides that between lines, as a multiple of the size of text. */
  space?: number | null;
  align?: TextAlign | null;
  /** How much further in than headings of levels 1 and 2 all else starts, as a multiple of the size of text. */
  indent?: number | null;
  lead?: LeadLook | null;
};

/** Where lines of text end. */
export type TextAlign = "start" | "justify";

/** A paragraph right after a heading of level 1. */
export type LeadLook = {
  /** As a multiple of the size of text. */
  size?: number | null;
  colour?: Colour | null;
};

/** By level. */
export type Levels = {
  1?: HeadingLook | null;
  2?: HeadingLook | null;
  3?: HeadingLook | null;
  4?: HeadingLook | null;
  5?: HeadingLook | null;
  6?: HeadingLook | null;
};

/** Its sizes are multiples of the size of text, but for `letter_spacing`, which is one of its own. */
export type HeadingLook = {
  size?: number | null;
  weight?: Weight | null;
  italic?: boolean | null;
  colour?: Colour | null;
  align?: HeadingAlign | null;
  letter_spacing?: number | null;
  /** The space before it. */
  above?: number | null;
  /** The space after it. */
  below?: number | null;
  /** A block of colour, as wide as the page allows. */
  fill?: Colour | null;
  line_above?: Line | null;
  line_below?: Line | null;
};

/** How heavy letters are. */
export type Weight = "regular" | "bold";

/** Where something is on the page. */
export type HeadingAlign = "center" | "start";

/** One of no width is none. */
export type Line = {
  width?: number | null;
  colour?: Colour | null;
};

/** Tables. */
export type TableLook = {
  width?: TableWidth | null;
  /** Where one that is not as wide as the page is, unless the document says. */
  align?: HeadingAlign | null;
  lines?: TableLines | null;
  line?: Line | null;
  header?: TableHeader | null;
  /** The background of every other row. */
  stripes?: Colour | null;
};

/** How wide a table is. */
export type TableWidth = "auto" | "full";

/** Which lines a table has, besides that below its header. */
export type TableLines = "none" | "all" | "rows" | "ends";

/** The first row of a table. */
export type TableHeader = {
  fill?: Colour | null;
  colour?: Colour | null;
  /** Below it. */
  line?: Line | null;
};

/** Notes and other boxes. Each has a colour of its own, from the transform that made it, or else `colour`. */
export type BoxesLook = {
  /** For notes, and boxes without a colour. */
  colour?: Colour | null;
  /** The width of the bar at its side, in its colour. */
  bar?: number | null;
  /** Around it, by default in its colour. */
  border?: Line | null;
  /** Whether its background is a tint of its colour. */
  tint?: boolean | null;
  /** Whether its title is on a block of its colour. */
  title_fill?: boolean | null;
  /** Of its corners, where the format has round ones. */
  radius?: number | null;
};

/** Quotes. */
export type QuoteLook = {
  /** As a multiple of the size of text. */
  size?: number | null;
  /** As a multiple of the size of text. */
  indent?: number | null;
  weight?: Weight | null;
  /** At its side. */
  bar?: Line | null;
  italic?: boolean | null;
  colour?: Colour | null;
};

/** Blocks of code. */
export type CodeLook = {
  fill?: Colour | null;
  border?: CodeBorder | null;
  /** That of the border. */
  line?: Line | null;
  /** Of its corners, where the format has round ones. */
  radius?: number | null;
};

/** Which lines a block of code has. */
export type CodeBorder = "none" | "all" | "ends";

/** Captions of pictures, code and tables. */
export type CaptionLook = {
  /** As a multiple of the size of text. */
  size?: number | null;
  colour?: Colour | null;
  weight?: Weight | null;
  italic?: boolean | null;
  /** Where they are, with the pictures that have one, unless the document says. That of a table is where the table is. */
  align?: HeadingAlign | null;
};

/** The line below the title that `subtitle` in a document gives. Its sizes are multiples of the size of text. */
export type SubtitleLook = {
  size?: number | null;
  weight?: Weight | null;
  /** On the block of colour of a title, it has the colour of the text there instead. */
  colour?: Colour | null;
  italic?: boolean | null;
  /** The space between the title and it, instead of that below the title. */
  above?: number | null;
  /** The space after it. */
  below?: number | null;
};

/** A header or footer. It is not on a first page whose first node has the role `cover`. */
export type Band = {
  /** Where lines start, also if that is on the right. */
  left?: Array<Piece>;
  middle?: Array<Piece>;
  right?: Array<Piece>;
  /** As a multiple of the size of text. */
  size: number;
  weight?: Weight | null;
  colour?: Colour | null;
  /** Between it and the text of the page. */
  line?: Line | null;
  /** At the edge of the paper, all the way. */
  bar?: Line | null;
};

export type Piece = {
  text: string;
} | {
  page: PageNumber;
} | {
  image: BandImage;
};

export type PageNumber = "number" | "count";

export type BandImage = {
  /** That of an asset, as an `image` has it. */
  url: string;
  alt: string;
  /** In points. */
  height: number;
};
