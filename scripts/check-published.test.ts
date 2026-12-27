import { expect, test } from "bun:test";
import { createHash } from "node:crypto";
import { gzipSync } from "node:zlib";

import { settle, wrong } from "./check-published.ts";

const RELEASES = "https://github.com/jdc-projects/md-export/releases";
const WEBSITE = "https://md-export.jdc-projects.dev";
const RAW = "https://raw.githubusercontent.com/jdc-projects";
const LATEST = `${RELEASES}/latest/download`;

const sha256 = (text: string) => createHash("sha256").update(text).digest("hex");

/** What users would reach, by address, if this version were the latest everywhere. */
function release(version: string) {
  const scripts = { "install.sh": `sh ${version}`, "install.ps1": `ps1 ${version}` };
  const named = [
    "aarch64-apple-darwin.tar.gz",
    "x86_64-pc-windows-msvc.zip",
    "x86_64-unknown-linux-gnu.deb",
    "x86_64-unknown-linux-gnu.rpm",
    "x86_64-unknown-linux-gnu.tar.gz",
  ].map((ending) => ({ name: `md-export-${version}-${ending}`, sum: sha256(version + ending) }));
  const sums = [
    ...Object.entries(scripts).map(([name, text]) => `${sha256(text)}  ${name}\n`),
    ...named.map(({ name, sum }) => `${sum}  ${name}\n`),
  ].join("");
  const listed = (ending: string) =>
    named
      .filter(({ name }) => name.endsWith(ending))
      .map(({ name, sum }) => `${RELEASES}/download/v${version}/${name} ${sum}`)
      .join("\n");
  const packages = listed(".deb");
  const rpm = named.find(({ name }) => name.endsWith(".rpm"));
  const primary = `<checksum>${rpm?.sum}</checksum><location xml:base="${RELEASES}/download/v${version}/" href="${rpm?.name}"/>`;
  const pages = new Map<string, string | Uint8Array>([
    [`${LATEST}/install.sh`, scripts["install.sh"]],
    [`${LATEST}/install.ps1`, scripts["install.ps1"]],
    [`${LATEST}/SHA256SUMS`, sums],
    [`${WEBSITE}/linux/md-export.sources`, `URIs: ${RELEASES}/\nSuites: latest/download/\n`],
    [`${LATEST}/Packages`, packages],
    [`${LATEST}/InRelease`, `SHA256:\n ${sha256(packages)} 9 Packages\n`],
    [`${WEBSITE}/linux/md-export.repo`, `baseurl=${WEBSITE}/linux/rpm/\n`],
    [
      `${WEBSITE}/linux/rpm/repodata/repomd.xml`,
      `<location href="repodata/${version}-primary.xml.gz"/>`,
    ],
    [`${WEBSITE}/linux/rpm/repodata/${version}-primary.xml.gz`, gzipSync(primary)],
    [`${RAW}/homebrew-tap/HEAD/Formula/md-export.rb`, listed(".tar.gz")],
    [`${RAW}/scoop-bucket/HEAD/bucket/md-export.json`, `"version": "${version}" ${listed(".zip")}`],
    [`${WEBSITE}/install/`, `releases/download/v${version}/install.sh`],
  ]);
  return { sums, pages };
}

const look = (pages: Map<string, string | Uint8Array>) =>
  wrong("2.0.0", release("2.0.0").sums, async (url) => {
    const page = pages.get(url);
    if (page === undefined) throw new Error(`${url} gives 404`);
    return typeof page === "string" ? new TextEncoder().encode(page) : page;
  });

test("finds nothing wrong if everything leads to the release", async () => {
  expect(await look(release("2.0.0").pages)).toEqual([]);
});

test.each([
  ["install scripts", /install\.(sh|ps1)$/],
  ["md-export upgrade", /SHA256SUMS$/],
  ["apt", /(Packages|InRelease)$/],
  ["dnf", /\/rpm\//],
  ["Homebrew", /homebrew-tap/],
  ["Scoop", /scoop-bucket/],
  ["website", /\/install\/$/],
])("names what is still old or gone: %s", async (name, urls) => {
  const old = release("1.0.0").pages;
  const { pages } = release("2.0.0");
  for (const url of pages.keys()) if (urls.test(url)) pages.delete(url);
  const gone = await look(pages);
  for (const [url, page] of old) if (urls.test(url)) pages.set(url, page);
  for (const problems of [gone, await look(pages)]) {
    expect(problems).toHaveLength(1);
    expect(problems[0]).toStartWith(`${name}: `);
  }
});

test("finds an index for apt that is not the signed one", async () => {
  const { pages } = release("2.0.0");
  pages.set(`${LATEST}/InRelease`, `SHA256:\n ${sha256("another")} 9 Packages\n`);
  expect(await look(pages)).toEqual([expect.stringContaining("apt: InRelease does not have")]);
});

test("waits for what becomes right, but not for ever", async () => {
  const answers = [["dnf: old"], ["dnf: old"], []];
  expect(await settle(async () => answers.shift() ?? [], 3, 1)).toEqual([]);
  let looks = 0;
  const never = async () => [`look ${++looks}`];
  expect(await settle(never, 3, 1)).toEqual(["look 3"]);
});
