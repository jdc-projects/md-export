// Puts other files in the place of code blocks marked `include`.
import { posix } from "node:path";
import { pathFrom, readSettings } from "../shared/settings.js";

const { nodes, files = {} } = await Bun.stdin.json();
const SETTINGS = { file: "text", lang: "text", lines: "text", section: "text" };
const MOST_LEVELS = 9; // md-export gives a plugin files 10 times at most
const MOST_SIZE = 20_000_000; // in characters, roughly; files that each include another twice grow fast
const needs = new Map();
let size = 0;

const chooseLines = (all, lines, file) => {
  const [, first, dash, last] = /^(\d+)(?:(-)(\d*))?$/.exec(lines) ?? [];
  const from = Number(first);
  const to = Number(last || (dash ? Math.max(from, all.length) : from));
  if (!(from >= 1 && to >= from)) throw new Error("lines must be such as 5, 5-10 or 5-");
  if (to > all.length) throw new Error(`${file} ends at line ${all.length}`);
  return { first: from, chosen: all.slice(from - 1, to) };
};

const MARK = /\bANCHOR(_END)?:\s*([\w-]+)/;

const chooseSection = (all, section, file) => {
  const find = (word, from) =>
    all.findIndex((line, index) => {
      const [, end = "", name] = MARK.exec(line) ?? [];
      return index >= from && name === section && end === word;
    });
  const start = find("", 0);
  if (start < 0) throw new Error(`${file} has no line with \`ANCHOR: ${section}\``);
  const end = find("_END", start);
  if (end < 0) throw new Error(`${file} has no \`ANCHOR_END: ${section}\` after its start`);
  return { first: start + 2, chosen: all.slice(start + 1, end).filter((line) => !MARK.test(line)) };
};

/** Without the indentation that all lines share. */
const dedent = (lines) => {
  const indents = lines.filter((line) => line.trim()).map((line) => /^[ \t]*/.exec(line)[0]);
  const shared = indents.reduce((a, b) => {
    let length = 0;
    while (length < a.length && a[length] === b[length]) length++;
    return a.slice(0, length);
  }, indents[0] ?? "");
  return lines.map((line) => line.slice(shared.length));
};

/** The code to show, and the line that it starts on. */
const choose = (text, { lines, section }, file) => {
  const all = text.replaceAll("\r\n", "\n").replace(/\n$/, "").split("\n");
  if (lines === undefined && section === undefined) return { first: 1, value: all.join("\n") };
  const { first, chosen } =
    lines === undefined ? chooseSection(all, section, file) : chooseLines(all, lines, file);
  return { first, value: dedent(chosen).join("\n") };
};

/** What takes the place of `node`, which came from the last of the files in `within`. */
const include = (node, within) => {
  const settings = readSettings(node, SETTINGS);
  const { file: name, lang, lines, section } = settings;
  if (lines !== undefined && section !== undefined)
    throw new Error("takes `lines` or `section`, not both");
  const path = pathFrom(within.at(-1), name);
  const isMarkdown = lang === undefined && /\.(md|markdown)$/i.test(path);
  if (isMarkdown && (lines !== undefined || section !== undefined))
    throw new Error("a part of a Markdown file is shown as code, so it needs `lang: md`");
  if (within.includes(path)) throw new Error(`${path} includes itself`);
  if (within.length >= MOST_LEVELS) throw new Error(`is more than ${MOST_LEVELS} files deep`);

  const as = isMarkdown ? "mdast" : "text";
  const file = files[path];
  if (file?.[as] === undefined) {
    if (file?.error) throw new Error(`${path}: ${file.error}`); // text can be there even if it is not good Markdown
    needs.set(`${as} ${path}`, { path, as });
    return [];
  }
  if (isMarkdown) return file.mdast.children.flatMap((child) => walk(child, [...within, path]));
  const { first, value } = choose(file.text, settings, path);
  grow(value.length);
  // Errors in the code are then in its own file. The line is that above it, where a block has its language.
  const start = { ...node.position?.start, line: first - 1 };
  return [
    {
      type: "code",
      lang: lang ?? (posix.extname(path).slice(1).toLowerCase() || null),
      value,
      position: { start, end: start },
      data: { file: path },
    },
  ];
};

const grow = (by) => {
  size += by;
  if (size > MOST_SIZE) throw new Error("brings in more than 20 million characters");
};

const walk = (node, within) => {
  grow(100 + (node.value?.length ?? 0));
  if (node.type === "code" && node.lang?.toLowerCase() === "include") {
    try {
      return include(node, within);
    } catch (error) {
      // The first place that found it is where the mistake is.
      error.place ??= { line: node.position?.start.line, file: node.data?.file };
      throw error;
    }
  }
  if (!node.children) return [node];
  return [{ ...node, children: node.children.flatMap((child) => walk(child, within)) }];
};

const replacements = [];
const errors = [];
for (const { id, node } of nodes) {
  const before = size;
  try {
    replacements.push({ id, nodes: walk(node, []) });
  } catch (error) {
    size = before;
    errors.push({ id, message: error.message, ...error.place });
  }
}
const answer = needs.size ? { needs: [...needs.values()] } : { replacements, errors };
await Bun.write(Bun.stdout, JSON.stringify({ contract: 1, ...answer }));
