// Numbers captions, writes "Figure 1" in links to them that have no text, and lists them. The core gives the numbers.
import { brief, entry, onlyNames } from "../shared/entries.ts";
import {
  childrenOf,
  messageOf,
  type NewNode,
  type Node,
  placeOf,
  type Problem,
  type Replacement,
  serve,
  withFields,
} from "../shared/messages.ts";
import { readSettings } from "../shared/settings.ts";

type Kind = "figure" | "table";
type Caption = { kind: Kind; name: string; title: NewNode[]; note: string | undefined };
type Code = Extract<NewNode, { type: "code" }>;
type Options = { figure: string; table: string; separator: string; by_chapter: boolean };

const SETTINGS = { of: "text" } as const;
const KINDS: Record<string, Kind> = { figures: "figure", tables: "table" };
/** A line cannot end between a word and its number. */
const GAP = "\u{a0}";

/** What a link may say already, such as "Table 1", which may have become wrong. */
const isLabel = (said: string, options: Options) => {
  const words = said.trim().toLowerCase();
  return [options.figure, options.table].some((word) => {
    const start = word.toLowerCase();
    return words.startsWith(start) && /^\s*\d+(\.\d+)?$/.test(words.slice(start.length));
  });
};

const text = (value: string): NewNode => ({ type: "text", value });
const label = (value = ""): NewNode => ({ type: "text", value, data: { label: true } });

const wordsIn = (node: Node | NewNode): string =>
  "value" in node
    ? node.value
    : "children" in node
      ? (node.children as NewNode[]).map(wordsIn).join("")
      : "";

const isPlain = (node: Node | NewNode): boolean =>
  node.type === "text" ||
  ((node.type === "strong" || node.type === "emphasis") &&
    (node.children as NewNode[]).every(isPlain));

/** Whether a link is to say what the caption it leads to is called. */
const isReference = <Any extends Node | NewNode>(
  node: Any,
  options: Options,
): node is Extract<Any, { type: "link" }> =>
  node.type === "link" &&
  !node.data?.page &&
  !/^[a-z][a-z\d+.-]*:/i.test(node.url) &&
  (!node.children.length ||
    ((node.children as NewNode[]).every(isPlain) && isLabel(wordsIn(node), options)));

/** A space at its end is the only one before the next word. */
const labelled = (said: string) =>
  /\s$/.test(said) ? [label(said.trimEnd()), text(" ")] : [label(said)];

/** With the looks of what it said, if that is all in one. */
const relabelled = (children: NewNode[]): NewNode[] => {
  const [only, ...others] = children;
  return !others.length && (only?.type === "strong" || only?.type === "emphasis")
    ? [withFields<NewNode>(only, { children: relabelled(only.children) })]
    : labelled(children.map(wordsIn).join(""));
};

const hasReference = (node: Node, options: Options): boolean =>
  isReference(node, options) || childrenOf(node).some((child) => hasReference(child, options));

/** For a list. References stay links, for the core to say what they lead to. */
const titleOf = (node: Node, options: Options): NewNode[] => {
  if (!hasReference(node, options)) return brief(node);
  return isReference(node, options)
    ? [{ type: "link", url: node.url, children: [label(wordsIn(node))] }]
    : childrenOf(node).flatMap((child) => titleOf(child, options));
};

const referencesIn = (node: Node): string[] =>
  node.type === "footnoteReference"
    ? [node.identifier]
    : childrenOf(node)
        .filter((child) => child.type !== "footnoteDefinition")
        .flatMap(referencesIn);

const notesIn = (node: Node): Array<Extract<Node, { type: "footnoteDefinition" }>> => [
  ...(node.type === "footnoteDefinition" ? [node] : []),
  ...childrenOf(node).flatMap(notesIn),
];

/** The notes that are drawn, in that order: each that the text refers to, then those that only it leads to. */
const drawnNotes = (root: Node) => {
  const notes = new Map(
    notesIn(root)
      .toReversed()
      .map((note) => [note.identifier, note]),
  );
  const drawn = new Set<string>();
  const seen = new Set<string>();
  const draw = (from: Node) => {
    const found = [...new Set(referencesIn(from))].filter((name) => !seen.has(name));
    for (const name of found) seen.add(name);
    for (const name of found) {
      drawn.add(name);
      const note = notes.get(name);
      if (note) draw(note);
    }
  };
  draw(root);
  return drawn;
};

/** As GitHub names headings. */
const slug = (words: string) =>
  words
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc}\- ]/gu, "")
    .replaceAll(" ", "-");

const namesIn = (node: Node): string[] => [
  ...(node.data?.names ?? []),
  ...((node.type === "heading" && node.data?.id && [node.data.id]) || []),
  ...childrenOf(node).flatMap(namesIn),
];

