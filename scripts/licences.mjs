// Gathers the licences of what a release holds, with the Bun that runs this: bun scripts/licences.mjs <folder to replace>
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [to] = process.argv.slice(2);
if (!to) throw new Error("needs the folder to replace");
const root = join(import.meta.dirname, "..");
const copy = (from, name) => cpSync(join(root, from), join(to, name));

rmSync(to, { recursive: true, force: true });
for (const folder of ["bun", "fonts", "mermaid"]) mkdirSync(join(to, folder), { recursive: true });

const about = [
  "generate",
  "--locked",
  "--workspace",
  "--fail",
  "--output-file",
  join(to, "rust.txt"),
  "about.hbs",
];
if (spawnSync("cargo-about", about, { cwd: root, stdio: "inherit" }).status !== 0)
  throw new Error("cargo-about failed");

const fonts = "crates/md-export-text/fonts";
for (const name of readdirSync(join(root, fonts))) {
  if (name.endsWith("-LICENSE.txt")) copy(`${fonts}/${name}`, `fonts/${name}`);
}
for (const name of ["LICENSE", "THIRD_PARTY_NOTICES"])
  copy(`node_modules/mermaid/${name}`, `mermaid/${name}`);

const tag = `bun-v${process.versions.bun}`;
const answer = await fetch(`https://raw.githubusercontent.com/oven-sh/bun/${tag}/LICENSE.md`);
if (!answer.ok) throw new Error(`no licence for ${tag}: ${answer.status}`);
writeFileSync(join(to, "bun/LICENSE.md"), await answer.text());
for (const name of readdirSync(join(root, "licences"))) copy(`licences/${name}`, `bun/${name}`);
writeFileSync(
  join(to, "bun/README.txt"),
  `runtimes/bun is Bun ${process.versions.bun}, unchanged from https://github.com/oven-sh/bun/releases/tag/${tag}
Its source, and what is needed to build it again: https://github.com/oven-sh/bun/tree/${tag}

It holds libraries under the GNU LGPL, versions 2 and 2.1. LICENSE.md lists them, and explains how to build Bun with
changes to them. To use such a Bun with md-export, put it in the place of runtimes/bun.
`,
);
