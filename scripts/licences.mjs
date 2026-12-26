// Gathers the licences of what a release holds, with the Bun that runs this: bun scripts/licences.mjs <folder to replace>
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";

const [to] = process.argv.slice(2);
if (!to) throw new Error("needs the folder to replace");
const root = join(import.meta.dirname, "..");
const copy = (from, name) => cpSync(join(root, from), join(to, name));

rmSync(to, { recursive: true, force: true });
for (const folder of ["bun", "fonts", "mathjax", "mermaid", "rust", "vega", "yaml"])
  mkdirSync(join(to, folder), { recursive: true });

const run = (command, ...args) => {
  const { status, stdout, error } = spawnSync(command, args, {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 1e9,
    stdio: ["ignore", "pipe", "inherit"],
  });
  if (status !== 0) throw error ?? new Error(`${command} failed`);
  return stdout;
};
const download = async (repo, commit, path) => {
  const get = () => fetch(`https://raw.githubusercontent.com/${repo}/${commit}/${path}`);
  let answer = await get();
  for (let tries = 1; answer.status >= 500 && tries < 4; tries++) {
    await Bun.sleep(tries * 5000);
    answer = await get();
  }
  if (!answer.ok) throw new Error(`no ${path} in ${repo} at ${commit}: ${answer.status}`);
  return answer.text();
};

const rust = JSON.parse(
  run("cargo-about", "generate", "--locked", "--workspace", "--fail", "--format", "json"),
);
const crates = rust.crates.map((entry) => entry.package);
const title = ({ name, version, authors, repository }) =>
  `- ${name} ${version}${authors.length ? `, by ${authors.join(", ")}` : ""}${repository ? ` (${repository})` : ""}`;
const line = "=".repeat(80);
const section = (about, text) => `${line}\n${about.join("\n")}\n${line}\n\n${text.trim()}\n`;

writeFileSync(
  join(to, "rust/licences.txt"),
  [
    "The Rust libraries in md-export and its plugins, by licence. notices.txt has the files that came with them.\n",
    ...rust.licenses.map(({ name, text, used_by }) =>
      section([name, ...used_by.map((use) => title(use.crate))], text),
    ),
  ].join("\n"),
);

// Fonts and data in a library have notices of their own, which `cargo-about` does not look for.
const isNotice = (path) =>
  /^(licen[cs]e|copying|copyright|notice)/i.test(basename(path)) && !/\.(rs|html)$/.test(path);
const notices = new Map();
for (const crate of crates) {
  const folder = dirname(crate.manifest_path);
  for (const path of readdirSync(folder, { recursive: true }).filter(isNotice).sort()) {
    let text;
    try {
      text = readFileSync(join(folder, path), "utf8").trim();
    } catch (error) {
      if (error.code === "EISDIR") continue;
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

const twoFace = crates.find((crate) => crate.name === "two-face");
const { git } = JSON.parse(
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

// Vega's bundle holds the libraries that it needs, and those that they need.
const inVega = new Set(["vega", "vega-lite", "vega-interpreter"]);
for (const name of inVega) {
  const { dependencies = {} } = JSON.parse(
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
