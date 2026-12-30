// Numbers captions, writes "Figure 1" in links to them that have no text, and lists them. The core gives the numbers.
import { brief, childrenOf, entry, onlyNames } from "../shared/entries.ts";
import {
  answer,
  messageOf,
  type NewNode,
  type Node,
  type Problem,
  readRequest,
  type Replacement,
  withFields,
} from "../shared/messages.ts";
import { readSettings } from "../shared/settings.ts";

type Kind = "figure" | "table";
type Caption = { kind: Kind; name: string; title: NewNode[] };
type Code = Extract<NewNode, { type: "code" }>;
type Options = { figure: string; table: string; separator: string; by_chapter: boolean };

const { nodes, options } = await readRequest<"root", Options>();
const SETTINGS = { of: "text" } as const;
const KINDS: Record<string, Kind> = { figures: "figure", tables: "table" };
/** A line cannot end between a word and its number. */
const GAP = "\u{a0}";

const warnings: Problem[] = [];
const errors: Problem[] = [];

const words = { figure: options.figure, table: options.table };
const { separator, by_chapter: byChapter } = options;

/** What a link may say already, such as "Table 1", which may have become wrong. */
const isLabel = (words: string) =>
  [options.figure, options.table].some(
    (word) => words.startsWith(word) && /^\s*\d+(\.\d+)?$/.test(words.slice(word.length)),
  );

const text = (value: string): NewNode => ({ type: "text", value });
const label = (value = ""): NewNode => ({ type: "text", value, data: { label: true } });

const wordsIn = (node: Node | NewNode): string =>
  "value" in node
    ? node.value
    : "children" in node
      ? (node.children as NewNode[]).map(wordsIn).join("")
      : "";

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
  mistakes: Problem[] = [];

  constructor(root: Node) {
    for (const name of namesIn(root)) this.#taken.set(name, (this.#taken.get(name) ?? 0) + 1);
  }

  /** With numbers, and with what links and lists need of them. */
  number(node: Node): NewNode {
    if (!("children" in node)) return node;
    const children = childrenOf(node);
    const isCaptioned = children.some((child) => child.data?.caption);
    const kind = children.some((child) => child.type === "table") ? "table" : "figure";
    return withFields<NewNode>(node, {
      children: children.map((child) =>
        isCaptioned && child.data?.caption ? this.#caption(child, kind) : this.number(child),
      ),
    });
  }

  #caption(node: Node, kind: Kind): NewNode {
    const title = childrenOf(node).flatMap(brief);
    const first = namesIn(node).find((name) => this.#taken.get(name) === 1);
    const own = slug(title.map(wordsIn).join(""));
    const isFree = own !== "" && !this.#taken.has(own);
    if (isFree) this.#taken.set(own, 1);
    const names = [...(node.data?.names ?? []), ...(isFree ? [own] : [])];
    const name = first ?? (isFree ? own : this.#made(kind));
    if (!first && !isFree) names.push(name);
    this.#captions.push({ kind, name, title });
    const count: NewNode = {
      type: "text",
      value: words[kind] && `${words[kind]}${GAP}`,
      data: { count: { of: kind, byChapter } },
    };
    const start: NewNode[] = [
      { type: "strong", children: title.length ? [count, text(separator)] : [count] },
      ...(title.length ? [text(" ")] : []),
    ];
    return withFields<NewNode>(node, {
      data: { ...node.data, names },
      children: [...start, ...childrenOf(node)],
    });
  }

  /** For a caption whose words make no name of their own. */
  #made(kind: Kind) {
    let number = this.#captions.length + 1;
    while (this.#taken.has(`${kind}-${number}`)) number++;
    const name = `${kind}-${number}`;
    this.#taken.set(name, 1);
    return name;
  }

  /** Marks links that are to say what the caption they lead to is called, for the core, and makes the lists. */
  refer(node: NewNode): NewNode[] {
    if (node.type === "code" && node.lang?.toLowerCase() === "figures") {
      try {
        return this.#list(node);
      } catch (error) {
        const place = { line: node.position?.start.line, file: node.data?.file };
        this.mistakes.push({ message: messageOf(error), ...place });
        return [node];
      }
    }
    if (!("children" in node)) return [node];
    if (node.type === "link" && !node.data?.page && !/^[a-z][a-z\d+.-]*:/i.test(node.url)) {
      const words = wordsIn(node);
      const isPlain = node.children.every((child) => child.type === "text");
      if (!node.children.length || (isPlain && isLabel(words)))
        return [withFields<NewNode>(node, { children: [label(words)] })];
    }
    const children = (node.children as NewNode[]).flatMap((child) => this.refer(child));
    return [withFields<NewNode>(node, { children })];
  }

  #list(node: Code): NewNode[] {
    const { of = "figures" } = readSettings(node, SETTINGS, { canBeEmpty: true });
    const kind = Object.hasOwn(KINDS, of) ? KINDS[of] : undefined;
    if (!kind) throw new Error("of must be figures or tables");
    const names = node.data?.names;
    const items = this.#captions
      .filter((caption) => caption.kind === kind)
      .map(({ name, title }): NewNode => {
        const rest = title.length ? [text(`${separator} `), ...title] : [];
        const line = entry(`#${encodeURIComponent(name)}`, [label(), ...rest]);
        return { type: "listItem", children: [line] };
      });
    if (items.length) {
      const data = { marker: "", role: "captions", names };
      return [{ type: "list", ordered: false, spread: false, data, children: items }];
    }
    warnings.push({
      message: `there are no ${of} with a caption to list`,
      line: node.position?.start.line,
      file: node.data?.file,
    });
    return onlyNames(names);
  }
}

const replacements: Replacement[] = [];
for (const { id, node } of nodes) {
  const numbering = new Numbering(node);
  const replacement = { id, nodes: numbering.refer(numbering.number(node)) };
  // The document is one node, which can have one error, so the others are warnings.
  const [first, ...others] = numbering.mistakes;
  warnings.push(...others);
  if (first) errors.push({ ...first, id });
  else replacements.push(replacement);
}
await answer({ contract: 1, replacements, errors, warnings });
