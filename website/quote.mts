// The files of this repository that a page quotes with an `include` block, as md-export knows it, so that they are here only once.
import { readFileSync } from "node:fs";
import { basename, extname, join } from "node:path";

const quoted = (settings: string, repository: string) => {
  const values = new Map(
    settings
      .trim()
      .split("\n")
      .map((line): [string, string] => [line.split(": ")[0] ?? "", line.split(": ")[1] ?? ""]),
  );
  const file = values.get("file");
  const lang = values.get("lang");
  if (!file || values.size > (lang ? 2 : 1)) throw new Error(`cannot quote:\n${settings}`);
  // From the top, as pages in many folders can be in one file. That it is right from the page's own, md-export checks.
  const path = file.replace(/^(\.\.\/)+/, "");
  const text = readFileSync(join(repository, path), "utf8").replaceAll("\r\n", "\n");
  const longest = Math.max(2, ...[...text.matchAll(/`{3,}/g)].map(([ticks]) => ticks.length));
  const fence = "`".repeat(longest + 1);
  const title = /^examples\/[^/]+\/(.+)$/.exec(path)?.[1] ?? basename(path);
  return `${fence}${lang ?? extname(path).slice(1)} title="${title}"\n${text}${fence}`;
};

/** A page with the files of `repository` that it quotes. Blocks that are in another, as an example, stay. */
export const withQuotes = (text: string, repository: string) => {
  const page = text.replaceAll("\r\n", "\n");
  const block = /^(`{3,})(.*)\n([^]*?)^\1$/gm;
  // md-export would put it in, and the website would show its settings.
  const [missed] = /^.*(```|~~~) *include\b.*$/m.exec(page.replace(block, "")) ?? [];
  if (missed) throw new Error(`an include must be a plain block that is in no other: ${missed}`);
  return page.replace(block, (all: string, _: string, language: string, settings: string) =>
    language.trim() === "include" ? quoted(settings, repository) : all,
  );
};
