// Turns quotes that start with a line such as [!NOTE] into boxes, as GitHub does.
const { options, nodes } = await Bun.stdin.json();
const { titles } = options;
const warnings = [];

/** The type that a quote's first line gives, and the children without that line. */
const read = ([first, ...rest]) => {
  const [text, ...others] = first?.type === "paragraph" ? first.children : [];
  const [line, type, after] = /^\[!([\w-]+)\][ \t]*(\n|$)/.exec(text?.value ?? "") ?? [];
  if (text?.type !== "text" || !line) return {};
  // Without a line break in the text, one must follow it.
  if (!after && others.length && others.shift().type !== "break") return {};

  const value = text.value.slice(line.length);
  const children = value ? [{ ...text, value }, ...others] : others;
  return { type, content: children.length ? [{ ...first, children }, ...rest] : rest };
};

// Only the outermost quote is sent, with those inside it.
const draw = (node, id) => {
  if (!node.children) return node;
  const { type, content } = node.type === "blockquote" ? read(node.children) : {};
  const children = (list) => list.map((child) => draw(child, id));
  const name = type?.toLowerCase();
  if (content?.length && Object.hasOwn(titles, name)) {
    const attributes = { title: titles[name].trim() || undefined };
    const { position, data } = node;
    return {
      type: "containerDirective",
      name,
      attributes,
      children: children(content),
      position,
      data,
    };
  }
  if (type && !Object.hasOwn(titles, name)) {
    const { position, data } = node;
    const message = `unknown type of callout [!${type}] is left as a quote`;
    warnings.push({ id, message, line: position?.start.line, file: data?.file });
  }
  return { ...node, children: children(node.children) };
};

const replacements = nodes.map(({ id, node }) => ({ id, nodes: [draw(node, id)] }));
await Bun.write(Bun.stdout, JSON.stringify({ contract: 1, replacements, warnings }));
