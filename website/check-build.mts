// Checks what the build wrote for AI agents, as its plugin only logs its errors, what it tells search engines, and that the pictures are there and have a text.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { withQuotes } from "./quote.mts";

const root = import.meta.dirname;
const site = "https://md-export.jdc-projects.dev/";
const read = (...path: string[]) =>
  readFileSync(join(root, ...path), "utf8").replaceAll("\r\n", "\n");
const withoutLinks = (text: string) => text.replace(/\]\([^)]*\)/g, "]").trim();

/** Each page in the folder `docs`, with where its Markdown and HTML are in the build. */
const pages = (docs: string, prefix: string) =>
  readdirSync(join(root, docs), { recursive: true, encoding: "utf8" })
    .map((source) => source.replaceAll("\\", "/"))
    .filter((source) => source.endsWith(".md"))
    .map((source) => ({
      source: join(docs, source),
      markdown: prefix + (source === "index.md" ? source : source.replace("/index.md", ".md")),
      html: `${prefix}${source.replace(/(index)?\.md$/, "")}/index.html`,
    }));

// oxlint-disable-next-line typescript/no-unsafe-assignment -- our own file
const released: string[] = JSON.parse(read("versions.json"));
const [latest, ...older] = released;
const versions: Array<[docs: string, prefix: string]> = [
  [`versioned_docs/version-${latest}`, ""],
  ...older.map((version): [string, string] => [`versioned_docs/version-${version}`, `${version}/`]),
  ["docs", "trunk/"],
];

for (const folder of ["changelog/", ...versions.map(([, prefix]) => prefix)])
  for (const picture of [
    "img/logo.svg",
    "favicon.ico",
    "img/made/phone.png",
    "img/made/preview.png",
  ]) {
    assert(
      read("build", folder, "index.html").includes(`/${picture}`),
      `${folder} names ${picture}`,
    );
    assert(existsSync(join(root, "build", picture)), `${picture} is there`);
  }

for (const file of readdirSync(join(root, "build"), { recursive: true, withFileTypes: true }))
  if (file.isFile() && file.name.endsWith(".html")) {
    const page = relative(root, join(file.parentPath, file.name));
    for (const [picture] of read(page).matchAll(/<img\b[^>]*>/g))
      assert.match(picture, / alt=("[^"]+"|[^\s">]+)/, `each picture in ${page} has a text`);
  }

// Search engines get the latest release's docs, and none that say much the same.
const sitemap = read("build", "sitemap.xml");
const robots = read("build", "robots.txt");
assert.deepEqual(
  robots.match(/^user-agent:.*$/gim),
  ["User-agent: *"],
  "robots.txt is for everybody",
);
const rules = [...robots.matchAll(/^disallow: *(.+)$/gim)].map(
  ([, path = ""]) => new RegExp(`^${path.replaceAll(".", "\\.").replaceAll("*", ".*")}`),
);
const blocked = (path: string) => rules.some((rule) => rule.test(path));
assert(!sitemap.includes("/search/"), "the page to search on is not one to find");
for (const folder of ["assets/js", "assets/css", "img"])
  for (const file of readdirSync(join(root, "build", folder)))
    assert(!blocked(`/${folder}/${file}`), `search engines can load ${folder}/${file}`);
assert.match(read("build", "index.html"), /<title[^>]*>Markdown to PDF, Word, HTML and PNG[^<]*</);

for (const [docs, prefix] of versions) {
  const expected = pages(docs, prefix);
  for (const { source, markdown, html } of expected) {
    const address = html.replace(/\/*index\.html$/, "/").replace(/^\//, "");
    const hidden = prefix !== "";
    assert.equal(
      sitemap.includes(`<loc>${site}${address}</loc>`),
      !hidden,
      `${address} in the sitemap`,
    );
    assert.equal(/name=robots content="noindex/.test(read("build", html)), hidden, `${html} asks`);
    assert.equal(blocked(`/${markdown}`), hidden, `robots.txt on ${markdown}`);
    const [, title] = /^search_title: (.+)$/m.exec(read(source)) ?? [];
    if (title)
      assert(read("build", html).includes(`>${title} | md-export<`), `${html} has its title`);
    assert(!blocked(`/${address}`), `robots.txt lets search engines see what ${html} asks`);
  }
  for (const file of ["llms.txt", "llms-full.txt"])
    assert.equal(blocked(`/${prefix}${file}`), prefix !== "", `robots.txt on ${prefix}${file}`);
  const index = read("build", prefix, "llms.txt");
  const listed = [...index.matchAll(/^- \[.+\]\((.+)\): (.+)$/gm)];
  assert.deepEqual(
    listed.map(([, address = ""]) => address).sort(),
    expected.map(({ markdown }) => site + markdown).sort(),
    `${prefix}llms.txt lists each page`,
  );

  for (const { source, markdown, html } of expected) {
    const [, description, text] =
      /^---\n[^]*?^description: (.+)\n[^]*?^---\n([^]*)/m.exec(
        withQuotes(read(source), join(root, "..")),
      ) ?? [];
    assert(description && text, `${source} has a description and text`);
    assert(
      listed.some((page) => page[1] === site + markdown && page[2] === description),
      `${prefix}llms.txt has the description of ${source}`,
    );
    const built = read("build", markdown);
    assert(
      withoutLinks(built.replace(`\n> ${description}\n`, "")) === withoutLinks(text),
      `${markdown} says what ${source} does`,
    );
    const prose = built.replace(/^(`{3,})[^]*?^\1$/gm, ""); // files to copy may link to each other
    assert.doesNotMatch(prose, /\]\((?!https?:|#)/, `${markdown} has a relative link`);
    for (const [, address = ""] of built.matchAll(
      /\]\(https:\/\/md-export\.jdc-projects\.dev\/([^)#]*)/g,
    ))
      assert(
        address.startsWith("examples/files/") || // added as the website is published; tests/examples.test.ts has their names
          (address.endsWith(".md")
            ? expected.some((page) => page.markdown === address)
            : existsSync(join(root, "build", address))),
        `${markdown} links to no page of its version: ${address}`,
      );
    assert(
      read("build", html).includes(`type=text/markdown href=/${markdown} `),
      `${html} names ${markdown}`,
    );
  }
}
