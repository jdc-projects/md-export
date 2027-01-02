// Reads the settings that a document gives a plugin in a block of code, by the same rules as the config.
import { posix } from "node:path";
import { isAlias, isMap, isNode, LineCounter, parseDocument, visit } from "yaml";
import { isObject, messageOf, type Node } from "./messages.ts";

/** A block, as it was or as a plugin has changed it. */
type Code = Omit<Extract<Node, { type: "code" }>, "lang" | "meta"> & {
  lang?: string | null;
  meta?: string | null;
};
type Kinds = { text: string; list: unknown[] };
type Settings<Known extends Record<string, keyof Kinds>> = {
  [Name in keyof Known]?: Kinds[Known[Name]];
} & (Known extends { file: unknown } ? { file: string } : unknown);

const EXAMPLES: Record<string, string> = { file: "name", text: "https://example.com" };

const KINDS = {
  text: (value: unknown) => typeof value === "string",
  list: (value: unknown) => Array.isArray(value),
};

/** The settings in a block, of the names and kinds in `known`, or an error. A `file` in `known` is needed. */
export const readSettings = <Known extends Record<string, keyof Kinds>>(
  node: Code,
  known: Known,
  { canBeEmpty = false, canHaveComments = true } = {},
): Settings<Known> => {
  if (node.meta) throw new Error(`settings go on the lines below, not after \`${node.lang}\``);
  // With this schema, each plain value is text, so 007 stays as it is.
  const document = parseDocument(node.value, { schema: "failsafe", prettyErrors: false });
  const [problem] = [...document.errors, ...document.warnings];
  if (problem) {
    const hint = problem.message.startsWith("Nested mappings")
      ? "; put text with `: ` in quotes"
      : "";
    throw new Error(`is not YAML: ${problem.message}${hint}`);
  }
  visit(document, (_, part) => {
    if (isAlias(part)) throw new Error("aliases are not allowed");
    if (!canHaveComments && isNode(part) && part.comment)
      throw new Error("what is after ` #` would be left out; put the text in quotes");
  });
  if (!canHaveComments && document.comment)
    throw new Error("what is after ` #` would be left out; put the text in quotes");
  const settings: unknown = document.toJS();
  const [first = ""] = Object.keys(known);
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- none is needed
  if (canBeEmpty && !document.contents) return {} as Settings<Known>;
  if (!isMap(document.contents) || !isObject(settings))
    throw new Error(`needs a line such as \`${first}: ${EXAMPLES[first] ?? "2"}\``);

  for (const [name, value] of Object.entries(settings)) {
    const kind = Object.hasOwn(known, name) ? known[name] : undefined;
    if (!kind)
      throw new Error(`unknown setting ${name}; expected one of: ${Object.keys(known).join(", ")}`);
    if (!KINDS[kind](value))
      throw new Error(`${name} must be ${kind === "list" ? "a list" : "text"}`);
    if (!value.length) throw new Error(`${name} is empty`);
  }
  if (!Object.hasOwn(known, "file")) {
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the loop above has checked them
    return settings as Settings<Known>;
  }
  const { file } = settings;
  if (typeof file !== "string") throw new Error("needs `file`");
  if (file.includes("://")) throw new Error("only takes files on this computer, not the web");
  if (file.includes("\\")) throw new Error("folders in `file` are separated by /");
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the loop above has checked them
  return settings as Settings<Known>;
};

/** What is wrong with text that is not JSON, and on which line if that can be found. */
export const jsonMistake = (text: string, error: unknown) => {
  // JSON is YAML too, and only this says where.
  const lines = new LineCounter();
  const problem =
    text.length < 1_000_000
      ? parseDocument(text, { lineCounter: lines, prettyErrors: false }).errors[0]
      : undefined;
  return {
    message: `is not JSON: ${messageOf(error).replace("JSON Parse error: ", "")}`,
    line: problem && lines.linePos(problem.pos[0]).line,
  };
};

/** Where `file` is from the main document, if the file at `from` names it. The main document has no `from`. */
export const pathFrom = (from: string | null | undefined, file: string) =>
  posix.isAbsolute(file) ? file : posix.join(from ? posix.dirname(from) : "", file);
