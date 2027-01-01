// Measures how md-export copes with documents of many kinds and sizes, on macOS and Linux:
// bun scripts/performance.ts <md-export> [--before <another md-export>] [--quick] [--to <folder>] [scenario...]
// It writes performance.json, and performance.md for people. A scenario that fails is a result too.
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { arch, cpus, platform, tmpdir, totalmem } from "node:os";
import { basename, join, resolve } from "node:path";
import { parseArgs } from "node:util";

import { write } from "./performance-documents.ts";
import { SCENARIOS, type Scenario } from "./performance-scenarios.ts";

const { values: options, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    before: { type: "string" },
    quick: { type: "boolean", default: false },
    to: { type: "string", default: "target/performance" },
  },
});
const [program, ...names] = positionals;
if (!program) throw new Error("needs the md-export to measure");
for (const name of names) {
  if (!SCENARIOS.some((scenario) => scenario.name === name)) {
    throw new Error(`no scenario ${name}: ${SCENARIOS.map(({ name }) => name).join(", ")}`);
  }
}

const RUNS = 5;
/** Apart from those, as watching slows it down. */
const WATCHED = 10;
/** After this many seconds, a program has no more runs of a scenario. */
const ENOUGH = options.quick ? 4 : 20;
/** The same for watched runs: what takes long also takes much memory, which differs less. */
const WATCHED_ENOUGH = 3;
const PAUSE = 10;
const MB = 1024 ** 2;

type Measured = {
  /** Each run, in seconds. */
  runs: number[];
  /** That in the middle. */
  seconds?: number;
  /** The seconds that processors worked for md-export and its plugins, in the run in the middle. */
  processor?: number;
  /** The most that md-export and its plugins had at the same time in each watched run, in MB. */
  peaks?: number[];
  /** That of the run with the most, as a short peak can be missed, but not seen where there is none. */
  memory?: number;
  /** What all processes of each program had at that moment, in MB. */
  programs?: Record<string, number>;
  /** All that it wrote, in MB. */
  output?: number;
  failure?: string;
};

const work = mkdtempSync(join(tmpdir(), "md-export-performance-"));
const home = join(work, "home");
// Nothing of whoever runs this changes the results.
const env = {
  PATH: process.env["PATH"],
  HOME: home,
  XDG_CONFIG_HOME: join(home, "config"),
  XDG_DATA_HOME: join(home, "data"),
  SOURCE_DATE_EPOCH: "1767225600",
};

const sum = (sizes: Iterable<number>) => [...sizes].reduce((all, size) => all + size, 0);

/** What counts the work of all processes in the same control group as this one, on Linux. */
const counter = (() => {
  if (platform() !== "linux") return undefined;
  const group = /^0::(.*)$/m.exec(readFileSync("/proc/self/cgroup", "utf8"))?.[1];
  const path = group && join("/sys/fs/cgroup", group, "cpu.stat");
  return path && existsSync(path) ? path : undefined;
})();

/** The seconds that processors have worked for all of them so far. */
const worked = () =>
  Number(/^usage_usec (\d+)$/m.exec(counter ? readFileSync(counter, "utf8") : "")?.[1] ?? 0) / 1e6;

/** The memory of each program that a process has started, in MB. */
async function memoryOf(root: number): Promise<Map<string, number>> {
  const listed = await Bun.$`ps -A -o pid=,ppid=,rss=,comm=`.quiet().text();
  const processes = listed
    .trim()
    .split("\n")
    .map((line) => {
      const [pid, parent, size, ...path] = line.trim().split(/\s+/);
      // Linux says no more of a name than 15 characters.
      const short = basename(path.join(" ")).slice(0, 15);
      // So does md-export call itself there when it starts itself again, from /proc/self/exe.
      const name = short === "exe" ? "md-export" : short;
      return { pid: Number(pid), parent: Number(parent), size: Number(size) / 1024, name };
    });
  const family = new Set([root]);
  // A process may be listed before the one that started it.
  for (let size = 0; size !== family.size;) {
    size = family.size;
    for (const { parent, pid } of processes) if (family.has(parent)) family.add(pid);
  }
  family.delete(root); // which only watches
  const sizes = new Map<string, number>();
  for (const { name, pid, size } of processes)
    if (family.has(pid)) sizes.set(name, (sizes.get(name) ?? 0) + size);
  return sizes;
}

