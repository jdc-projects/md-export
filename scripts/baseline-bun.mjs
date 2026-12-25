// Fetches the Bun that every x86-64 processor can run, as mise picks one for this computer's:
// bun scripts/baseline-bun.mjs <new folder>
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [to] = process.argv.slice(2);
if (!to) throw new Error("needs a new folder");
const system = { win32: "windows", darwin: "macos", linux: "linux" }[process.platform];
const [bun] = Bun.TOML.parse(readFileSync(join(import.meta.dirname, "../mise.lock"), "utf8")).tools
  .bun;
const { url, checksum } = bun[`platforms.${system}-x64-baseline`];

const answer = await fetch(url);
if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
const archive = new Uint8Array(await answer.arrayBuffer());
const found = `sha256:${createHash("sha256").update(archive).digest("hex")}`;
if (found !== checksum) throw new Error(`${url} has ${found}, not ${checksum}`);
mkdirSync(to, { recursive: true });
writeFileSync(join(to, "bun.zip"), archive);
