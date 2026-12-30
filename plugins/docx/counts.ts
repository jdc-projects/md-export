// What has a number, such as a caption: Word counts it itself, and has fields that say what it is called.
import type { View } from "./prepared.ts";

type Counted = { text: View; bookmark: string; kind: string };

const childrenOf = (node: View) => ("children" in node ? node.children : []);

/** In the order of the document. */
export class Counts {
  readonly #byText = new Map<View, Counted>();
  /** By the IDs of the places that links lead to. */
  readonly #byPlace = new Map<string, Counted>();

  constructor(root: View) {
    this.#visit(root);
  }

  /** Gives what a node is called, if what is around it is called that too: so is what has a caption, and all in it. */
  #visit(node: View): Counted | undefined {
    const kind = node.data?.count?.of;
    let counted: Counted | undefined;
    if (kind) {
      const bookmark = `label_${this.#byText.size + 1}`;
      counted = { text: node, bookmark, kind: `${kind.slice(0, 1).toUpperCase()}${kind.slice(1)}` };
      this.#byText.set(node, counted);
    }
    for (const child of childrenOf(node)) counted = [counted, this.#visit(child)].find(Boolean);
    if (!counted) return undefined;
    this.#name(node, counted);
    const isFigure = childrenOf(node).some((child) => child.data?.caption);
    const isWhole = ["paragraph", "heading", "tableCell"].includes(node.type);
    return isFigure || (isWhole && !node.data?.caption) ? undefined : counted;
  }

  #name(node: View, counted: Counted) {
    if (node.type !== "notes" && node.place && !this.#byPlace.has(node.place))
      this.#byPlace.set(node.place, counted);
    for (const child of childrenOf(node)) this.#name(child, counted);
  }

  of(text: View) {
    return this.#byText.get(text);
  }

  at(place: string) {
    return this.#byPlace.get(place);
  }

  all(kind: string) {
    return [...this.#byText.values()].filter((counted) => counted.kind === kind);
  }
}

/** What is before a number that Word is to count, its field, and what that shows. */
export const numberIn = (value: string, kind: string, isByChapter: boolean) => {
  const number = /\d+$/.exec(value)?.[0] ?? "";
  const again = isByChapter && number === "1" ? " \\r 1" : "";
  return {
    before: value.slice(0, value.length - number.length),
    field: `SEQ ${kind} \\* ARABIC${again}`,
    number,
  };
};