/** Of one document. */
class Numbering {
  /** How often each name is there. If it is more than once, links may lead to something else. */
  #taken = new Map<string, number>();
  #captions: Caption[] = [];
  #made = { figure: 0, table: 0 };
  readonly #notes: Set<string>;
  /** The one that is being numbered. */
  #note: string | undefined;
  readonly #options: Options;
  mistakes: Problem[] = [];
  warnings: Problem[] = [];

  constructor(root: Node, options: Options) {
    this.#options = options;
    for (const name of namesIn(root)) this.#taken.set(name, (this.#taken.get(name) ?? 0) + 1);
    this.#notes = drawnNotes(root);
  }

  /** With numbers, and with what links and lists need of them. */
  number(node: Node): NewNode {
    if (!("children" in node)) return node;
    if (node.type === "footnoteDefinition") {
      // Its captions would take the names of others.
      if (!this.#notes.has(node.identifier)) return node;
      this.#note = node.identifier;
    }
    const children = childrenOf(node);
    const isCaptioned = children.some((child) => child.data?.caption);
    const kind = children.some((child) => child.type === "table") ? "table" : "figure";
    const numbered = children.map((child) =>
      isCaptioned && child.data?.caption ? this.#caption(child, kind) : this.number(child),
    );
    if (node.type === "footnoteDefinition") this.#note = undefined;
    return withFields<NewNode>(node, { children: numbered });
  }

  #caption(node: Node, kind: Kind): NewNode {
    const { separator, by_chapter: byChapter, [kind]: word } = this.#options;
    const title = childrenOf(node).flatMap((child) => titleOf(child, this.#options));
    const first = namesIn(node).find((name) => this.#taken.get(name) === 1);
    const own = this.#own(slug(title.map(wordsIn).join("")), kind);
    const names = [...(node.data?.names ?? []), own];
    this.#captions.push({ kind, name: first ?? own, title, note: this.#note });
    const count: NewNode = {
      type: "text",
      value: word && `${word}${GAP}`,
      data: { count: { of: kind, byChapter } },
    };
    const start: NewNode[] = [{ type: "strong", children: [count, text(separator)] }, text(" ")];
    return withFields<NewNode>(node, {
      data: { ...node.data, names },
      children: [...start, ...childrenOf(node)],
    });
  }

  /** A name that nothing else has, as headings get theirs. */
  #own(words: string, kind: Kind) {
    this.#made[kind]++;
    let name = words || `${kind}-${this.#made[kind]}`;
    for (let more = 1; this.#taken.has(name); more++) name = `${words || kind}-${more}`;
    this.#taken.set(name, 1);
    return name;
  }

  /** Marks links that are to say what the caption they lead to is called, for the core, and makes the lists. */
  refer(node: NewNode): NewNode[] {
    if (node.type === "code" && node.lang?.toLowerCase() === "figures") {
      try {
        return this.#list(node);
      } catch (error) {
        this.mistakes.push({ message: messageOf(error), ...placeOf(node) });
        return [node];
      }
    }
    if (!("children" in node)) return [node];
    if (isReference(node, this.#options))
      return [withFields<NewNode>(node, { children: relabelled(node.children) })];
    const children = (node.children as NewNode[]).flatMap((child) => this.refer(child));
    return [withFields<NewNode>(node, { children })];
  }

  #list(node: Code): NewNode[] {
    const { of = "figures" } = readSettings(node, SETTINGS, { canBeEmpty: true });
    const kind = Object.hasOwn(KINDS, of) ? KINDS[of] : undefined;
    if (!kind) throw new Error("of must be figures or tables");
    const names = node.data?.names;
    const captions = Map.groupBy(this.#captions, ({ note }) => note);
    // Notes come after all else.
    const items = [undefined, ...this.#notes]
      .flatMap((note) => captions.get(note) ?? [])
      .filter((caption) => caption.kind === kind)
      .map(({ name, title }): NewNode => {
        const words = [label(), text(`${this.#options.separator} `), ...title];
        const line = entry(`#${encodeURIComponent(name)}`, words);
        return { type: "listItem", children: [line] };
      });
    if (items.length) {
      const data = { marker: "", role: "captions", names };
      return [{ type: "list", ordered: false, spread: false, data, children: items }];
    }
    this.warnings.push({ message: `there are no ${of} with a caption to list`, ...placeOf(node) });
    return onlyNames(names);
  }
}

void serve<"root", Options>(({ nodes, options }) => {
  const replacements: Replacement[] = [];
  const warnings: Problem[] = [];
  const errors: Problem[] = [];
  for (const { id, node } of nodes) {
    const numbering = new Numbering(node, options);
    const replacement = { id, nodes: numbering.refer(numbering.number(node)) };
    // The document is one node, which can have one error, so the others are warnings.
    const [first, ...others] = numbering.mistakes;
    warnings.push(...numbering.warnings, ...others);
    if (first) errors.push({ ...first, id });
    else replacements.push(replacement);
  }
  return { contract: 1, replacements, errors, warnings };
});
