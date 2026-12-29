import { expect, test } from "bun:test";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";

import { settle, wrong } from "./check-published.ts";

const RELEASES = "https://github.com/jdc-projects/md-export/releases";
const WEBSITE = "https://md-export.jdc-projects.dev";
const RAW = "https://raw.githubusercontent.com/jdc-projects";
const IMAGE = "https://ghcr.io/v2/jdc-projects/md-export-cli/manifests";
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
  const index = {
    "repodata/repomd.xml": `<location href="repodata/${version}-primary.xml.gz"/>`,
    "repodata/repomd.xml.asc": `signature of ${version}`,
    [`repodata/${version}-primary.xml.gz`]: gzipSync(
      named
        .filter(({ name }) => name.endsWith(".rpm"))
        .map(
          ({ name, sum }) =>
            `<checksum>${sum}</checksum><location xml:base="${RELEASES}/download/v${version}/" href="${name}"/>`,
        )
        .join("\n"),
    ),
  };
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
  const pages = new Map<string, string | Uint8Array>([
    [`${LATEST}/install.sh`, scripts["install.sh"]],
    [`${LATEST}/install.ps1`, scripts["install.ps1"]],
    [`${LATEST}/SHA256SUMS`, sums],
    [`${WEBSITE}/linux/md-export.sources`, `URIs: ${RELEASES}/\nSuites: latest/download/\n`],
    [`${LATEST}/Packages`, packages],
    [`${LATEST}/InRelease`, `SHA256:\n ${sha256(packages)} 9 Packages\n`],
    [
      `${WEBSITE}/linux/md-export.repo`,
      `baseurl=${WEBSITE}/linux/rpm/\ngpgkey=${WEBSITE}/linux/md-export.asc\n`,
    ],
    [`${WEBSITE}/linux/md-export.asc`, "key"],
    ...Object.entries(index).map(([name, data]) => [`${WEBSITE}/linux/rpm/${name}`, data] as const),
    [`${RAW}/homebrew-tap/HEAD/Formula/md-export.rb`, listed(".tar.gz")],
    [`${RAW}/scoop-bucket/HEAD/bucket/md-export.json`, `"version": "${version}" ${listed(".zip")}`],
    [
      "https://ghcr.io/token?service=ghcr.io&scope=repository:jdc-projects/md-export-cli:pull",
      '{"token":"abc"}',
    ],
    ...["2.0.0", "2.0", "2", "latest"].map(
      (tag) => [`${IMAGE}/${tag}`, `"amd64" "arm64" ${version}`] as const,
    ),
    [`${WEBSITE}/install/`, `releases/download/v${version}/install.sh`],
  ]);
  const archive = new Bun.Archive(
    Object.fromEntries(Object.entries(index).map(([name, data]) => [`rpm/${name}`, data])),
  );
  return { sums, pages, archive };
}

const real = release("2.0.0");
const look = (pages: Map<string, string | Uint8Array>, sums = real.sums) =>
  wrong("2.0.0", sums, async (url) => {
    if (url.endsWith("/v2.0.0/md-export-2.0.0-rpm-index.tar.gz")) return real.archive.bytes();
    const page = pages.get(url);
    if (page === undefined) throw new Error(`${url} gives 404`);
    return typeof page === "string" ? new TextEncoder().encode(page) : page;
  });

test("finds nothing wrong if everything leads to the release", async () => {
  expect(await look(release("2.0.0").pages)).toEqual([]);
});

test.each([
  ["install scripts", /install\.sh$/],
  ["install scripts", /install\.ps1$/],
  ["md-export upgrade", /SHA256SUMS$/],
  ["apt", /(Packages|InRelease)$/],
  ["dnf", /\/rpm\//],
  ["dnf", /repomd\.xml\.asc$/],
  ["Homebrew", /homebrew-tap/],
  ["Scoop", /scoop-bucket/],
  ["container image", /manifests\/2\.0$/],
  ["container image", /manifests\/latest$/],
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

test.each([
  ["apt", ".deb"],
  ["dnf", ".rpm"],
  ["Homebrew", "darwin.tar.gz"],
  ["Scoop", ".zip"],
])("compares checksums, not only versions: %s", async (name, ending) => {
  // The release has another file of the same name than the one that is listed, or none.
  const lines = real.sums.trimEnd().split("\n");
  const upgrade = expect.stringContaining("md-export upgrade: ");
  const other = lines.map((line) =>
    line.endsWith(ending) ? line.replace(/^\w+/, sha256("other")) : line,
  );
  const problem = expect.stringMatching(`^${name}: .* does not have ${sha256("other")}$`);
  expect(await look(real.pages, `${other.join("\n")}\n`)).toEqual([upgrade, problem]);
});

test("does not pass a release without packages", async () => {
  const lines = real.sums.trimEnd().split("\n");
  const none = `${lines.filter((line) => !/\.(deb|rpm)$/.test(line)).join("\n")}\n`;
  const problems = await look(real.pages, none);
  expect(problems.filter((problem) => problem.includes("the release has no"))).toHaveLength(2);
});

test("the docs name the version that is to be released, as the check wants", () => {
  const repository = join(import.meta.dirname, "..");
  const read = (path: string) => readFileSync(join(repository, path), "utf8");
  const version = /^version = "(.+)"$/m.exec(read("Cargo.toml"))?.[1] ?? "";
  if (version.includes("-")) return; // the docs go on naming the last full release
  const minor = version.split(".").slice(0, 2).join(".");
  for (const docs of ["docs", `versioned_docs/version-${minor}`]) {
    for (const page of ["install.md", "ci.md"]) {
      const named = read(`website/${docs}/${page}`).match(/(?<=download\/v)\d[^/]*/g);
      expect(named).toEqual([version]);
    }
  }
  // Those of trunk may be about a version to come.
  const action = read(`website/versioned_docs/version-${minor}/ci.md`).match(
    /(?<=md-export@v)[\d.]+/g,
  );
  for (const named of action ?? []) expect(named).toBe(version);
});

test("waits for what becomes right, but not for ever", async () => {
  const answers = [["dnf: old"], ["dnf: old"], []];
  expect(await settle(async () => answers.shift() ?? [], 60_000, 1)).toEqual([]);
  expect(answers).toEqual([]);
  expect(await settle(async () => ["dnf: old"], 20, 1)).toEqual(["dnf: old"]);
});
