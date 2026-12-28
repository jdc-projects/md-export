// Made from the JSON Schema of the same name, by `mise run approve`.

/** What is in a `design.yaml`. A setting that is left out is that of the design it extends, or up to each format. */
export type DesignFile = {
  version: 1;
  /** The design it starts from: the name of one of md-export's, or a folder relative to this one. By default `plain`. */
  extends?: string;
  /** Those that its users may change. By default those of the design it extends. */
  options?: Array<DesignOption>;
  /** For the title, headings and headers of tables. */
  primary?: Shade;
  /** For notes and quotes. By default `primary`, if this design sets that. */
  secondary?: Shade;
  /** For links. By default `secondary`, or else `primary`, if this design sets that. */
  accent?: Shade;
  text?: Shade;
  /** For charts with several series. */
  charts?: Array<Shade>;
  heading_font?: string;
  body_font?: string;
  code_font?: string;
  /** Of boxes and blocks of code. */
  corners?: Corners;
  /** Where lines of text end. */
  align?: Alignment;
  /** How much space there is between lines, paragraphs and headings. By default `normal`, which is the design's own. */
  spacing?: Spacing;
  table_style?: TableStyle;
  /** Whether headings have numbers, such as `1.2`. */
  numbered_headings?: boolean;
  /** The other colours. */
  colours?: OtherColours;
  page?: PageLook;
  body?: BodyLook;
  headings?: Levels;
  tables?: TableLook;
  boxes?: BoxesLook;
  quotes?: QuoteLook;
  code?: CodeLook;
};

export type DesignOption = "primary" | "secondary" | "accent" | "text" | "charts" | "heading_font" | "body_font" | "code_font" | "corners" | "align" | "spacing" | "table_style" | "numbered_headings";

/** A colour in a `design.yaml`: `#rrggbb`, the name of one of the design's, or one for each of `light` and `dark`. */
export type Shade = Named | {
  light: Named;
  dark: Named;
};

/** `#rrggbb`, or the name of one of the design's colours, some of which also have a tint and a shade. */
export type Named = string;

/** How corners look. */
export type Corners = "square" | "round";

/** Where lines of text end, as an option. */
export type Alignment = "left" | "justified";

/** How much space there is. */
export type Spacing = "tight" | "normal" | "roomy";

/** Which lines and backgrounds tables have. */
export type TableStyle = "minimal" | "lines" | "striped" | "grid";

/** The other colours of a `design.yaml`. */
export type OtherColours = {
  /** Of text that matters less. */
  quiet?: Shade;
  /** Between rows, and beside quotes. */
  line?: Shade;
  /** A background, such as that of code. */
  soft?: Shade;
};

/** For formats with pages. */
export type PageLook = {
  /** Such as `a4`. */
  paper?: string;
  /** On each side. */
  margin?: Length;
};

/** Such as `20mm`. */
export type Length = string;

/** The text. */
export type BodyLook = {
  /** In points, as all lengths that a plugin gets are. */
  size?: Length;
  /** From one line to the next, as a multiple of the size of text. */
  line_height?: number;
  /** Between paragraphs, besides that between lines, as a multiple of the size of text. */
  space?: number;
  align?: TextAlign;
  /** How much further in than headings of levels 1 and 2 all else starts, as a multiple of the size of text. */
  indent?: number;
  lead?: LeadLook;
};

/** Where lines of text end. */
export type TextAlign = "start" | "justify";

/** A paragraph right after a heading of level 1. */
export type LeadLook = {
  /** As a multiple of the size of text. */
  size?: number;
  colour?: Shade;
};

/** By level. */
export type Levels = {
  1?: HeadingLook;
  2?: HeadingLook;
  3?: HeadingLook;
  4?: HeadingLook;
  5?: HeadingLook;
  6?: HeadingLook;
};

/** Its sizes are multiples of the size of text, but for `letter_spacing`, which is one of its own. */
export type HeadingLook = {
  size?: number;
  weight?: Weight;
  italic?: boolean;
  colour?: Shade;
  align?: HeadingAlign;
  letter_spacing?: number;
  /** The space before it. */
  above?: number;
  /** The space after it. */
  below?: number;
  /** A block of colour, as wide as the page allows. */
  fill?: Shade;
  line_above?: Line;
  line_below?: Line;
};

/** How heavy letters are. */
export type Weight = "regular" | "bold";

/** Where something is on the page. */
export type HeadingAlign = "center" | "start";

/** One of no width is none. */
export type Line = {
  width?: Length;
  colour?: Shade;
};

/** Tables. */
export type TableLook = {
  width?: TableWidth;
  /** Where one that is not as wide as the page is, unless the document says. */
  align?: HeadingAlign;
  lines?: TableLines;
  line?: Line;
  header?: TableHeader;
  /** The background of every other row. */
  stripes?: Shade;
};

/** How wide a table is. */
export type TableWidth = "auto" | "full";

/** Which lines a table has, besides that below its header. */
export type TableLines = "none" | "all" | "rows" | "ends";

/** The first row of a table. */
export type TableHeader = {
  fill?: Shade;
  colour?: Shade;
  /** Below it. */
  line?: Line;
};

/** Notes and other boxes. Each has a colour of its own, from the transform that made it, or else `colour`. */
export type BoxesLook = {
  /** For notes, and boxes without a colour. */
  colour?: Shade;
  /** The width of the bar at its side, in its colour. */
  bar?: Length;
  /** Around it, by default in its colour. */
  border?: Line;
  /** Whether its background is a tint of its colour. */
  tint?: boolean;
  /** Whether its title is on a block of its colour. */
  title_fill?: boolean;
  /** Of its corners, where the format has round ones. */
  radius?: Length;
};

/** Quotes. */
export type QuoteLook = {
  /** As a multiple of the size of text. */
  size?: number;
  /** As a multiple of the size of text. */
  indent?: number;
  weight?: Weight;
  /** At its side. */
  bar?: Line;
  italic?: boolean;
  colour?: Shade;
};

/** Blocks of code. */
export type CodeLook = {
  fill?: Shade;
  border?: CodeBorder;
  /** That of the border. */
  line?: Line;
  /** Of its corners, where the format has round ones. */
  radius?: Length;
};

/** Which lines a block of code has. */
export type CodeBorder = "none" | "all" | "ends";
