// Made from the JSON Schema of the same name, by `mise run approve`.

/** What is in a `design.yaml`. A setting that is left out is that of the design it extends, or up to each format. */
export type DesignFile = {
  version: 1;
  /** The design it starts from: the name of one of md-export's, a folder relative to this one, or one in a Git repository. By
   * default `plain`. */
  extends?: Extends;
  /** The fonts from Google Fonts that it needs, besides those of the design it extends. */
  fonts?: Array<string>;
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
  logo?: Logo;
  /** At the top of each page. */
  header?: Running;
  /** At the bottom of each page. */
  footer?: Running;
  /** Whether there is a page before all others, with the title, the authors, the date and the logo. */
  cover?: boolean;
  /** What is above the title, on the same block of colour if that has one. */
  above_title?: Slots;
  /** The other colours. */
  colours?: OtherColours;
  page?: PageLook;
  body?: BodyLook;
  headings?: Levels;
  subtitle?: SubtitleLook;
  tables?: TableLook;
  boxes?: BoxesLook;
  quotes?: QuoteLook;
  code?: CodeLook;
  captions?: CaptionLook;
};

export type Extends = string | InGit;

export type InGit = {
  /** The address of the repository, which starts with `https://`. */
  git: string;
  /** A tag, branch or commit. */
  ref: string;
  /** The folder of the design in the repository, if not its root. */
  path?: string;
};

export type DesignOption = "primary" | "secondary" | "accent" | "text" | "charts" | "heading_font" | "body_font" | "code_font" | "corners" | "align" | "spacing" | "table_style" | "numbered_headings" | "logo" | "header" | "footer" | "cover";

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

/** A picture: an SVG, PNG, JPEG, GIF or WebP in the folder of the design, or in that of the config that sets it. */
export type Logo = boolean | string | LogoPicture;

export type LogoPicture = {
  file?: string;
  /** What it says to those who cannot see it. */
  alt?: string;
  /** In a header or footer. On a cover it is twice as tall. */
  height?: Length;
};

/** Such as `20mm`. */
export type Length = string;

/** What is at the top or bottom of each page. */
export type Running = boolean | RunningText;

/** `Slots`, and how they look. */
export type RunningText = {
  left?: string;
  middle?: string;
  right?: string;
  /** As a multiple of the size of text. */
  size?: number;
  weight?: Weight;
  colour?: Shade;
  /** Between it and the text of the page. */
  line?: Line;
  /** At the edge of the paper, all the way. */
  bar?: Line;
};

/** How heavy letters are. */
export type Weight = "regular" | "bold";

/** One of no width is none. */
export type Line = {
  width?: Length;
  colour?: Shade;
};

/** Text where `{title}`, `{subtitle}`, `{authors}`, `{date}`, `{page}`, `{pages}` and `{logo}` stand for what they name. The
 * left is where lines start, also if that is on the right. */
export type Slots = {
  left?: string;
  middle?: string;
  right?: string;
};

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

/** Where something is on the page. */
export type HeadingAlign = "center" | "start";

/** The line below the title that `subtitle` in a document gives. Its sizes are multiples of the size of text. */
export type SubtitleLook = {
  size?: number;
  weight?: Weight;
  /** On the block of colour of a title, it has the colour of the text there instead. */
  colour?: Shade;
  italic?: boolean;
  /** The space between the title and it, instead of that below the title. */
  above?: number;
  /** The space after it. */
  below?: number;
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

/** Captions of pictures, code and tables. */
export type CaptionLook = {
  /** As a multiple of the size of text. */
  size?: number;
  colour?: Shade;
  weight?: Weight;
  italic?: boolean;
  /** Where they are, with the pictures that have one, unless the document says. That of a table is where the table is. */
  align?: HeadingAlign;
};
