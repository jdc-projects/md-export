// Lists the headings that come after a code block marked `contents`, in its place.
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

type Heading = Extract<Node, { type: "heading" }>;
type Entry = { depth: number; url: string; title: NewNode[] };

const { nodes } = await readRequest<"root">();
const SETTINGS = { depth: "text" } as const;
const USUAL_DEPTH = 3;

const warnings: Problem[] = [];
const errors: Problem[] = [];
const mistakes: Problem[] = [];

const childrenOf = (node: Node) => ("children" in node ? node.children : []);

/** What a heading says, with neither its notes, its links and its looks, nor its pictures, which may be of any size. */
const brief = (node: Node): NewNode[] => {
  if (node.type === "footnoteReference") return [];
  if (node.type === "image") return [{ type: "text", value: node.alt ?? "" }];
  if (node.type === "break") return [{ type: "text", value: " " }];
  const children = childrenOf(node).flatMap(brief);
  if (node.type === "link") return children;
  const { file, style } = node.data ?? {};
  const plain = withFields<NewNode>(node, { data: { file, style } });
  return ["children" in node ? withFields<NewNode>(plain, { children }) : plain];
};

const entry = ({ url, title }: Entry): NewNode => ({
  type: "paragraph",
  children: [
    { type: "link", url, children: title },
    { type: "text", value: "", data: { filler: true } },
    { type: "link", url, children: [], data: { page: true } },
  ],
});

/** The entries, each with those below it in a list of its own. */
const listOf = (entries: Entry[]): Extract<NewNode, { type: "list" }> => {
  const items: NewNode[] = [];
  let rest = entries;
  for (let [first, ...others] = rest; first; [first, ...others] = rest) {
    const { depth } = first;
    const next = others.findIndex((other) => other.depth <= depth);
    const below = next < 0 ? others : others.slice(0, next);
    rest = next < 0 ? [] : others.slice(next);
    const children = [entry(first), ...(below.length ? [listOf(below)] : [])];
    items.push({ type: "listItem", children });
  }
  return { type: "list", ordered: false, spread: false, data: { marker: "" }, children: items };
};

const depthOf = (node: Extract<Node, { type: "code" }>) => {
  const { depth = String(USUAL_DEPTH) } = readSettings(node, SETTINGS, { canBeEmpty: true });
  if (!/^[1-6]$/.test(depth)) throw new Error("depth must be from 1 to 6");
  return Number(depth);
};

const contents = (node: Extract<Node, { type: "code" }>, after: Heading[]): NewNode[] => {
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
  warnings.push({
    message: "no heading comes after this list of contents",
    line: node.position?.start.line,
    file: node.data?.file,
  });
  // A paragraph with nothing in it is not drawn, but links to these places still lead here.
  return names?.length ? [{ type: "paragraph", children: [], data: { names } }] : [];
};

/** Goes from the end, so that `after` has the headings below, the nearest last. */
const walk = (node: Node, after: Heading[]): NewNode[] => {
  if (node.type === "heading") {
    after.push(node);
    return [node];
  }
  if (node.type === "code" && node.lang?.toLowerCase() === "contents") {
    try {
      return contents(node, after.toReversed());
    } catch (error) {
      const place = { line: node.position?.start.line, file: node.data?.file };
      mistakes.push({ message: messageOf(error), ...place });
      return [node];
    }
  }
  if (!("children" in node)) return [node];
  // Notes are drawn elsewhere, if at all.
  const own = node.type === "footnoteDefinition" ? [] : after;
  const children = node.children
    .toReversed()
    .map((child) => walk(child, own))
    .toReversed()
    .flat();
  return [withFields<NewNode>(node, { children })];
};

const replacements: Replacement[] = [];
for (const { id, node } of nodes) {
  const replacement = { id, nodes: walk(node, []) };
  // The document is one node, which can have one error, so the others are warnings.
  const [first, ...others] = mistakes.splice(0).toReversed();
  warnings.push(...others.toReversed());
  if (first) errors.push({ ...first, id });
  else replacements.push(replacement);
}
await answer({ contract: 1, replacements, errors, warnings: warnings.toReversed() });
