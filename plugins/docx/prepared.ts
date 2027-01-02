// Has the program of the PDF renderer check the options and prepare the document, so that both agree on them.
import { resolve } from "node:path";
import type {
  Band,
  Data,
  Design,
  Inline,
  RenderRequest,
  Node,
} from "../../crates/md-export-contract/types/1/render-request.ts";
import type {
  Problem,
  RenderResponse,
} from "../../crates/md-export-contract/types/1/render-response.ts";
import { lines } from "../shared/messages.ts";

/** Code in one colour and style. */
export type Piece = {
  text: string;
  colour: string | null;
  bold: boolean;
  italic: boolean;
  underline: boolean;
} & Ways;

/** The lengths of what runs from left to right and from right to left, in turn. All runs from left to right without it. */
type Ways = { ways?: number[] | null };

type Added = {
  text: Ways;
  inlineCode: Ways;
  containerDirective: { title_ways?: number[] };
  /** `end` is the ID of a place after it. */
  code: { drawn: Piece[][]; end?: string | null };
  heading: { id: string };
  /** `target` is the ID of a heading or another place. */
  link: { target: string | null; line?: number | null; file?: string | null };
};
type Changed<Type extends Node["type"], Of = Extract<Node, { type: Type }>> = (Of extends {
  children: unknown;
}
  ? Omit<Of, "children"> & { children: Type extends keyof Inside ? Inside[Type][] : View[] }
  : Of) &
  (Type extends keyof Added ? Added[Type] : unknown);

/** What only holds nodes of one type, as md-export checks. */
type Inside = {
  list: Changed<"listItem"> & Start;
  table: Changed<"tableRow"> & Start;
  tableRow: Changed<"tableCell"> & Start;
};

/** `place` is an ID that links lead to, as they do to that of a heading. */
type Start = { place?: string | null };

/** A node of the document. A `span` was a link that leads nowhere, and `part` is one of several combined documents. */
export type View =
  | { [Type in Node["type"]]: Changed<Type> & Start }[Node["type"]]
  | ({ type: "part" | "span"; children: View[]; data?: Data | null } & Start)
  | { type: "notes"; data?: undefined; place?: undefined };

export const childrenOf = (node: View): View[] => ("children" in node ? node.children : []);

/** A node of one type. */
export type Of<Type extends View["type"]> = Extract<View, { type: Type }>;

/** With the size in pixels, and files in base64. An SVG also has a bitmap. */
export type Picture = { width: number; height: number; data: string } & (
  { type: "png" | "jpg" } | { type: "svg"; bitmap: string }
);

/** `margin` is that of the page, `start` how far it is from the edge of the paper, and `height` of what is in it. */
export type Room = { margin: number; start: number; height: number };

/** Lengths are in points. */
export type Options = {
  width: number;
  height: number;
  line: number;
  /** Those of a page on its side, if there is one. */
  turned: { line: number; height: number } | null;
  /** How much of that is only for large headings. */
  indent: number;
  margin: number;
  /** Those of the header and footer. */
  top: Room;
  bottom: Room;
  font: string;
  font_size: number;
  page_numbers: boolean;
  dark_code: boolean;
  contents_depth: number;
};

type Side = NonNullable<Band["left"]>[number];
/** One whose texts have their `ways`. */
export type BandPiece =
  Exclude<Side, { text: unknown }> | (Extract<Side, { text: unknown }> & Ways);
export type MarkedBand = Omit<Band, "left" | "middle" | "right"> & {
  [Name in "left" | "middle" | "right"]?: BandPiece[];
};

export type Prepared = {
  /** Of the file. */
  title: string | null;
  /** What several documents have above them, if anything. */
  combined_title: { text: string } & Ways;
  /** Whether the document runs from right to left. */
  is_reversed: boolean;
  root: View;
  notes: Record<string, { children: View[] }>;
  /** For each note that the text refers to, those to have there: itself, then those that only it leads to. */
  leads: Record<string, string[]>;
  options: Options;
  design: Design | null;
  header: MarkedBand | null;
  footer: MarkedBand | null;
  /** By the address that nodes use. */
  pictures: Record<string, Picture>;
  inline: Record<string, Inline>;
};

/** md-export starts plugins in their own folder. `import.meta.dir` would be the one where this was built. */
const PROGRAM = resolve(`../shared/md-export-typst${process.platform === "win32" ? ".exe" : ""}`);

type Answer = { prepared?: Prepared; warnings: Problem[]; errors: Problem[] };

const start = () => {
  const program = Bun.spawn([PROGRAM], { stdin: "pipe", stdout: "pipe", stderr: "inherit" });
  return { program, answers: lines(program.stdout) };
};

/** After a document of so many characters, it holds more memory than starting it again is worth. */
const LARGE = 1_000_000;

/** The program that prepares documents, which takes one after another too. */
export class Preparing {
  #running: ReturnType<typeof start> | undefined = start(); // while the first document is read

  /** The document and any warnings, or what is wrong. */
  async prepare(request: string, assets: RenderRequest["assets"]): Promise<Answer> {
    const { program, answers } = (this.#running ??= start());
    await program.stdin.write(`${request}\n`);
    await program.stdin.flush();
    const { value: text, done } = await answers.next();
    // What it logged says why, and md-export shows that.
    if (done) process.exit(1);
    if (request.length > LARGE) {
      await program.stdin.end(); // which ends it
      this.#running = undefined;
    }
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- a program of ours made it
    const { output, warnings = [], errors = [] } = JSON.parse(text) as RenderResponse;
    if (!output) return { warnings, errors };
    const json = Buffer.from(output, "base64").toString();
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- and this, in crates/md-export-typst/src/word.rs
    const prepared = JSON.parse(json) as Prepared;
    // It only sends those back that Word needs in another form.
    for (const [name, { data }] of Object.entries(assets)) {
      const picture = prepared.pictures[`asset:${name}`];
      if (picture) picture.data ||= data;
    }
    return { prepared, warnings, errors };
  }
}
