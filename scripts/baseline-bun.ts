// Fetches the Bun that every x86-64 processor can run, as mise picks one for this computer's:
// bun scripts/baseline-bun.ts <new folder>
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [to] = process.argv.slice(2);
if (!to) throw new Error("needs a new folder");
const systems: Partial<Record<NodeJS.Platform, string>> = { win32: "windows", linux: "linux" };
const platform = `platforms.${systems[process.platform]}-x64-baseline`;
type Lock = {
  tools: { bun: Array<Record<string, { url: string; checksum: string } | undefined>> };
};
const text = readFileSync(join(import.meta.dirname, "../mise.lock"), "utf8");
// oxlint-disable-next-line typescript/no-unsafe-type-assertion -- mise writes it so
const lock = Bun.TOML.parse(text) as Lock;
const bun = lock.tools.bun[0]?.[platform];
if (!bun) throw new Error(`mise.lock has no Bun for ${platform}`);
const { url, checksum } = bun;

const answer = await fetch(url);
if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
const archive = new Uint8Array(await answer.arrayBuffer());
const found = `sha256:${createHash("sha256").update(archive).digest("hex")}`;
if (found !== checksum) throw new Error(`${url} has ${found}, not ${checksum}`);
mkdirSync(to, { recursive: true });
writeFileSync(join(to, "bun.zip"), archive);
