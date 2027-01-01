import { afterAll, expect, setDefaultTimeout, test } from "bun:test";
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

setDefaultTimeout(60_000); // they start many programs

const folder = mkdtempSync(join(tmpdir(), "performance-"));
afterAll(() => rmSync(folder, { recursive: true }));

/** A pretend md-export, which does this once asked to convert. */
function pretend(version: string, script: string): string {
  const path = join(folder, version);
  const say = `[ "$1" = --version ] && { echo "md-export ${version}"; exit; }`;
  writeFileSync(path, `#!/bin/sh\n${say}\n${script}\n`);
  chmodSync(path, 0o755);
  return path;
}

test.skipIf(process.platform === "win32")("a failure is a result, and the rest goes on", () => {
  const works = pretend("2.0.0", "sleep 0.05; head -c 2097152 /dev/zero > out/page");
  const fails = pretend(
    "1.0.0",
    'case $4 in *.pdf) echo "no such thing" >&2; exit 1 ;; esac; sleep 0.05; echo > out/page',
  );
  const to = join(folder, "results");
  const args = [works, "--before", fails, "--to", to, "small-pdf", "small-html"];
  const { exitCode } = Bun.spawnSync(
    [process.execPath, join(import.meta.dirname, "performance.ts"), ...args],
    { stdout: "ignore", stderr: "ignore" },
  );
  expect(exitCode).toBe(0);

  const result: unknown = JSON.parse(readFileSync(join(to, "performance.json"), "utf8"));
  const number: unknown = expect.any(Number);
  const programs: unknown = expect.any(Object);
  const measured = {
    runs: Array(5).fill(number),
    seconds: number,
    processor: number,
    memory: number,
    programs,
  };
  expect(result).toMatchObject({
    version: "md-export 2.0.0",
    before: "md-export 1.0.0",
    scenarios: [
      {
        name: "small-pdf",
        ...measured,
        output: 2,
        before: { runs: [], failure: "exit code 1: no such thing" },
      },
      { name: "small-html", ...measured, output: 2, before: measured },
    ],
  });
  // Below 30 MB, so not that of the one who measures.
  const [, , , , pdf, html] = readFileSync(join(to, "performance.md"), "utf8").split("\n");
  expect(pdf).toMatch(
    /^\| One page to PDF \| 0\.\d\d s \|  \| (?:\d\.\d+|[12]\d) MB \|  \| 2\.0 MB \|$/,
  );
  expect(html).toMatch(
    /^\| One page to HTML \| 0\.\d\d s \| [+-]?\d+% \| (?:\d\.\d+|[12]\d) MB \| [+-]?\d+% \| 2\.0 MB \|$/,
  );
});

test.skipIf(process.platform === "win32")(
  "memory is the most of all runs, and work in a program of its own counts",
  () => {
    const count = join(folder, "count");
    // dd has a block in memory at once. The first five runs are not watched.
    const uses = pretend(
      "3.0.0",
      `echo >> ${count}
case $(($(wc -l < ${count}))) in 6) size=40 ;; 7) size=240 ;; *) size=120 ;; esac
dd if=/dev/zero of=/dev/null bs=$((size * 1048576)) count=1
sh -c 'i=0; while [ $i -lt 100000 ]; do i=$((i + 1)); done'`,
    );
    const to = join(folder, "most");
    Bun.spawnSync(
      [
        process.execPath,
        join(import.meta.dirname, "performance.ts"),
        uses,
        "--to",
        to,
        "small-pdf",
      ],
      { stdout: "ignore", stderr: "ignore" },
    );
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- performance.ts wrote it
    const { scenarios } = JSON.parse(readFileSync(join(to, "performance.json"), "utf8")) as {
      scenarios: Array<{ memory: number; processor: number; programs: Record<string, number> }>;
    };
    const [{ memory, processor, programs } = { memory: 0, processor: 0, programs: {} }] = scenarios;
    expect(memory).toBeGreaterThanOrEqual(230);
    expect(memory).toBeLessThan(300);
    expect(processor).toBeGreaterThan(0.05);
    // What they have at one moment, so no more than all together.
    const all = Object.values(programs);
    expect(all.reduce((one, other) => one + other, 0)).toBeLessThanOrEqual(memory + all.length);
  },
);
