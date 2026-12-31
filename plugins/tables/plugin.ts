// Makes tables of CSV and JSON files, for code blocks marked `table`.
import { posix } from "node:path";
import {
  isObject,
  type NewNode,
  PlacedError,
  type Problem,
  problemOf,
  readRequest,
  type Replacement,
} from "../shared/messages.ts";
import { Files } from "../shared/files.ts";
import { jsonMistake, pathFrom, readSettings } from "../shared/settings.ts";

const request = await readRequest<"code">();
const files = new Files(request.files);
const MOST_COLUMNS = 100; // md-export's own limit
const SETTINGS = { file: "text", columns: "list", separator: "text" } as const;

const atLine = (line: number, message: string) => new PlacedError(message, { line });

type Row = { line: number; cells: string[]; isBlank?: boolean };

/** The rows of a CSV file, each with the line that it starts on. The first line of the text is `line`. */
const parseCsv = (text: string, separator: string, line: number) => {
  const rows: Row[] = [];
  let row: Row = { line, cells: [] };
  let at = 0;
  const quoted = /"((?:[^"]|"")*)"/y;
  while (at < text.length) {
    let cell: string;
    const isQuoted = text[at] === '"';
    if (isQuoted) {
      quoted.lastIndex = at;
      const found = quoted.exec(text);
      if (!found) throw atLine(line, "a quote is not closed");
      cell = (found[1] ?? "").replaceAll('""', '"');
      at = quoted.lastIndex;
      line += cell.split("\n").length - 1;
      if (at < text.length && text[at] !== separator && text[at] !== "\n")
        throw atLine(line, "there is text after a closing quote");
    } else {
      const from = at;
      while (at < text.length && text[at] !== separator && text[at] !== "\n") at++;
      cell = text.slice(from, at);
    }
    row.cells.push(cell);
    if (text[at] === separator) {
      at++;
      if (at < text.length && text[at] !== "\n") continue;
      row.cells.push(""); // the last one is empty
    }
    row.isBlank = !isQuoted && row.cells.length === 1 && cell.trim() === "";
    rows.push(row);
    at++;
    line++;
    row = { line, cells: [] };
  }
  while (rows.at(0)?.isBlank) rows.shift();
  while (rows.at(-1)?.isBlank) rows.pop();
  // With one column, a blank line between others is an empty cell.
  return rows[0]?.cells.length === 1 ? rows : rows.filter(({ isBlank }) => !isBlank);
};

const checkNames = ({ line, cells }: Row) => {
  const names = cells.map((name) => name.trim());
  const unnamed = names.flatMap((name, index) => (name ? [] : [index + 1]));
  if (unnamed.length > 1) throw atLine(line, `columns ${unnamed.join(", ")} have no name`);
  const twice = names.find((name, index) => names.indexOf(name) !== index);
  if (twice !== undefined) throw atLine(line, `two columns are called "${twice}"`);
  return names;
};

type Table = { names: string[]; rows: Array<Map<string, string>> };

const fromCsv = (source: string, given: string | undefined, usual: string, path: string): Table => {
  // Excel has this line to say what the separator is.
  const [said = "", separator] = /^sep=([^\n])(?:\n|$)/.exec(source) ?? [];
  const [head, ...rows] = parseCsv(
    source.slice(said.length),
    given ?? separator ?? usual,
    said ? 2 : 1,
  );
  if (!head) throw new Error(`${path}: is empty`);
  const names = checkNames(head);
  const [only] = names;
  if (
    only !== undefined &&
    names.length === 1 &&
    !given &&
    !separator &&
    [";", "\t", "|", ","].some((other) => other !== usual && only.includes(other))
  )
    throw atLine(head.line, `has one column, "${only}"; if it should have more, set \`separator\``);
  for (const { line, cells } of rows)
    if (cells.length !== names.length)
      throw atLine(
        line,
        `the number of cells is ${cells.length}, but ${names.length} in the first row; is \`separator\` right?`,
      );
  return {
    names,
    rows: rows.map(({ cells }) => new Map(names.map((name, index) => [name, cells[index] ?? ""]))),
  };
};

