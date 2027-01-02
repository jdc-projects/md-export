// Changes the template of PDFs and images, which is in Typst, to see what no test notices: all of it, or one part such as `3/7`.
// Each test runs once, to keep what it asks the program that draws. With a change, that program answers all of it again, and
// only tests that got another answer run.
import {
  appendFileSync,
  chmodSync,
  cpSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";
import { $ } from "bun";
import { NO_DIFFERENCE } from "./no-difference.ts";
import { isInPart } from "./parts.ts";
import { builtTests } from "./tests.ts";

type Change = {
  file: string;
  line: number;
  column: number;
  start: number;
  end: number;
  kind: string;
  to: string;
};
type Asked = { request: string; answer: string; ms: number; tests: string[] };

const root = join(import.meta.dirname, "../..");
const TEMPLATE = "crates/md-export-typst/src/template";
const results = join(root, "target/mutation");
const work = join(root, "target/mutation-template");
const built = join(work, "built");
const program = join(work, "md-export-typst");
/** How long a test or an answer may take, as a change can make it go on for ever. */
const LIMIT = 60_000;
const MOST_LEFT_OUT = 3;
const AT_ONCE = Math.max(1, availableParallelism() - 1);
const which = process.argv[2] ?? "";
const part = /^\d+\/\d+$/.test(which) ? which : "";

/** Whether it is where `tables.typ`, `tables.typ:10` or `tables.typ:10-25` says. */
const isWhere = ({ file, line }: Change) => {
  if (!which || part) return true;
  const [name, lines] = which.split(":");
  const [from = 1, to = from] = lines?.split("-").map(Number) ?? [1, Infinity];
  return name === file && line >= from && line <= to;
};

const inParallel = async <T>(all: T[], run: (one: T) => Promise<void>) => {
  const rest = all.values();
  const worker = async () => {
    for (const one of rest) await run(one);
  };
  await Promise.all(Array.from({ length: AT_ONCE }, worker));
};

const build = async () => {
  rmSync(work, { recursive: true, force: true });
  mkdirSync(results, { recursive: true });
  cpSync(join(root, "target/dist"), built, { recursive: true });
  const features = ["--features", "other-template"];
  await $`cargo build --release --locked --package md-export-typst ${features} --bins --example template_changes`.cwd(
    root,
  );
  cpSync(join(root, "target/release/md-export-typst"), program);
  const inPlace = join(built, "plugins/shared/md-export-typst");
  renameSync(inPlace, `${inPlace}-before`);
  const keep = `if [ -n "$MUTATION_REQUESTS" ]; then /usr/bin/tee "$MUTATION_REQUESTS/$$" | '${program}' "$@"; else exec '${program}' "$@"; fi`;
  writeFileSync(inPlace, `#!/bin/sh\n${keep}\n`);
  chmodSync(inPlace, 0o755);
};

const runTest = async (programs: Record<string, string>, test: string, env: NodeJS.ProcessEnv) => {
  const [name = "", ...which] = test.split(" ");
  const child = Bun.spawn([programs[name] ?? "", ...which, "--exact"], {
    cwd: join(root, "crates/md-export-tests"),
    env: { ...process.env, MD_EXPORT_BIN: join(built, "md-export"), ...env },
    stdout: "ignore",
    stderr: "ignore",
    detached: true, // so that all that it starts can be stopped with it
  });
  const timer = setTimeout(() => process.kill(-child.pid, "SIGKILL"), LIMIT);
  const code = await child.exited;
  clearTimeout(timer);
  return code === 0;
};

/** What each test asks, each once. */
const ask = async (programs: Record<string, string>) => {
  const names: string[] = [];
  for (const [name, path] of Object.entries(programs)) {
    const list = await $`${path} --list`.cwd(join(root, "crates/md-export-tests")).quiet().text();
    for (const [, test = ""] of list.matchAll(/^(.*): test$/gm))
      if (!test.startsWith("random::")) names.push(`${name} ${test}`);
  }
  const asked = new Map<string, string[]>();
  const failed: string[] = [];
  await inParallel(names, async (test) => {
    const folder = mkdtempSync(join(work, "asked-"));
    if (!(await runTest(programs, test, { MUTATION_REQUESTS: folder }))) {
      failed.push(test);
      return;
    }
    for (const file of readdirSync(folder))
      for (const request of readFileSync(join(folder, file), "utf8").split("\n"))
        if (request && !request.includes('"format":"docx"'))
          asked.set(request, [...new Set([...(asked.get(request) ?? []), test])]);
    rmSync(folder, { recursive: true });
  });
  // Such as the one where the program crashes, as what keeps the requests hides that.
  if (failed.length) console.log(`left out, as they fail without a change: ${failed.join(", ")}`);
  if (failed.length > MOST_LEFT_OUT) throw new Error("too many tests fail without a change");
  return asked;
};

/** The answer to each request from one process, or from another after one that crashed. Ends once `take` wants no more. */
const answers = async (
  requests: string[],
  env: NodeJS.ProcessEnv,
  take: (index: number, answer: string, ms: number) => Promise<boolean>,
) => {
  let at = 0;
  while (at < requests.length) {
    const child = Bun.spawn([program], {
      env: { ...process.env, TZ: "UTC", ...env },
      stdin: "pipe",
      stdout: "pipe",
      stderr: "ignore",
    });
    const reader = child.stdout.getReader();
    let isRunning = true;
    while (isRunning && at < requests.length) {
      const from = performance.now();
      const timer = setTimeout(() => child.kill("SIGKILL"), LIMIT);
      const hash = new Bun.CryptoHasher("sha256");
      try {
        await child.stdin.write(`${requests[at]}\n`);
        await child.stdin.flush();
      } catch {} // it crashed, which the answer shows
      for (let isWhole = false; !isWhole;) {
        const { value, done } = await reader.read();
        if (done) {
          isRunning = false;
          hash.update("crashed");
          break;
        }
        hash.update(value);
        isWhole = value.at(-1) === 10;
      }
      clearTimeout(timer);
      if (!(await take(at, hash.digest("hex"), performance.now() - from))) at = requests.length;
      at += 1;
    }
    child.kill("SIGKILL");
    await child.exited;
  }
};

const changed = (change: Change, id: string) => {
  const folder = join(work, `template-${id}`);
  mkdirSync(folder);
  for (const file of readdirSync(join(root, TEMPLATE)))
    if (file !== change.file) symlinkSync(join(root, TEMPLATE, file), join(folder, file));
  const text = readFileSync(join(root, TEMPLATE, change.file));
  const parts = [text.subarray(0, change.start), change.to, text.subarray(change.end)];
  writeFileSync(join(folder, change.file), Buffer.concat(parts.map((one) => Buffer.from(one))));
  return folder;
};

/** Such as `a.typ:3:7: operator: > -> <= in: if a «>» b { c }`. */
const described = ({ file, line, column, start, end, kind, to }: Change) => {
  const text = readFileSync(join(root, TEMPLATE, file));
  const before = text.subarray(text.lastIndexOf(10, start - 1) + 1, start).toString();
  const from = text.subarray(start, end).toString().replace(/\s+/g, " ");
  const after = text.subarray(end).toString().split("\n")[0] ?? "";
  const place = `${before.trimStart().slice(-60)}«${from.slice(0, 120)}»${after.slice(0, 60)}`;
  return `${TEMPLATE}/${file}:${line}:${column}: ${kind}: ${from.slice(0, 120)} -> ${to || "nothing"} in: ${place}`;
};

await build();
const programs = await builtTests();
const asked = await ask(programs);
const all: Asked[] = [];
const requests = [...asked.keys()];
const half = Math.ceil(requests.length / AT_ONCE);
const chunks = Array.from({ length: AT_ONCE }, (_, i) => requests.slice(i * half, (i + 1) * half));
await inParallel(chunks, async (some) => {
  await answers(some, {}, async (index, answer, ms) => {
    const request = some[index] ?? "";
    all.push({ request, answer, ms, tests: asked.get(request) ?? [] });
    return true;
  });
});
all.sort((a, b) => a.ms - b.ms); // as most changes are noticed by any of them
console.log(
  `${asked.size} requests, which take ${Math.round(all.reduce((ms, one) => ms + one.ms, 0))} ms`,
);

const lister = join(root, "target/release/examples/template_changes");
const files = readdirSync(join(root, TEMPLATE))
  .map((file) => join(TEMPLATE, file))
  .toSorted();
const lines = (await $`${lister} ${files}`.cwd(root).text()).trim().split("\n");
// oxlint-disable-next-line typescript/no-unsafe-type-assertion -- our own program made it
const changes = lines.map((line, id) => ({ id: `${id}`, change: JSON.parse(line) as Change }));
const chosen = changes.filter(({ id, change }) => isInPart(id, part) && isWhere(change));
if (!chosen.length) throw new Error(`nothing to change in ${which}`);
const missed = join(results, "missed.txt");
writeFileSync(missed, "");
const ofAll = all.map(({ request }) => request);
const useful = new Set<string>();
let count = 0;
await inParallel(chosen, async ({ id, change }) => {
  const env = { MUTATION_TEMPLATE: changed(change, id) };
  const tried = new Set<string>();
  const noticedBy: string[] = [];
  await answers(ofAll, env, async (index, answer) => {
    if (answer === all[index]?.answer) return true;
    for (const test of all[index]?.tests ?? []) {
      if (tried.has(test)) continue;
      tried.add(test);
      if (await runTest(programs, test, env)) continue;
      noticedBy.push(test);
      useful.add(test);
      return false;
    }
    return true;
  });
  rmSync(env.MUTATION_TEMPLATE, { recursive: true });
  count += 1;
  if (count % 100 === 0) console.log(`${count} of ${chosen.length}`);
  if (noticedBy.length) return;
  const gap = described(change);
  const isKnown = NO_DIFFERENCE.some(
    (known) =>
      gap.startsWith(`${known.file}:`) && known.change.test(gap.replace(/^.*?:\d+:\d+: /, "")),
  );
  if (isKnown) return;
  const line = `${gap}${tried.size ? "" : " (no answer is different)"}`;
  console.log(line);
  appendFileSync(missed, `${line}\n`);
});

// Or a test that fails for another reason, such as a full disk, would seem to notice every change.
const broken: string[] = [];
await inParallel([...useful], async (test) => {
  if (!(await runTest(programs, test, { MUTATION_TEMPLATE: join(root, TEMPLATE) })))
    broken.push(test);
});
if (broken.length) throw new Error(`these fail without a change too: ${broken.join(", ")}`);
