// Has StrykerJS run the cases, and the plugins' own tests, each in a process of its own.
// oxlint-disable-next-line eslint/no-restricted-imports -- Node runs this, as StrykerJS needs it
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { declareClassPlugin, PluginKind } from "@stryker-mutator/api/plugin";
import {
  DryRunStatus,
  type DryRunResult,
  type MutantRunOptions,
  type MutantRunResult,
  MutantRunStatus,
  type TestResult,
  type TestRunner,
  TestStatus,
} from "@stryker-mutator/api/test-runner";
import { Gaps } from "./gaps.ts";
import { isInPart, isOnlyForWord, ONLY_WORD } from "./parts.ts";

const root = join(import.meta.dirname, "../..");
/** The programs with the tests, by name. A test is called by that and its own name, such as `cases run::corpus/text`. */
// oxlint-disable-next-line typescript/no-unsafe-type-assertion -- plugins.ts made it
const programs = JSON.parse(process.env["MUTATION_TESTS"] ?? "{}") as Record<string, string>;
/** How long each test took, for the other processes that run this. */
const times = join(root, "target/mutation/times.json");
const exe = process.platform === "win32" ? ".exe" : "";
const OWN = "the plugins' own tests";
/** A change can make a test go on for ever. Each has this long, or this many times as long as without a change. */
const AT_LEAST = 20_000;
const TIMES = 5;

const start = (test: string, limit: number, env: NodeJS.ProcessEnv = {}) =>
  new Promise<{ code: number | null; output: string; isLate: boolean }>((done) => {
    const built = join(process.cwd(), "built");
    const isOwn = test === OWN;
    const [program = "", name = "--list"] = test.split(" ");
    const args = name === "--list" ? [name] : [name, "--exact"];
    const child = spawn(
      isOwn ? "bun" : (programs[program] ?? ""),
      isOwn ? ["test", "plugins"] : args,
      {
        cwd: isOwn ? process.cwd() : join(root, "crates/md-export-tests"),
        detached: true, // so that all that it starts can be stopped with it
        env: {
          ...process.env,
          MD_EXPORT_BIN: join(built, `md-export${exe}`),
          // They start Bun without our settings file.
          ...(isOwn && { BUN_OPTIONS: `--preload=${join(import.meta.dirname, "cover.ts")}` }),
          ...env,
        },
      },
    );
    let output = "";
    let isLate = false;
    const add = (text: Buffer) => (output += text.toString());
    child.stdout.on("data", add);
    child.stderr.on("data", add);
    const timer = setTimeout(() => {
      isLate = true;
      if (child.pid) process.kill(-child.pid, "SIGKILL");
    }, limit);
    child.on("close", (code) => {
      clearTimeout(timer);
      done({ code, output, isLate });
    });
  });

class Cases implements TestRunner {
  #times: Record<string, number> | undefined;

  capabilities() {
    return { reloadEnvironment: true };
  }

  /** Runs each test alone, to learn which changes it reaches. */
  async dryRun(): Promise<DryRunResult> {
    const names = [OWN];
    for (const program of Object.keys(programs)) {
      const { output } = await start(program, 60_000);
      for (const [, name = ""] of output.matchAll(/^(.*): test$/gm))
        if (!name.startsWith("random::")) names.push(`${program} ${name}`);
    }
    const tests: TestResult[] = [];
    const perTest: Record<string, Record<string, number>> = {};
    const work = async () => {
      for (let name = names.shift(); name; name = names.shift()) {
        const folder = mkdtempSync(join(tmpdir(), "cover-"));
        const from = performance.now();
        const env = { MUTATION_COVERAGE: folder };
        const { code, output: log } = await start(name, 300_000, env);
        const timeSpentMs = performance.now() - from;
        const reached = readdirSync(folder).flatMap((file) =>
          readFileSync(join(folder, file), "utf8").trim().split("\n"),
        );
        rmSync(folder, { recursive: true });
        if (!reached.length) continue;
        const test = { id: name, name, timeSpentMs };
        tests.push(
          code === 0
            ? { ...test, status: TestStatus.Success }
            : { ...test, status: TestStatus.Failed, failureMessage: log.slice(-2000) },
        );
        // What nothing reaches is not tried, so this leaves out the other parts.
        const ours = reached.filter((id) => isInPart(id, process.env["MUTATION_PART"] ?? ""));
        perTest[name] = Object.fromEntries(ours.map((id) => [id, 1]));
      }
    };
    await Promise.all(Array.from({ length: availableParallelism() }, work));
    mkdirSync(dirname(times), { recursive: true });
    writeFileSync(
      times,
      JSON.stringify(Object.fromEntries(tests.map((t) => [t.id, t.timeSpentMs]))),
    );
    return {
      status: DryRunStatus.Complete,
      tests,
      mutantCoverage: { static: {}, perTest },
    };
  }

  /** Runs the quickest first, as most changes make any test fail. The plugins' own look at the most in the least time. */
  async mutantRun({
    activeMutant,
    testFilter = [],
    timeout,
  }: MutantRunOptions): Promise<MutantRunResult> {
    // Another process has written them.
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- this file did
    this.#times ??= JSON.parse(readFileSync(times, "utf8")) as Record<string, number>;
    const cost = (name: string) => (name === OWN ? 0 : (this.#times?.[name] ?? 0));
    const names = testFilter.toSorted((a, b) => cost(a) - cost(b));
    for (const [at, name] of names.entries()) {
      const env = {
        __STRYKER_ACTIVE_MUTANT__: activeMutant.id,
        ...(isOnlyForWord(activeMutant.fileName) && ONLY_WORD),
      };
      const limit = Math.min(timeout, Math.max(AT_LEAST, TIMES * (this.#times[name] ?? 0)));
      const { code, output, isLate } = await start(name, limit, env);
      if (isLate) return { status: MutantRunStatus.Timeout };
      if (code !== 0)
        return {
          status: MutantRunStatus.Killed,
          killedBy: [name],
          failureMessage: output.slice(-1500),
          nrOfTests: at + 1,
        };
    }
    return { status: MutantRunStatus.Survived, nrOfTests: names.length };
  }
}

export const strykerPlugins = [
  declareClassPlugin(PluginKind.TestRunner, "md-export", Cases),
  declareClassPlugin(PluginKind.Reporter, "gaps", Gaps),
];
