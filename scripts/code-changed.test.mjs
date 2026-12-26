import { afterAll, beforeAll, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

const folder = mkdtempSync(join(tmpdir(), "changes-"));
const write = (name) => {
  mkdirSync(dirname(join(folder, name)), { recursive: true });
  writeFileSync(join(folder, name), `${Math.random()}\n`);
};
function git(...args) {
  const who = ["-c", "user.name=Test", "-c", "user.email=test@example.com"];
  const settings = [...who, "-c", "core.hooksPath=/dev/null", "-c", "commit.gpgSign=false"];
  expect(Bun.spawnSync(["git", "-C", folder, ...settings, ...args]).success).toBe(true);
}
const commit = () => {
  git("add", "--all");
  git("commit", "--quiet", "--allow-empty", "-m", "Change");
};

beforeAll(() => {
  git("init", "--quiet");
  for (const name of ["docs/a.md", "crates/a.rs", "README.md"]) write(name);
  commit();
  git("tag", "base");
});

afterAll(() => rmSync(folder, { recursive: true }));

// Only CI uses these, on Linux.
const onUnix = test.skipIf(process.platform === "win32");

onUnix.each([
  ["documentation", () => ["docs/a.md", "docs/specs/é b.md", "CHANGELOG.md"].forEach(write), false],
  ["deleted documentation", () => rmSync(join(folder, "docs/a.md")), false],
  ["documentation and code", () => ["docs/a.md", "crates/a.rs"].forEach(write), true],
  [
    "the look of the website, and its docs of a release",
    () =>
      ["website/src/a.css", "website/package-lock.json", "website/versioned_docs/a.md"].forEach(
        write,
      ),
    false,
  ],
  ["the website's docs", () => write("website/docs/a.md"), true],
  ["the website's tests", () => write("website/tests/a.js"), true],
  ["the main README", () => write("README.md"), false],
  ["an unknown file", () => write("docs/a.svg"), true],
  ["documentation elsewhere", () => write("crates/docs/a.md"), true],
  [
    "code renamed to documentation",
    () => renameSync(join(folder, "crates/a.rs"), join(folder, "docs/b.md")),
    true,
  ],
  ["nothing", () => {}, true],
])("%s", (_, change, code) => {
  git("reset", "--quiet", "--hard", "base");
  change();
  commit();
  const compare = (commit, target) =>
    Bun.spawnSync(["sh", join(import.meta.dirname, "code-changed.sh"), commit], {
      cwd: folder,
      env: { ...process.env, GITHUB_BASE_REF: target },
    });
  expect(compare("base", "trunk").stdout.toString()).toBe(`code=${code}\n`);
  expect(compare("base", "another-branch").stdout.toString()).toBe("code=true\n");
  expect(compare("missing", "trunk").success).toBe(false);
});

const workflow = readFileSync(join(import.meta.dirname, "../.github/workflows/ci.yml"), "utf8");
const { required } = Bun.YAML.parse(workflow).jobs;

onUnix.each([
  ["everything passed", {}, true],
  ["only documentation", { code: "false", tests: "skipped", mutation: "skipped" }, true],
  ["tests skipped for code", { tests: "skipped" }, false],
  ["tests skipped for no known reason", { code: "", tests: "skipped" }, false],
  ["gates skipped", { code: "false", gates: "skipped" }, false],
  ["tests failed", { tests: "failure" }, false],
  ["tests cancelled", { code: "false", tests: "cancelled" }, false],
  ["the first job failed", { changes: "failure", tests: "skipped", mutation: "skipped" }, false],
  ["it failed late", { changes: "failure", code: "false", tests: "skipped" }, false],
])("Required, when %s", (_, { code = "true", ...results }, passes) => {
  const needs = Object.fromEntries(
    required.needs.map((job) => [job, { result: results[job] ?? "success", outputs: {} }]),
  );
  needs.changes.outputs = { code };
  const env = { ...process.env, NEEDS: JSON.stringify(needs) };
  expect(Bun.spawnSync(["bash", "-e", "-c", required.steps[0].run], { env }).success).toBe(passes);
});
