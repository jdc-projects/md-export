// Shows which functions of md-export and its plugins take the time, or hold the memory, on macOS and Linux:
// bun scripts/profile.ts [--memory] <document> [option of `convert`...], or a scenario of the performance test
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { basename, join, resolve } from "node:path";
import { argv, env, execPath } from "node:process";

import { write } from "./performance-documents.ts";
import { SCENARIOS } from "./performance-scenarios.ts";
import { folded, places, summary, times } from "./profile-read.ts";

const memory = argv.includes("--memory");
const [what, ...options] = argv.slice(2).filter((argument) => argument !== "--memory");
if (!what) throw new Error("needs a document, or a scenario of the performance test");

const root = resolve(import.meta.dirname, "..");
const target = join(root, "target/profile");
const dist = join(target, "dist");
const kind = memory ? "memory" : "time";
const results = join(target, `${basename(what).replace(/\.\w+$/, "")}-${kind}`);

function run(command: string[], more: Record<string, string> = {}, cwd = root) {
  const { success } = Bun.spawnSync(command, {
    cwd,
    env: { ...env, ...more },
    stdio: ["ignore", "inherit", "inherit"],
  });
  if (!success) throw new Error(`failed: ${command.join(" ")}`);
}

/** The release, but its functions have names. */
function build() {
  const programs = ["md-export", "md-export-html", "md-export-typst"];
  const features = programs.map((name) => `${name}/profile`).join(",");
  const flags = ["--locked", "--workspace", "--profile", "profiling", "--features", features];
  run(["cargo", "build", ...flags], {
    CARGO_TARGET_DIR: join(root, "target"),
    RUSTFLAGS: "-C force-frame-pointers=yes", // which heapscope needs on x86-64
  });
  run([execPath, join(root, "scripts/assemble.ts"), join(root, "target/profiling"), dist]);
}

/** Has Bun say what the scripts do. md-export gives it no settings from outside, so another program takes its place. */
function watchScripts() {
  const bun = join(dist, "runtimes/bun");
  renameSync(bun, `${bun}-itself`);
  const script = `#!/bin/sh
exec "$0-itself" --cpu-prof-md --cpu-prof-dir="$MD_EXPORT_SCRIPTS" "$@"
`;
  writeFileSync(bun, script);
  chmodSync(bun, 0o755);
}

/** The program that finds the names of functions in what heapscope recorded, of the version that our programs have. */
function symbolizer() {
  const lock = readFileSync(join(root, "Cargo.lock"), "utf8");
  const version = /name = "heapscope"\nversion = "([^"]+)"/.exec(lock)?.[1] ?? "";
  const tools = join(target, `heapscope-${version}`);
  const program = join(tools, "bin/heapscope-symbolize");
  if (!existsSync(program))
    run(["cargo", "install", "heapscope", "--locked", "--version", version, "--root", tools]);
  return program;
}

build();
rmSync(results, { recursive: true, force: true });
mkdirSync(results, { recursive: true });
const scenario = SCENARIOS.find(({ name }) => name === what);
const folder = scenario ? join(results, "work") : process.cwd();
if (scenario) {
  mkdirSync(join(folder, "out"), { recursive: true });
  write(folder, scenario.files());
}
const command = [
  join(dist, "md-export"),
  ...(scenario?.args ?? ["convert", resolve(what), ...options]),
];
const files = (end: string) =>
  readdirSync(results)
    .filter((name) => name.endsWith(end))
    .sort();
const text = (name: string) => readFileSync(join(results, name), "utf8");

const parts: string[] = [];
if (memory) {
  run(command, { MD_EXPORT_HEAP: results }, folder);
  const program = symbolizer();
  for (const name of files(".json")) {
    const flags = ["--quiet", "--format", "folded", "--metric", "atGmaxBytes"];
    const found = Bun.spawnSync([program, ...flags, join(results, name)]);
    if (!found.success) throw new Error(found.stderr.toString());
    const stacks = folded(found.stdout.toString());
    parts.push(summary(`${name.replace(".json", "")}, at its peak`, stacks, "MB"));
  }
} else {
  const profile = join(results, "samply.json.gz");
  const flags = ["--save-only", "--unstable-presymbolicate", "--output", profile];
  run(["samply", "record", ...flags, "--", ...command], {}, folder);
  const found = times(new Uint8Array(readFileSync(profile)), text("samply.json.syms.json"));
  for (const [name, stacks] of found) parts.push(summary(name, stacks, "ms"));
  // Apart, as recording these takes time, and samply cannot follow a script on a Mac.
  watchScripts();
  const more = { MD_EXPORT_SCRIPTS: results, MD_EXPORT_TIMES: results };
  run(command, more, folder);
  for (const name of files(".json").filter((name) => name.startsWith("typst-")))
    parts.push(summary("Typst, by place in our template", places(text(name)), "ms"));
  for (const name of files(".md")) {
    const [, ...top] = /\*\*Top 10:\*\* (.*)/.exec(text(name)) ?? [];
    parts.push(`## Scripts, ${name}\n${top.join("")}\n`);
  }
}
if (scenario) rmSync(folder, { recursive: true });
writeFileSync(join(results, "summary.txt"), parts.join("\n"));
console.log(parts.join("\n"));
const all = memory
  ? `each .html in ${results} has all of it, for a browser`
  : `samply load ${join(results, "samply.json.gz")}, for all of it in a browser`;
console.error(`This is in ${join(results, "summary.txt")}. ${all}`);