/** The names in a list of records, in the order of the text. JavaScript would put whole numbers first. */
const namesOf = (text: string) => {
  const names = new Set<string>();
  let depth = 0;
  for (const [token, isName] of text.matchAll(/"[^"\\]*(?:\\.[^"\\]*)*"(\s*:)?|[[\]{}]/g)) {
    if (token === "[" || token === "{") depth++;
    else if (token === "]" || token === "}") depth--;
    else if (isName && depth === 2) names.add(String(JSON.parse(token.slice(0, -isName.length))));
  }
  return [...names];
};

const fromJson = (text: string, path: string): Table => {
  let records: unknown;
  try {
    // Numbers stay as they are written, such as 1.10.
    records = JSON.parse(text, (_, value: unknown, { source }) =>
      typeof value === "number" && source ? JSON.rawJSON(source) : value,
    );
  } catch (error) {
    const { message, line } = jsonMistake(text, error);
    throw line ? atLine(line, message) : new Error(`${path}: ${message}`);
  }
  const isRecord = (value: unknown): value is Record<string, unknown> =>
    isObject(value) && !Array.isArray(value) && !JSON.isRawJSON(value);
  if (!Array.isArray(records) || !records.every(isRecord))
    throw new Error(`${path}: must be a list of records, such as [{ "name": 1 }]`);
  const names = namesOf(text);
  if (!names.length) throw new Error(`${path}: is empty`);
  const show = (value: unknown) => {
    if (typeof value === "string") return value;
    return value === null ? "" : JSON.stringify(value);
  };
  const rows = records.map(
    (record) => new Map(Object.entries(record).map(([name, value]) => [name, show(value)])),
  );
  return { names, rows };
};

/** Each column's name in the file, and its heading. */
const chooseColumns = (columns: unknown[] | undefined, names: string[]) =>
  (columns ?? names).map((column) => {
    const parts = isObject(column) && !Array.isArray(column) ? Object.entries(column) : [];
    const [name, heading, ...more] = typeof column === "string" ? [column, column] : parts.flat();
    if (typeof name !== "string" || typeof heading !== "string" || more.length)
      throw new Error("each of `columns` must be a name, or `name: Heading`");
    if (!names.includes(name))
      throw new Error(`there is no column ${name}; expected one of: ${names.join(", ")}`);
    return { name, heading };
  });

const words = (value: string): NewNode[] => (value ? [{ type: "text", value }] : []);

// Text cut off in the middle of a character would not be valid JSON.
const cell = (text: string): NewNode => ({
  type: "tableCell",
  children: text
    .toWellFormed()
    .trim()
    .split("\n")
    .flatMap((value, index): NewNode[] =>
      index ? [{ type: "break" }, ...words(value)] : words(value),
    ),
});
const AMOUNT = String.raw`(?:\d{1,3}(?:[. '’]\d{3})+|\d{1,3}(?:,\d{2,3})+|\d+)(?:[.,]\d+)?|[.,]\d+`;
const SIGNED = String.raw`[-+−]? ?(?:\p{Sc}|[A-Z]{3} )? ?[-−]?(?:${AMOUNT})(?:[eE][-+]?\d+)?(?: ?%| ?\p{Sc}| [A-Z]{3})?`;
const NUMBER = new RegExp(String.raw`^(?:${SIGNED}|\(${SIGNED}\))$`, "u");
const isNumber = (text: string) => NUMBER.test(text.trim().replace(/\s+/g, " "));

type Settings = ReturnType<typeof readSettings<typeof SETTINGS>>;

const table = (source: string, { columns, separator }: Settings, path: string): NewNode => {
  const extension = posix.extname(path).toLowerCase();
  if (separator !== undefined && (extension === ".json" || !/^[^"\r\n]$/.test(separator)))
    throw new Error('separator must be one character, such as ";" or "\\t", and is only for CSV');
  const text = source.replace(/^\ufeff/, "").replace(/\r\n?/g, "\n");
  const { names, rows } =
    extension === ".json"
      ? fromJson(text, path)
      : fromCsv(text, separator, extension === ".tsv" ? "\t" : ",", path);
  const chosen = chooseColumns(columns, names);
  if (chosen.length > MOST_COLUMNS)
    throw new Error(
      `has ${chosen.length} columns, and ${MOST_COLUMNS} are the most; choose some with \`columns\``,
    );
  const values = rows.map((row) => chosen.map(({ name }) => row.get(name) ?? ""));
  const align = chosen.map((_, index) => {
    const filled = values.map((row) => row[index] ?? "").filter((value) => value.trim());
    return filled.length && filled.every(isNumber) ? "right" : null;
  });
  const row = (cells: string[]): NewNode => ({ type: "tableRow", children: cells.map(cell) });
  return {
    type: "table",
    align,
    children: [row(chosen.map(({ heading }) => heading)), ...values.map(row)],
  };
};

const replacements: Replacement[] = [];
const errors: Problem[] = [];
for (const { id, node } of request.nodes) {
  let path: string | undefined;
  try {
    const settings = readSettings(node, SETTINGS);
    path = pathFrom(node.data?.file, settings.file);
    if (!/\.(csv|tsv|json)$/i.test(path))
      throw new Error("takes files that end in .csv, .tsv or .json");
    const text = files.read(path, "text");
    if (typeof text === "string") replacements.push({ id, nodes: [table(text, settings, path)] });
  } catch (error) {
    const { message, line } = problemOf(id, error);
    // A line is one of the file.
    errors.push({
      id,
      message: message.toWellFormed(),
      line,
      file: line === undefined ? undefined : path,
    });
  }
}
await files.answer({ contract: 1, replacements, errors });
