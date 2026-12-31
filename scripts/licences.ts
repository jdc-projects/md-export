// Gathers the licences of what a release holds, with the Bun that runs this: bun scripts/licences.ts <folder to replace>
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";

const [to] = process.argv.slice(2);
if (!to) throw new Error("needs the folder to replace");
const root = join(import.meta.dirname, "..");
const copy = (from: string, name: string) => cpSync(join(root, from), join(to, name));

rmSync(to, { recursive: true, force: true });
for (const folder of [
  "bun",
  "docx",
  "emoji",
  "fonts",
  "mathjax",
  "mermaid",
  "qr",
  "rust",
  "vega",
  "yaml",
])
  mkdirSync(join(to, folder), { recursive: true });

const run = (command: string, ...args: string[]) => {
  const { status, stdout, error } = spawnSync(command, args, {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 1e9,
    stdio: ["ignore", "pipe", "inherit"],
  });
  if (status !== 0) throw error ?? new Error(`${command} failed`);
  return stdout;
};
const download = async (repo: string, commit: string, path: string) => {
  const get = () => fetch(`https://raw.githubusercontent.com/${repo}/${commit}/${path}`);
  let answer = await get();
  for (let tries = 1; answer.status >= 500 && tries < 4; tries++) {
    await Bun.sleep(tries * 5000);
    answer = await get();
  }
  if (!answer.ok) throw new Error(`no ${path} in ${repo} at ${commit}: ${answer.status}`);
  return answer.text();
};

type Crate = {
  name: string;
  version: string;
  authors: string[];
  repository: string | null;
  manifest_path: string;
};
type Licence = { name: string; text: string; used_by: Array<{ crate: Crate }> };
type Rust = { crates: Array<{ package: Crate }>; licenses: Licence[] };

/** What a tool or package wrote, in the form that the caller expects: nothing checks it. */
const parse = <T>(text: string): T => {
  // oxlint-disable-next-line typescript/no-unsafe-return -- the tool's own format
  return JSON.parse(text);
};

// Not the whole workspace, as that has libraries for tests and profiling, which no release has.
const crates = new Map<string, Crate>();
const licences = new Map<string, { name: string; text: string; crates: Map<string, Crate> }>();
for (const program of ["md-export", "md-export-html", "md-export-text-addon", "md-export-typst"]) {
  const manifest = `crates/${program}/Cargo.toml`;
  const options = ["--config", ".cargo/about.toml", "--manifest-path", manifest];
  const rust = parse<Rust>(
    run("cargo-about", "generate", ...options, "--locked", "--fail", "--format", "json"),
  );
  for (const { package: crate } of rust.crates) crates.set(crate.manifest_path, crate);
  for (const { name, text, used_by } of rust.licenses) {
    const key = `${name}\n${text}`;
    const licence = licences.get(key) ?? { name, text, crates: new Map<string, Crate>() };
    for (const { crate } of used_by) licence.crates.set(crate.manifest_path, crate);
    licences.set(key, licence);
  }
}
const title = ({ name, version, authors, repository }: Crate) =>
  `- ${name} ${version}${authors.length ? `, by ${authors.join(", ")}` : ""}${repository ? ` (${repository})` : ""}`;
const line = "=".repeat(80);
const section = (about: string[], text: string) =>
  `${line}\n${about.join("\n")}\n${line}\n\n${text.trim()}\n`;

writeFileSync(
  join(to, "rust/licences.txt"),
  [
    "The Rust libraries in md-export and its plugins, by licence. notices.txt has the files that came with them.\n",
    ...[...licences.values()].map(({ name, text, crates: users }) =>
      section([name, ...[...users.values()].map(title)], text),
    ),
  ].join("\n"),
);

// Fonts and data in a library have notices of their own, which `cargo-about` does not look for.
const isNotice = (path: string) =>
  /^(licen[cs]e|copying|copyright|notice)/i.test(basename(path)) && !/\.(rs|html)$/.test(path);
