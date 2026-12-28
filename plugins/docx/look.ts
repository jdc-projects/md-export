// How the text in `<sub>`, `<sup>`, `<kbd>` and `<mark>` looks.
import type { IRunPropertiesOptions } from "docx";
import type { Style } from "../../crates/md-export-contract/types/1/render-request.ts";
import type { View } from "./prepared.ts";
import type { Look } from "./place.ts";
import { halves } from "./styles.ts";
import type { Theme } from "./theme.ts";

/** Of the size of the text that it belongs to: how high or low it is, and how large. */
const RISE = { sup: 0.35, sub: -0.15 };
const SMALLER = 0.65;

/** The outermost of `styles` is first, and `size` is that of the text around. */
export const styled = (look: Look, styles: Style[], size: number): Look => ({
  ...look,
  ...(styles.includes("mark") && { highlight: "yellow" }),
  ...raised(
    styles.filter((style) => style === "sub" || style === "sup"),
    size,
  ),
});

const raised = (levels: Array<keyof typeof RISE>, size: number): Look => {
  if (levels.length < 2)
    return {
      superScript: levels.includes("sup") || undefined,
      subScript: levels.includes("sub") || undefined,
    };
  // Word itself has only one level.
  let rise = 0;
  let own = size;
  for (const level of levels) {
    rise += RISE[level] * own;
    own *= SMALLER;
  }
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- Word counts in half-points, which the type leaves out
  const position = String(Math.round(rise * 2)) as IRunPropertiesOptions["position"];
  return { position, size: halves(own) };
};

/** The colours of text with a look of its own. */
export const coloured = (node: View, theme: Theme): Look => {
  const { colour, fill } = node.data?.look ?? {};
  return {
    ...(colour && { color: theme.colour(colour) }),
    // Word would draw a highlight over it.
    ...(fill && {
      highlight: undefined,
      shading: { type: "clear", color: "auto", fill: theme.colour(fill) } as const,
    }),
  };
};

export const stylesOf = (node: View) => node.data?.style ?? [];

/** Whether the first (0) or last (-1) thing in the node is a key, which Word would draw as one with another beside it. */
export const isKeyAt = (node: View | undefined, end: 0 | -1): boolean => {
  if (!node) return false;
  return "children" in node ? isKeyAt(node.children.at(end), end) : stylesOf(node).includes("kbd");
};
