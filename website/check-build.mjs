// Checks what the build wrote for AI agents, as its plugin only logs its errors.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const root = import.meta.dirname;
const site = "https://md-export.jdc-projects.dev/";
const read = (...path) => readFileSync(join(root, ...path), "utf8").replaceAll("\r\n", "\n");
const withoutLinks = (text) => text.replace(/\]\([^)]*\)/g, "]").trim();

/** Each page in the folder `docs`, with where its Markdown and HTML are in the build. */
const pages = (docs, prefix) =>
  readdirSync(join(root, docs), { recursive: true })
    .map((source) => source.replaceAll("\\", "/"))
    .filter((source) => source.endsWith(".md"))
    .map((source) => ({
      source: join(docs, source),
      markdown: prefix + (source === "index.md" ? source : source.replace("/index.md", ".md")),
      html: `${prefix}${source.replace(/(index)?\.md$/, "")}/index.html`,
    }));

const [latest, ...older] = JSON.parse(read("versions.json"));
const versions = [
  [`versioned_docs/version-${latest}`, ""],
  ...older.map((version) => [`versioned_docs/version-${version}`, `${version}/`]),
  ["docs", "trunk/"],
];

for (const [docs, prefix] of versions) {
  const expected = pages(docs, prefix);
  const index = read("build", prefix, "llms.txt");
  const listed = [...index.matchAll(/^- \[.+\]\((.+)\): (.+)$/gm)];
  assert.deepEqual(
    listed.map(([, address]) => address).sort(),
    expected.map(({ markdown }) => site + markdown).sort(),
    `${prefix}llms.txt lists each page`,
  );

  for (const { source, markdown, html } of expected) {
    const [, description, text] = /^---\n[^]*?^description: (.+)\n[^]*?^---\n([^]*)/m.exec(
      read(source),
    );
    assert(
      listed.some((page) => page[1] === site + markdown && page[2] === description),
      `${prefix}llms.txt has the description of ${source}`,
    );
    const built = read("build", markdown);
    assert(
      withoutLinks(built.replace(`\n> ${description}\n`, "")) === withoutLinks(text),
      `${markdown} says what ${source} does`,
    );
    assert.doesNotMatch(built, /\]\((?!https?:|#)/, `${markdown} has a relative link`);
    for (const [, address] of built.matchAll(
      /\]\(https:\/\/md-export\.jdc-projects\.dev\/([^)#]*)/g,
    ))
      assert(
        address.endsWith(".md")
          ? expected.some((page) => page.markdown === address)
          : existsSync(join(root, "build", address)),
        `${markdown} links to no page of its version: ${address}`,
      );
    assert(
      read("build", html).includes(`type=text/markdown href=/${markdown} `),
      `${html} names ${markdown}`,
    );
  }
}