const notices = new Map<string, string[]>();
for (const crate of crates.values()) {
  const folder = dirname(crate.manifest_path);
  for (const path of readdirSync(folder, { recursive: true, encoding: "utf8" })
    .filter(isNotice)
    .sort()) {
    let text: string;
    try {
      text = readFileSync(join(folder, path), "utf8").trim();
    } catch (error) {
      if (error instanceof Error && "code" in error && error.code === "EISDIR") continue;
      throw error;
    }
    notices.set(text, [...(notices.get(text) ?? []), `- ${crate.name} ${crate.version}: ${path}`]);
  }
}
writeFileSync(
  join(to, "rust/notices.txt"),
  [...notices].map(([text, from]) => section(from, text)).join("\n"),
);

const sysroot = run("rustc", "--print", "sysroot").trim();
cpSync(
  join(sysroot, "share/doc/rust/COPYRIGHT-library.html"),
  join(to, "rust/standard-library.html"),
);

const twoFace = [...crates.values()].find((crate) => crate.name === "two-face");
if (!twoFace) throw new Error("two-face is no longer used");
const { git } = parse<{ git: { sha1: string } }>(
  readFileSync(join(dirname(twoFace.manifest_path), ".cargo_vcs_info.json"), "utf8"),
);
writeFileSync(
  join(to, "rust/code-highlighting.md"),
  await download("CosmicHorrorDev/two-face", git.sha1, "generated/acknowledgements_full.md"),
);

const fonts = "crates/md-export-text/fonts";
for (const name of readdirSync(join(root, fonts))) {
  if (name.endsWith("-LICENSE.txt")) copy(`${fonts}/${name}`, `fonts/${name}`);
}
for (const name of ["LICENSE", "THIRD_PARTY_NOTICES"])
  copy(`node_modules/mermaid/${name}`, `mermaid/${name}`);
copy("node_modules/mathjax/LICENSE", "mathjax/LICENSE"); // of its fonts too
copy("node_modules/yaml/LICENSE", "yaml/LICENSE");
copy("node_modules/gemoji/license", "emoji/LICENSE");
copy("node_modules/uqr/LICENSE", "qr/LICENSE");
// The bundle of docx holds the others, two of which are not packages here.
for (const name of ["docx", "fflate", "nanoid"])
  copy(`node_modules/${name}/LICENSE`, `docx/${name}.txt`);
for (const [name, tag] of Object.entries({ events: "v3.3.0", "stream-browserify": "v3.0.0" }))
  writeFileSync(join(to, `docx/${name}.txt`), await download(`browserify/${name}`, tag, "LICENSE"));

// Vega's bundle holds the libraries that it needs, and those that they need.
const inVega = new Set(["vega", "vega-lite", "vega-interpreter"]);
for (const name of inVega) {
  const { dependencies = {} } = parse<{ dependencies?: Record<string, string> }>(
    readFileSync(join(root, "node_modules", name, "package.json"), "utf8"),
  );
  for (const other of Object.keys(dependencies)) inVega.add(other);
}
writeFileSync(
  join(to, "vega/licences.txt"),
  [...inVega]
    .sort()
    .map((name) => {
      const folder = join(root, "node_modules", name);
      const file = readdirSync(folder).find(isNotice);
      if (!file) throw new Error(`${name} has no licence`);
      return section([name], readFileSync(join(folder, file), "utf8"));
    })
    .join("\n"),
);

const tag = `bun-v${process.versions.bun}`;
writeFileSync(join(to, "bun/LICENSE.md"), await download("oven-sh/bun", tag, "LICENSE.md"));
for (const name of readdirSync(join(root, "licences"))) copy(`licences/${name}`, `bun/${name}`);
writeFileSync(
  join(to, "bun/README.txt"),
  `runtimes/bun is Bun ${process.versions.bun}, unchanged from https://github.com/oven-sh/bun/releases/tag/${tag}
Its source, and what is needed to build it again: https://github.com/oven-sh/bun/tree/${tag}

It holds libraries under the GNU LGPL, versions 2 and 2.1. LICENSE.md lists them, and explains how to build Bun with
changes to them. To use such a Bun with md-export, put it in the place of runtimes/bun.
`,
);
