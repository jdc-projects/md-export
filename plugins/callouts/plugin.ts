// Turns quotes that start with a line such as [!NOTE] into boxes, as GitHub does.
import {
  answer,
  type NewNode,
  type Node,
  type Problem,
  readRequest,
  type Replacement,
  withFields,
} from "../shared/messages.ts";

const { options, nodes } = await readRequest<"blockquote", { titles: Record<string, string> }>();
const { titles } = options;
const warnings: Problem[] = [];

/** The type that a quote's first line gives, and the children without that line. */
const read = ([first, ...rest]: Node[]): { type?: string; content?: Node[] } => {
  if (first?.type !== "paragraph") return {};
  const [text, ...others] = first.children;
  if (text?.type !== "text") return {};
  const [line, type, after] = /^\[!([\w-]+)\][ \t]*(\n|$)/.exec(text.value) ?? [];
  if (!line) return {};
  // Without a line break in the text, one must follow it.
  if (!after && others.length && others.shift()?.type !== "break") return {};

  const value = text.value.slice(line.length);
  const children = value ? [withFields(text, { value }), ...others] : others;
  return { type, content: children.length ? [withFields(first, { children }), ...rest] : rest };
};

// Only the outermost quote is sent, with those inside it.
const draw = (node: Node, id: string): NewNode => {
  if (!("children" in node)) return node;
  const { type, content } = node.type === "blockquote" ? read(node.children) : {};
  const children = (list: Node[]) => list.map((child) => draw(child, id));
  const name = type?.toLowerCase();
  const title = name && Object.hasOwn(titles, name) ? titles[name] : undefined;
  if (name && title !== undefined && content?.length) {
    const { position, data } = node;
    return {
      type: "containerDirective",
      name,
      attributes: { title: title.trim() || undefined },
      children: children(content),
      position,
      data,
    };
  }
  if (type && title === undefined) {
    const { position, data } = node;
    const message = `unknown type of callout [!${type}] is left as a quote`;
    warnings.push({ id, message, line: position?.start.line, file: data?.file });
  }
  return withFields<NewNode>(node, { children: children(node.children) });
};

const replacements = nodes.map(({ id, node }): Replacement => ({ id, nodes: [draw(node, id)] }));
await answer({ contract: 1, replacements, warnings });
