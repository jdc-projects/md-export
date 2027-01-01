// Changes the plugins in TypeScript, to see what no test notices: all of them, those named, one part of all such as `3/12`, or with
// `--since <commit>` only the lines that are different from there.
import { join } from "node:path";
import { $, Glob } from "bun";
import { changedLines } from "./changed.ts";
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

const chosen = async () => {
  if (first === "--since") {
    const diff = await $`git diff --unified=0 --no-color --no-ext-diff ${second}...HEAD -- plugins`
      .cwd(root)
      .text();
    return changedLines(diff, new Set(files()));
  }
  const part = /^(\d+)\/(\d+)$/.exec(first);
  if (!part) return first ? process.argv.slice(2) : files();
  // By size, so that no part has all of the large ones.
  const sizes = files().map((file) => ({ file, size: Bun.file(join(root, file)).size }));
  const sorted = sizes.toSorted((a, b) => b.size - a.size);
  return sorted.filter((_, at) => at % Number(part[2]) === Number(part[1])).map(({ file }) => file);
};

const mutate = await chosen();
if (!mutate.length) {
  console.log("no code of a plugin to change");
  process.exit(0);
}
const built =
  await $`cargo test --locked --package md-export-tests --test cases --no-run --message-format=json`
    .cwd(root)
    .quiet();
const found = /"executable":"([^"]+)"/.exec(built.stdout.toString());
if (!found?.[1]) throw new Error("the tests were not built");
const { exitCode } =
  await $`npx --no-install stryker run scripts/mutation/stryker.config.ts --mutate ${mutate.join(",")}`
    .cwd(root)
    .env({ ...process.env, MUTATION_CASES: found[1] })
    .nothrow();
process.exit(exitCode);
