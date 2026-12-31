// Has the program of the PDF renderer check the options and prepare the document, so that both agree on them.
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

/** Code in one colour and style. */
export type Piece = {
  text: string;
  colour: string | null;
  bold: boolean;
  italic: boolean;
  underline: boolean;
};

type Added = {
  /** `end` is the ID of a place after it. */
  code: { lines: Piece[][]; end?: string | null };
  heading: { id: string };
  /** `target` is the ID of a heading or another place. */
  link: { target: string | null; line?: number | null; file?: string | null };
};
type Changed<Type extends Node["type"], Of = Extract<Node, { type: Type }>> = (Of extends {
  children: unknown;
}
  ? Omit<Of, "children"> & { children: View[] }
  : Of) &
  (Type extends keyof Added ? Added[Type] : unknown);

/** `place` is an ID that links lead to, as they do to that of a heading. */
type Start = { place?: string | null };

/** A node of the document. A `span` was a link that leads nowhere, and `part` is one of several combined documents. */
export type View =
  | { [Type in Node["type"]]: Changed<Type> & Start }[Node["type"]]
  | ({ type: "part" | "span"; children: View[]; data?: Data | null } & Start)
  | { type: "notes"; data?: undefined };

export const childrenOf = (node: View) => ("children" in node ? node.children : []);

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

export type Prepared = {
  /** Of the file. */
  title: string | null;
  root: View;
  notes: Record<string, { children: View[] }>;
  /** For each note that the text refers to, those to have there: itself, then those that only it leads to. */
  leads: Record<string, string[]>;
  options: Options;
  design: Design | null;
  header: Band | null;
  footer: Band | null;
  /** By the address that nodes use. */
  pictures: Record<string, Picture>;
  inline: Record<string, Inline>;
};

const PROGRAM = `../shared/md-export-typst${process.platform === "win32" ? ".exe" : ""}`;

type Answer = { prepared?: Prepared; warnings: Problem[]; errors: Problem[] };

/** The request, a name that no other has, and what comes of it: the document and any warnings, or what is wrong. */
export const read = async () => {
  const text = await Bun.stdin.text();
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- md-export made it, by the contract
  const request = JSON.parse(text) as RenderRequest;
  const id = Bun.hash(text).toString(36);
  return { request, id, answer: prepare(text, request.assets) };
};

const prepare = async (request: string, assets: RenderRequest["assets"]): Promise<Answer> => {
  const child = Bun.spawn([`${import.meta.dir}/${PROGRAM}`], {
    stdin: new Blob([request]),
    stdout: "pipe",
    stderr: "inherit",
  });
  const text = await child.stdout.text();
  // What it logged says why, and md-export shows that.
  if ((await child.exited) !== 0) process.exit(1);
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- a program of ours made it
  const { output, warnings = [], errors = [] } = JSON.parse(text) as RenderResponse;
  if (!output) return { warnings, errors };
  const json = Buffer.from(output, "base64").toString();
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- and this, in crates/md-export-typst/src/word.rs
  const prepared = JSON.parse(json) as Prepared;
  // It only sends those back that Word needs in another form.
  for (const [name, { data }] of Object.entries(assets)) {
    const picture = prepared.pictures[`asset:${name}`];
    if (picture) picture.data ??= data;
  }
  return { prepared, warnings, errors };
};
