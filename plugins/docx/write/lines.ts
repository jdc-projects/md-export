// What a paragraph has by where it is.
import type { Place } from "../place.ts";
import type { View } from "../prepared.ts";

const fillersIn = (node: View): View[] =>
  node.data?.filler ? [node] : "children" in node ? node.children.flatMap(fillersIn) : [];
/** Where dots end: at the end of the line, or if there are several, with as much of it for each. */
export const dotsTo = (node: View, { indent, width }: Place) => {
  const count = fillersIn(node).length;
  return (
    count && {
      tabStops: Array.from({ length: count }, (_, index) => ({
        type: "right" as const,
        leader: "dot" as const,
        position: Math.round(indent + (width * (index + 1)) / count),
      })),
    }
  );
};
export const indented = ({ indent }: Place) => (indent ? { indent: { left: indent } } : {});
