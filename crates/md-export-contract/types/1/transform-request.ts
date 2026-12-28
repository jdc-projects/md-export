// Made from the JSON Schema of the same name, by `mise run approve`.

/** What a transform is given. */
export type Request = {
  contract: 1;
  kind: "transform";
  /** The document's creation date, in RFC 3339 and UTC. */
  date: string;
  /** The plugin's defaults, with the user's options over them. */
  options: unknown;
  nodes: Array<Matched>;
  /** Those it has asked for so far, by the path it gave. */
  files?: Record<string, File>;
};

export type Matched = {
  id: string;
  node: Node;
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
  /** For a block, the space before it, more than there is anyway, as a multiple of the size of text. */
  space?: number | null;
  /** For a link to a place in the document, whether it shows the number of the page that it leads to, where there are pages,
   * instead of its text. That may be empty. */
  page?: boolean;
  /** For `text`, whether it is dots up to what follows, which is then at the end of the line, where there are pages. */
  filler?: boolean;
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

/** A file a transform asked for, in the forms it asked for, or why it cannot have it. */
export type File = {
  text?: string | null;
  mdast?: Node | null;
  error?: string | null;
};