type Run = {
  seconds: number;
  processor: number;
  memory: number;
  programs: Record<string, number>;
  failure?: string;
};

async function run(
  md: string,
  { args, limit }: Scenario,
  folder: string,
  watch: boolean,
): Promise<Run> {
  rmSync(join(folder, "out"), { recursive: true, force: true });
  mkdirSync(join(folder, "out"));
  const start = performance.now();
  const before = worked();
  const watched = [process.execPath, join(import.meta.dirname, "performance-peak.ts"), `${limit}`];
  const child = Bun.spawn([...(watch ? watched : []), md, ...args], {
    cwd: folder,
    env,
    stdout: "pipe",
    stderr: "pipe",
    ...(!watch && { timeout: limit * 1000 }), // the other one stops it itself
  });
  const said = new Response(child.stdout).text();
  const log = new Response(child.stderr).text();
  let memory = 0;
  let programs: Record<string, number> = {};
  while (watch && child.exitCode === null && child.signalCode === null) {
    const sizes = await memoryOf(child.pid);
    const all = sum(sizes.values());
    if (all > memory) {
      memory = all;
      programs = Object.fromEntries([...sizes].map(([name, size]) => [name, Math.round(size)]));
    }
    await Promise.race([child.exited, Bun.sleep(PAUSE)]);
  }
  const code = await child.exited;
  // That of the largest process alone, as a short run is over before anybody has looked at it often enough.
  if (watch) memory = Math.max(memory, Number(await said) / MB);
  const seconds = (performance.now() - start) / 1000;
  // The other way leaves out a program that a plugin started and did not wait for.
  const processor = counter
    ? worked() - before
    : Number(child.resourceUsage()?.cpuTime.total ?? 0) / 1e6;
  if (code === 0) return { seconds, processor, memory, programs };
  const why = child.signalCode
    ? `stopped after ${limit} s`
    : `exit code ${code}: ${(await log).trim().slice(-300)}`;
  return { seconds, processor, memory, programs, failure: why };
}

function sizeOf(folder: string): number {
  const files = readdirSync(folder, { recursive: true, withFileTypes: true });
  const sizes = files
    .filter((file) => file.isFile())
    .map((file) => statSync(join(file.parentPath, file.name)).size);
  return sum(sizes) / MB;
}

const rounded = (value: number, digits = 3) => Number(value.toFixed(digits));

const middleOf = <T>(all: T[], value: (one: T) => number) =>
  all.toSorted((a, b) => value(a) - value(b))[Math.floor((all.length - 1) / 2)];

