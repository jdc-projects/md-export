import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const repository = join(import.meta.dirname, "..");

test("the Release workflow starts for each script that it runs, and only names files that exist", () => {
  const file = readFileSync(join(repository, ".github/workflows/release.yml"), "utf8");
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- our own file
  const { on } = Bun.YAML.parse(file) as { on: { pull_request: { paths: string[] } } };
  const { paths } = on.pull_request;
  const isThere = (path: string) =>
    !new Bun.Glob(path).scanSync({ cwd: repository, dot: true }).next().done;
  expect(paths.filter((path) => !isThere(path))).toEqual([]);

  const scripts = file.match(/scripts\/[\w-]+\.\w+/g) ?? [];
  expect(scripts).toContain("scripts/assemble.ts");
  const starts = (script: string) => paths.some((path) => new Bun.Glob(path).match(script));
  expect(scripts.filter((script) => !isThere(script) || !starts(script))).toEqual([]);
});
