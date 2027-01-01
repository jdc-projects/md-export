// Lists the headings that come after a code block marked `contents`, in its place.
import {
  messageOf,
  type NewNode,
  type Node,
  placeOf,
  type Problem,
  type Replacement,
  serve,
  withFields,
} from "../shared/messages.ts";
import { brief, entry, onlyNames } from "../shared/entries.ts";
import { readSettings } from "../shared/settings.ts";

type Heading = Extract<Node, { type: "heading" }>;
type Entry = { depth: number; url: string; title: NewNode[] };

const SETTINGS = { depth: "text" } as const;
const USUAL_DEPTH = 3;

/** What is found in one document, the last first. */
type Found = { warnings: Problem[]; mistakes: Problem[] };

/** The entries, each with those below it in a list of its own. */
const listOf = (entries: Entry[]): Extract<NewNode, { type: "list" }> => {
  const items: NewNode[] = [];
  let rest = entries;
  for (let [first, ...others] = rest; first; [first, ...others] = rest) {
    const { depth } = first;
    const next = others.findIndex((other) => other.depth <= depth);
    const below = next < 0 ? others : others.slice(0, next);
    rest = next < 0 ? [] : others.slice(next);
    const children = [entry(first.url, first.title), ...(below.length ? [listOf(below)] : [])];
    items.push({ type: "listItem", children });
  }
  return { type: "list", ordered: false, spread: false, data: { marker: "" }, children: items };
};

const depthOf = (node: Extract<Node, { type: "code" }>) => {
  const { depth = String(USUAL_DEPTH) } = readSettings(node, SETTINGS, { canBeEmpty: true });
  if (!/^[1-6]$/.test(depth)) throw new Error("depth must be from 1 to 6");
  return Number(depth);
};

const contents = (
  node: Extract<Node, { type: "code" }>,
  after: Heading[],
  { warnings }: Found,
): NewNode[] => {
  const levels = depthOf(node);
  // The document's title is often above, so the first level is that of the largest heading below.
  const top = Math.min(...after.map(({ depth }) => depth));
  const entries = after
    .filter(({ depth }) => depth < top + levels)
    .map((heading) => ({
      depth: heading.depth,
      url: `#${heading.data?.id ?? ""}`,
      title: heading.children.flatMap(brief),
    }));
  const names = node.data?.names;
  if (entries.length) {
    const list = listOf(entries);
    return [{ ...list, data: { ...list.data, role: "contents", names } }];
  }
  warnings.push({ message: "no heading comes after this list of contents", ...placeOf(node) });
  return onlyNames(names);
};

/** Goes from the end, so that `after` has the headings below, the nearest last. */
const walk = (node: Node, after: Heading[], found: Found): NewNode[] => {
  if (node.type === "heading") {
    after.push(node);
    return [node];
  }
  if (node.type === "code" && node.lang?.toLowerCase() === "contents") {
    try {
      return contents(node, after.toReversed(), found);
    } catch (error) {
      found.mistakes.push({ message: messageOf(error), ...placeOf(node) });
      return [node];
    }
  }
  if (!("children" in node)) return [node];
  // Notes are drawn elsewhere, if at all.
  const own = node.type === "footnoteDefinition" ? [] : after;
  const children = node.children
    .toReversed()
    .map((child) => walk(child, own, found))
    .toReversed()
    .flat();
  return [withFields<NewNode>(node, { children })];
};

await serve<"root">(({ nodes }) => {
  const replacements: Replacement[] = [];
  const warnings: Problem[] = [];
  const errors: Problem[] = [];
  for (const { id, node } of nodes) {
    const mistakes: Problem[] = [];
    const replacement = { id, nodes: walk(node, [], { warnings, mistakes }) };
    // The document is one node, which can have one error, so the others are warnings.
    const [first, ...others] = mistakes.toReversed();
    warnings.push(...others.toReversed());
    if (first) errors.push({ ...first, id });
    else replacements.push(replacement);
  }
  return { contract: 1, replacements, errors, warnings: warnings.toReversed() };
});
