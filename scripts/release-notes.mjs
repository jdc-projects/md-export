// Prints what the changelog says of a version, and fails if that is nothing:
// bun scripts/release-notes.mjs <version> [changelog]
import { readFileSync } from "node:fs";
import { join } from "node:path";

const [version, changelog = join(import.meta.dirname, "../CHANGELOG.md")] = process.argv.slice(2);
if (!version) throw new Error("needs a version");
// A pre-release tries out what is still to be released.
const name = version.includes("-") ? "Unreleased" : version;

const [, ...parts] = readFileSync(changelog, "utf8").split(/^## (?=\[)/m);
const part = parts.find((part) => part.startsWith(`[${name}]`)) ?? "";
const notes = part
  .replace(/^.*/, "") // the rest of its heading
  .replace(/^\[(Unreleased|\d[^\]]*)\]: .*$/gm, "") // the addresses of the headings, after the last part
  .trim();
if (!notes.replace(/^#.*$|<!--[^]*?-->/gm, "").trim()) {
  console.error(`CHANGELOG.md says nothing under "${name}", which ${version} needs`);
  process.exit(1);
}
console.log(notes);
