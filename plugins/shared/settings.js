// Reads the settings that a document gives a plugin in a block of code, by the same rules as the config.
import { posix } from "node:path";
import { isAlias, isMap, LineCounter, parseDocument, visit } from "yaml";

const KINDS = {
  text: (value) => typeof value === "string",
  list: Array.isArray,
};

/** The settings in a block, of the names and kinds in `known`, or an error. They need a `file`. */
export const readSettings = (node, known) => {
  if (node.meta) throw new Error(`settings go on the lines below, not after \`${node.lang}\``);
  // With this schema, each plain value is text, so 007 stays as it is.
  const document = parseDocument(node.value, { schema: "failsafe", prettyErrors: false });
  const [problem] = [...document.errors, ...document.warnings];
  if (problem) throw new Error(`is not YAML: ${problem.message}`);
  visit(document, (_, part) => {
    if (isAlias(part)) throw new Error("aliases are not allowed");
  });
  if (!isMap(document.contents)) throw new Error("needs a line such as `file: name`");

  const settings = document.toJS();
  for (const [name, value] of Object.entries(settings)) {
    if (!Object.hasOwn(known, name))
      throw new Error(`unknown setting ${name}; expected one of: ${Object.keys(known).join(", ")}`);
    if (!KINDS[known[name]](value))
      throw new Error(`${name} must be ${known[name] === "list" ? "a list" : "text"}`);
    if (!value.length) throw new Error(`${name} is empty`);
  }
  const { file } = settings;
  if (file === undefined) throw new Error("needs `file`");
  if (file.includes("://")) throw new Error("only takes files on this computer, not the web");
  if (file.includes("\\")) throw new Error("folders in `file` are separated by /");
  return settings;
};

/** What is wrong with text that is not JSON, and on which line if that can be found. */
export const jsonMistake = (text, error) => {
  // JSON is YAML too, and only this says where.
  const lines = new LineCounter();
  const settings = { lineCounter: lines, prettyErrors: false };
  const [problem] = text.length < 1_000_000 ? parseDocument(text, settings).errors : [];
  return {
    message: `is not JSON: ${error.message.replace("JSON Parse error: ", "")}`,
    line: problem && lines.linePos(problem.pos[0]).line,
  };
};

/** Where `file` is from the main document, if the file at `from` names it. The main document has no `from`. */
export const pathFrom = (from, file) =>
  posix.isAbsolute(file) ? file : posix.join(from ? posix.dirname(from) : "", file);
