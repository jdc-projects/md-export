// Puts other files in the place of code blocks marked `include`.
import { posix } from "node:path";
import {
  childrenOf,
  messageOf,
  type NewNode,
  type Node,
  PlacedError,
  placeOf,
  type Problem,
  problemOf,
  type Replacement,
  serve,
  withFields,
} from "../shared/messages.ts";
import { Files } from "../shared/files.ts";
import { pathFrom, readSettings } from "../shared/settings.ts";

const SETTINGS = { file: "text", lang: "text", lines: "text", section: "text" } as const;
const MOST_LEVELS = 9; // md-export gives a plugin files 10 times at most
const MOST_SIZE = 20_000_000; // in characters, roughly; files that each include another twice grow fast

const isLanguage = (value: unknown): value is string =>
  typeof value === "string" && /^\S+$/.test(value);
/** What files are taken for, by the end of their names without the first dot. */
const LANGUAGES = [
  ["mermaid", "mermaid"],
  ["mmd", "mermaid"],
  ["vl.json", "vega-lite"],
] as const;

/** With those of the option, and what is wrong with it. */
const readLanguages = (own: Record<string, unknown>) => {
  const languages = new Map<string, string>(LANGUAGES);
  const errors: Problem[] = [];
  for (const [ending, language] of Object.entries(own)) {
    const option = `languages.${ending}`;
    const name = ending.toLowerCase().replace(/^\./, "");
    if (!/^[^\s*./\\][^*/\\]*$/.test(name))
      errors.push({ option, message: "must be the end of a file's name, such as puml" });
    else if (isLanguage(language)) languages.set(name, language);
    else errors.push({ option, message: "must be the name of a language, such as mermaid" });
  }
  return { languages, errors };
};

const chooseLines = (all: string[], lines: string, file: string) => {
  const [, first, dash, last] = /^(\d+)(?:(-)(\d*))?$/.exec(lines) ?? [];
  const from = Number(first);
  const to = Number(last || (dash ? Math.max(from, all.length) : from));
  if (!(from >= 1 && to >= from)) throw new Error("lines must be such as 5, 5-10 or 5-");
  if (to > all.length) throw new Error(`${file} ends at line ${all.length}`);
  return { first: from, chosen: all.slice(from - 1, to) };
};

const MARK = /\bANCHOR(_END)?:\s*([\w-]+)/;

const chooseSection = (all: string[], section: string, file: string) => {
  const find = (word: string, from: number) =>
    all.findIndex((line, index) => {
      const [, end = "", name] = MARK.exec(line) ?? [];
      return index >= from && name === section && end === word;
    });
  const start = find("", 0);
  if (start < 0) throw new Error(`${file} has no line with \`ANCHOR: ${section}\``);
  const end = find("_END", start);
  if (end < 0) throw new Error(`${file} has no \`ANCHOR_END: ${section}\` after its start`);
  return { first: start + 2, chosen: all.slice(start + 1, end).filter((line) => !MARK.test(line)) };
};

/** What the settings say of the longest ending that they know. */
const languageOf = (path: string, languages: Map<string, string>) => {
  const [, ...parts] = posix.basename(path).toLowerCase().split(".");
  const endings = parts.map((_, index) => parts.slice(index).join("."));
  return endings.map((ending) => languages.get(ending)).find(Boolean);
};

/** Without the indentation that all lines share. */
const dedent = (lines: string[]) => {
  const indents = lines
    .filter((line) => line.trim())
    .map((line) => /^[ \t]*/.exec(line)?.[0] ?? "");
  const shared = indents.reduce((a, b) => {
    let length = 0;
    while (length < a.length && a[length] === b[length]) length++;
    return a.slice(0, length);
  }, indents[0] ?? "");
  return lines.map((line) => line.slice(shared.length));
};

type Part = { lines?: string; section?: string };

/** The code to show, and the line that it starts on. */
const choose = (text: string, { lines, section }: Part, file: string) => {
  const all = text.replaceAll("\r\n", "\n").replace(/\n$/, "").split("\n");
  let part;
  if (lines !== undefined) part = chooseLines(all, lines, file);
  else if (section !== undefined) part = chooseSection(all, section, file);
  else return { first: 1, value: all.join("\n") };
  return { first: part.first, value: dedent(part.chosen).join("\n") };
};

/** Of one document. */
class Including {
  /** Of all that it brought in. */
  size = 0;
  readonly #files: Files;
  readonly #languages: Map<string, string>;

  constructor(files: Files, languages: Map<string, string>) {
    this.#files = files;
    this.#languages = languages;
  }

  /** What takes the place of `node`, which came from the last of the files in `within`. */
  #include(node: Extract<Node, { type: "code" }>, within: string[]): NewNode[] {
    const settings = readSettings(node, SETTINGS);
    const { file: name, lines, section } = settings;
    if (lines !== undefined && section !== undefined)
      throw new Error("takes `lines` or `section`, not both");
    const path = pathFrom(within.at(-1), name);
    const lang = settings.lang ?? languageOf(path, this.#languages);
    const isMarkdown = lang === undefined && /\.(md|markdown)$/i.test(path);
    if (isMarkdown && (lines !== undefined || section !== undefined))
      throw new Error("a part of a Markdown file is shown as code, so it needs `lang: md`");
    if (within.includes(path)) throw new Error(`${path} includes itself`);
    if (within.length >= MOST_LEVELS) throw new Error(`is more than ${MOST_LEVELS} files deep`);

    if (isMarkdown) {
      const root = this.#files.read(path, "mdast");
      return root ? childrenOf(root).flatMap((child) => this.walk(child, [...within, path])) : [];
    }
    const text = this.#files.read(path, "text");
    if (typeof text !== "string") return [];
    const { first, value } = choose(text, settings, path);
    this.#grow(value.length);
    // Errors in the code are then in its own file. The line is that above it, where a block has its language.
    const start = { column: node.position?.start.column ?? 1, line: first - 1 };
    return [
      {
        type: "code",
        lang: lang ?? (posix.extname(path).slice(1).toLowerCase() || null),
        value,
        position: { start, end: start },
        data: { file: path },
      },
    ];
  }

  #grow(by: number) {
    this.size += by;
    if (this.size > MOST_SIZE) throw new Error("brings in more than 20 million characters");
  }

  walk(node: Node, within: string[] = []): NewNode[] {
    this.#grow(100 + ("value" in node ? node.value.length : 0));
    if (node.type === "code" && node.lang?.toLowerCase() === "include") {
      try {
        return this.#include(node, within);
      } catch (error) {
        // The first place that found it is where the mistake is.
        if (error instanceof PlacedError) throw error;
        throw new PlacedError(messageOf(error), placeOf(node));
      }
    }
    if (!("children" in node)) return [node];
    const children = node.children.flatMap((child) => this.walk(child, within));
    return [withFields<NewNode>(node, { children })];
  }
}

await serve<"code", { languages: Record<string, unknown> }>(({ nodes, options, files: given }) => {
  const files = new Files(given);
  const { languages, errors } = readLanguages(options.languages);
  const including = new Including(files, languages);
  const replacements: Replacement[] = [];
  for (const { id, node } of nodes) {
    const before = including.size;
    try {
      replacements.push({ id, nodes: including.walk(node) });
    } catch (error) {
      including.size = before;
      errors.push(problemOf(id, error));
    }
  }
  return files.answer({ contract: 1, replacements, errors });
});
