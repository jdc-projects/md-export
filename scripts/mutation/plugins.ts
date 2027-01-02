// Changes the plugins in TypeScript, to see what no test notices: all of them, those named, one part of all such as `3/12`, or with
// `--since <commit>` only the lines that are different from there.
import { join } from "node:path";
import { $, Glob } from "bun";
import { changedLines } from "./changed.ts";
import { isOnlyForWord, ONLY_WORD } from "./parts.ts";
import config from "./stryker.config.ts";

const root = join(import.meta.dirname, "../..");
const [first = "", second = ""] = process.argv.slice(2);

const files = () => {
  const all = [...new Glob("plugins/**/*.ts").scanSync(root)];
  const skipped = config.mutate
    .filter((pattern) => pattern.startsWith("!"))
    .map((pattern) => new Glob(pattern.slice(1)));
  return all.filter((file) => !skipped.some((pattern) => pattern.match(file))).toSorted();
};

const part = /^\d+\/\d+$/.test(first) ? first : "";

const chosen = async () => {
  if (first === "--since") {
    const diff = await $`git diff --unified=0 --no-color --no-ext-diff ${second}...HEAD -- plugins`
      .cwd(root)
      .text();
    return changedLines(diff, new Set(files()));
  }
  return first && !part ? process.argv.slice(2) : files();
};

const mutate = await chosen();
if (!mutate.length) {
  console.log("no code of a plugin to change");
  process.exit(0);
}
// Not those that need a container, a terminal or much time.
const suites = ["cases", "designs", "job_outputs", "layout", "pictures", "plugins_install", "qr"];
const built =
  await $`cargo test --locked --package md-export-tests ${suites.flatMap((name) => ["--test", name])} --no-run --message-format=json`
    .cwd(root)
    .quiet();
const programs = built.stdout
  .toString()
  .split("\n")
  .flatMap((line) => {
    const { name, path } =
      /"name":"(?<name>\w+)".*"executable":"(?<path>[^"]+)"/.exec(line)?.groups ?? {};
    return name && path ? [[name, path]] : [];
  });
if (programs.length !== suites.length) throw new Error("the tests were not built");
const { exitCode } =
  await $`npx --no-install stryker run scripts/mutation/stryker.config.ts --mutate ${mutate.join(",")}`
    .cwd(root)
    .env({
      ...process.env,
      MUTATION_TESTS: JSON.stringify(Object.fromEntries(programs)),
      MUTATION_PART: part,
      ...(mutate.every(isOnlyForWord) && ONLY_WORD),
    })
    .nothrow();
process.exit(exitCode);
