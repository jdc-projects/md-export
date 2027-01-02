import { expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

// A change to these cannot break a release.
const others = [
  "check-diagrams.ts",
  "check-published.ts",
  "code-changed.sh",
  "mutation",
  "profile-read.ts",
  "profile.ts",
];
const repository = join(import.meta.dirname, "..");

test("the Release workflow starts for each script that a release may run, and only names files that exist", () => {
  const file = readFileSync(join(repository, ".github/workflows/release.yml"), "utf8");
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- our own file
  const { on } = Bun.YAML.parse(file) as { on: { pull_request: { paths: string[] } } };
  const { paths } = on.pull_request;
  const isThere = (path: string) =>
    !new Bun.Glob(path).scanSync({ cwd: repository, dot: true }).next().done;
  expect(paths.filter((path) => !isThere(path))).toEqual([]);

  const tasks = readFileSync(join(repository, "mise.toml"), "utf8");
  const named = `${file}${tasks}`.match(/scripts\/[\w-]+\.\w+/g) ?? [];
  expect(named).toContain("scripts/assemble.ts");
  expect(named.filter((script) => !isThere(script))).toEqual([]);

  const starts = (script: string) =>
    paths.some((path) => new Bun.Glob(path).match(`scripts/${script}`));
  const scripts = readdirSync(join(repository, "scripts")).filter(
    (script) => !script.endsWith(".test.ts"),
  );
  expect(scripts.filter((script) => !starts(script)).sort()).toEqual(others);
});
