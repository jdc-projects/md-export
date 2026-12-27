// Made from the JSON Schema of the same name, by `mise run approve`.

/** What a transform answers: only `needs`, or each ID exactly once in `replacements` or `errors`, unless an option is
 * wrong. */
export type Response = {
  contract: 1;
  /** Files to have before it can answer. */
  needs?: Array<Need>;
  replacements?: Array<Replacement>;
  /** New images, by the name that nodes use. Only SVG and PNG. */
  assets?: Record<string, Asset>;
  errors?: Array<Problem>;
  warnings?: Array<Problem>;
};

export type Need = {
  /** Relative to the main document. */
  path: string;
  as: Form;
};

export type Form = "text" | "mdast";

export type Replacement = {
  id: string;
  nodes: Array<Node>;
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
  ordered?: boolean;
  start?: number | null;
  spread?: boolean;
  children: Array<Node>;
} | {
  type: "listItem";
  checked?: boolean | null;
  children: Array<Node>;
} | {
  type: "code";
  lang?: string | null;
  meta?: string | null;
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
  title?: string | null;
  children: Array<Node>;
} | {
  type: "image";
  url: string;
  title?: string | null;
  alt?: string | null;
} | {
  type: "footnoteReference";
  identifier: string;
} | {
  type: "footnoteDefinition";
  identifier: string;
  children: Array<Node>;
} | {
  type: "table";
  align?: Array<Align | null>;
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
  attributes?: Attributes;
  children: Array<Node>;
});

export type Align = "left" | "center" | "right";

export type Attributes = {
  title?: string | null;
  /** For `details`, whether it is open at first. */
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
  /** The places that start here, which links lead to as they do to headings. Of two with the same name, the first counts. */
  names?: Array<string>;
  /** Those that start after the last line of a `code`. */
  endNames?: Array<string>;
};

/** In pixels, or as a part of the space there is. */
export type Width = number | {
  percent: number;
};

/** Named after its element in HTML. */
export type Style = "sub" | "sup" | "kbd" | "mark";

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

/** An error or a warning. A transform's error needs an ID or an option. */
export type Problem = {
  /** The node it is about. */
  id?: string | null;
  /** The option with a bad value, dotted if it is inside a table. Stops the conversion. */
  option?: string | null;
  message: string;
  /** In `file`; by default the node's first. */
  line?: number | null;
  /** By default the node's own. */
  file?: string | null;
};
