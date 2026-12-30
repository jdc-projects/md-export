// The lines of lists that lead to places in the document, such as its headings.
import { type NewNode, type Node, withFields } from "./messages.ts";

export const childrenOf = (node: Node) => ("children" in node ? node.children : []);

/** What a heading or caption says, for a list, with neither its notes, its links and its looks, nor its pictures, which may be of any size. */
export const brief = (node: Node): NewNode[] => {
  if (node.type === "footnoteReference") return [];
  if (node.type === "image") return [{ type: "text", value: node.alt ?? "" }];
  if (node.type === "break") return [{ type: "text", value: " " }];
  const children = childrenOf(node).flatMap(brief);
  if (node.type === "link") return children;
  const { file, style } = node.data ?? {};
  const plain = withFields<NewNode>(node, { data: { file, style } });
  return ["children" in node ? withFields<NewNode>(plain, { children }) : plain];
};

/** All of it leads there, but for what is a link itself, as one cannot be in another. */
const linked = (url: string, title: NewNode[]): NewNode[] => {
  const at = title.findIndex((node) => node.type === "link");
  const [before, own] = at < 0 ? [title, []] : [title.slice(0, at), title.slice(at, at + 1)];
  const link: NewNode[] = before.length || at < 0 ? [{ type: "link", url, children: before }] : [];
  const rest = at < 0 ? [] : title.slice(at + 1);
  return [...link, ...own, ...(rest.length ? linked(url, rest) : [])];
};

/** A line of such a list, with the page that the place is on. */
export const entry = (url: string, title: NewNode[]): NewNode => ({
  type: "paragraph",
  children: [
    ...linked(url, title),
    { type: "text", value: "", data: { filler: true } },
    { type: "link", url, children: [], data: { page: true } },
  ],
});

/** What is left of a block that lists nothing. It is not drawn, but links to its places still lead here. */
export const onlyNames = (names: string[] | undefined): NewNode[] =>
  names?.length ? [{ type: "paragraph", children: [], data: { names } }] : [];
