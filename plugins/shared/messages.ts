// Reads what md-export asks of a plugin, and writes the answer, with the types of the contract.
import type {
  Matched,
  Node,
  Request,
} from "../../crates/md-export-contract/types/1/transform-request.ts";
import type {
  Problem,
  Response,
} from "../../crates/md-export-contract/types/1/transform-response.ts";

export type {
  Colour,
  Design,
  File,
  Node,
  Paint,
  PictureColours,
} from "../../crates/md-export-contract/types/1/transform-request.ts";
export type {
  Asset,
  Need,
  Node as NewNode,
  Problem,
  Replacement,
} from "../../crates/md-export-contract/types/1/transform-response.ts";

/** `Type` is the nodes that the manifest matches, and `Options` as its defaults are. */
export const readRequest = async <Type extends Node["type"], Options = unknown>() => {
  type Asked = Omit<Request, "nodes" | "options"> & {
    nodes: Array<Matched & { node: Extract<Node, { type: Type }> }>;
    options: Options;
  };
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- md-export made it, by the manifest
  return (await Bun.stdin.json()) as Asked;
};

export const answer = (response: Response) => Bun.write(Bun.stdout, JSON.stringify(response));

type Place = Pick<Problem, "file" | "line">;

export const childrenOf = (node: Node) => ("children" in node ? node.children : []);

/** Where a node is, for a problem with it. */
export const placeOf = ({ position, data }: Pick<Node, "position" | "data">): Place => ({
  line: position?.start.line,
  file: data?.file,
});

/** An error with a better place than that of the node it is about. */
export class PlacedError extends Error {
  place;
  constructor(message: string, place: Place) {
    super(message);
    this.place = place;
  }
}

/** A copy of `node` with these fields. TypeScript would not notice a misspelt one after a spread. */
export const withFields = <T extends object>(node: T, fields: Partial<T>): T => ({
  ...node,
  ...fields,
});

/** Whether `value` can have properties, as lists do too. */
export const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null;

/** What is thrown need not be an `Error`: MathJax has its own. */
export const messageOf = (error: unknown) =>
  String((isObject(error) ? error.message : undefined) ?? error);

export const problemOf = (id: string, error: unknown): Problem => {
  const place: Place = error instanceof PlacedError ? error.place : {};
  return { id, message: messageOf(error), line: place.line, file: place.file };
};