/** Measures each program in turn, so that what slows the computer down for a while slows both. */
async function measure(scenario: Scenario, programs: string[]): Promise<Measured[]> {
  const folder = join(work, scenario.name);
  mkdirSync(folder);
  write(folder, scenario.files());
  const results = programs.map((md) => ({
    md,
    measured: { runs: [] } as Measured,
    processor: [] as number[],
    watched: [] as Run[],
  }));
  const working = () => results.filter(({ measured }) => measured.failure === undefined);
  let spent = 0;
  for (let count = 0; count < RUNS && spent < ENOUGH * programs.length; count++) {
    for (const { md, measured, processor } of working()) {
      const done = await run(md, scenario, folder, false);
      spent += done.seconds;
      if (done.failure === undefined) {
        measured.runs.push(rounded(done.seconds));
        processor.push(done.processor);
      } else measured.failure = done.failure;
    }
  }
  spent = 0;
  for (let count = 0; count < WATCHED && spent < WATCHED_ENOUGH * programs.length; count++) {
    for (const { md, measured, watched } of working()) {
      const done = await run(md, scenario, folder, true);
      spent += done.seconds;
      if (done.failure !== undefined) measured.failure = done.failure;
      watched.push(done);
      measured.output = rounded(sizeOf(join(folder, "out")), 2);
    }
  }
  for (const { measured, processor, watched } of results) {
    const most = watched.toSorted((a, b) => b.memory - a.memory)[0];
    if (most) {
      measured.peaks = watched.map(({ memory }) => Math.round(memory));
      measured.memory = Math.round(most.memory);
      measured.programs = most.programs;
    }
    if (measured.failure !== undefined) continue;
    const seconds = middleOf(measured.runs, (run) => run);
    if (seconds !== undefined) measured.seconds = seconds;
    const work = middleOf(processor, (run) => run);
    if (work !== undefined) measured.processor = rounded(work);
  }
  rmSync(folder, { recursive: true });
  return results.map(({ measured }) => measured);
}

const versionOf = (md: string) =>
  Bun.spawnSync([md, "--version"], { env }).stdout.toString().trim();

const programs = [program, ...(options.before ? [options.before] : [])].map((path) =>
  resolve(path),
);
const versions = programs.map(versionOf);
const machine = {
  system: `${platform()} ${arch()}`,
  processor: cpus()[0]?.model ?? "unknown",
  cores: cpus().length,
  memory: Math.round(totalmem() / MB / 1024),
};

const chosen = SCENARIOS.filter(({ name, quick }) =>
  names.length > 0 ? names.includes(name) : !options.quick || quick,
);
const scenarios = [];
for (const scenario of chosen) {
  const [now, before] = await measure(scenario, programs);
  const { name, about } = scenario;
  scenarios.push({ name, about, ...now, ...(before && { before }) });
  const said = [now, before].map(
    (result) => result && (result.failure ?? `${result.seconds} s, ${result.memory} MB`),
  );
  console.error(`${name}: ${said.filter(Boolean).join("; before: ")}`);
}
rmSync(work, { recursive: true });

const number = (value: number | undefined, unit: string) =>
  value === undefined
    ? ""
    : `${value >= 10 ? Math.round(value).toLocaleString("en") : value.toFixed(value < 1 ? 2 : 1)} ${unit}`;
/** How the time or memory differs from before, in percent. */
const change = (now?: number, before?: number) => {
  if (!now || !before) return "";
  const percent = Math.round((now / before - 1) * 100);
  return `${percent > 0 ? "+" : ""}${percent}%`;
};
const rows = scenarios.map(({ about, before, failure, memory, output, seconds }) => {
  const cells = [
    about,
    failure === undefined ? number(seconds, "s") : "failed",
    ...(options.before ? [change(seconds, before?.seconds)] : []),
    number(memory, "MB"),
    ...(options.before ? [change(memory, before?.memory)] : []),
    number(output, "MB"),
  ];
  return `| ${cells.join(" | ")} |`;
});
const heads = options.before
  ? ["What", "Time", "Change", "Memory", "Change", "Output"]
  : ["What", "Time", "Memory", "Output"];
const compared = options.before
  ? `, and how that differs from ${versions[1]} on the same computer`
  : "";
const page = `${versions[0]} on ${machine.system}, ${machine.processor}, ${machine.cores} cores, ${machine.memory} GB${compared}:

| ${heads.join(" | ")} |
| --- |${" ---: |".repeat(heads.length - 1)}
${rows.join("\n")}
`;
mkdirSync(options.to, { recursive: true });
const all = {
  version: versions[0],
  ...(options.before && { before: versions[1] }),
  machine,
  scenarios,
};
writeFileSync(join(options.to, "performance.json"), `${JSON.stringify(all, null, 2)}\n`);
writeFileSync(join(options.to, "performance.md"), page);
console.log(page);
