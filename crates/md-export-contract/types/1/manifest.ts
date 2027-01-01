// Made from the JSON Schema of the same name, by `mise run approve`.

/** Describes a plugin, in `md-export-plugin.yaml`, `.yml` or `.toml` in its directory. */
export type Manifest = {
  /** The version of the plugin contract it follows. */
  contract: 1;
  /** What a config calls it. */
  name: string;
  kind: PluginKind;
  /** For a transform: the nodes it wants. */
  match?: Array<Match>;
  /** Syntax to read documents with, for it to match. */
  syntax?: Array<Syntax>;
  /** For a renderer: what it writes, which is also the extension, in lowercase letters and digits. */
  format?: string;
  /** For a renderer: whether it can draw several documents as one. */
  combined?: boolean;
  /** For a renderer: the types of image it takes besides SVG, PNG and JPEG. Without them, GIF and WebP images become PNG. */
  images?: Array<ImageFormat>;
  /** For a renderer: what it draws besides the nodes of Markdown. The core turns the rest into those. By default boxes.
   * One that says so gets lists of contents from the core. */
  draws?: Array<string>;
  /** A program and its arguments, unless there is a `runtime`. One with a path separator is relative to the plugin's
   * directory. */
  command?: Array<string>;
  /** What runs `main`, instead of a `command`. It comes with md-export. */
  runtime?: Runtime;
  /** The script for `runtime`, in the plugin's directory. */
  main?: string;
  /** Whether it can answer several requests, each a line, until its input ends. Otherwise it gets one. */
  reuse?: boolean;
  /** Markdown in the plugin's directory that `plugins check` converts. */
  sample?: string;
  /** Whether it is on unless a config says otherwise. */
  enabled?: boolean;
  /** Higher runs first, unless a config says otherwise. */
  priority?: number;
  /** Such as `90s` or `5m`. */
  timeout?: string;
  /** The options it accepts, with their defaults. */
  defaults?: Record<string, unknown>;
  /** Options that a design sets unless the user does, each with what it takes from the design. */
  design?: Record<string, FromDesign>;
  /** Options without a default. */
  required?: Array<string>;
  /** Archives to unpack over the plugin's directory when it is installed from a Git repository, for each platform, such
   * as `macos-arm64`, or for `any` other. */
  downloads?: Record<string, Download>;
};

export type PluginKind = "transform" | "renderer";

/** Which nodes a transform wants. */
export type Match = {
  /** The node's `type`. */
  type: "root" | "paragraph" | "heading" | "thematicBreak" | "blockquote" | "list" | "listItem" | "code" | "text" | "emphasis" | "strong" | "delete" | "inlineCode" | "math" | "inlineMath" | "break" | "link" | "image" | "footnoteReference" | "footnoteDefinition" | "table" | "tableRow" | "tableCell" | "containerDirective";
  /** For code blocks, the language, in any case. */
  lang?: string;
};

/** Syntax that is ordinary text unless a transform asks for it. */
export type Syntax = "math";

export type ImageFormat = "image/svg+xml" | "image/png" | "image/jpeg" | "image/webp" | "image/gif";

export type Runtime = "bun";

/** What an option can take from a design. Lengths are such as `20mm`. */
export type FromDesign = "body_font" | "heading_font" | "code_font" | "paper" | "margin" | "size";

/** A `.zip`, `.tar.gz` or `.tgz` from the same trusted place as the plugin's repository. */
export type Download = {
  url: string;
  /** Of the archive, in hexadecimal. Without it, the first one downloaded is taken on trust. */
  sha256?: string;
};
