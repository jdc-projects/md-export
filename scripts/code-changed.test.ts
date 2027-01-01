import { afterAll, beforeAll, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

const folder = mkdtempSync(join(tmpdir(), "changes-"));
const write = (name: string) => {
  mkdirSync(dirname(join(folder, name)), { recursive: true });
  writeFileSync(join(folder, name), `${Math.random()}\n`);
};
function git(...args: string[]) {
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
  [
    "documentation",
    () => ["docs/a.md", "docs/specs/é b.md", "CHANGELOG.md"].forEach(write),
    "documentation",
  ],
  ["deleted documentation", () => rmSync(join(folder, "docs/a.md")), "documentation"],
  ["documentation and code", () => ["docs/a.md", "crates/a.rs"].forEach(write), "code"],
  [
    "the look of the website, and its docs of a release",
    () =>
      ["website/src/a.css", "website/package-lock.json", "website/versioned_docs/a.md"].forEach(
        write,
      ),
    "documentation",
  ],
  ["the website's docs", () => write("website/docs/a.md"), "website"],
  [
    "how to install, which the install script's tests read",
    () => write("website/docs/install.md"),
    "code",
  ],
  [
    "the website's docs and code",
    () => ["website/docs/a.md", "crates/a.rs"].forEach(write),
    "code",
  ],
  [
    "code and the website's tests",
    () => ["crates/a.rs", "website/tests/a.js"].forEach(write),
    "code",
  ],
  [
    "the website's docs and other documentation",
    () => ["README.md", "website/docs/a.md", "website/src/a.css"].forEach(write),
    "website",
  ],
  [
    "documentation renamed to the website's docs",
    () => {
      mkdirSync(join(folder, "website/docs"), { recursive: true });
      renameSync(join(folder, "docs/a.md"), join(folder, "website/docs/b.md"));
    },
    "website",
  ],
  [
    "code renamed to the website's docs",
    () => {
      mkdirSync(join(folder, "website/docs"), { recursive: true });
      renameSync(join(folder, "crates/a.rs"), join(folder, "website/docs/b.md"));
    },
    "code",
  ],
  ["the website's tests", () => write("website/tests/a.js"), "website"],
  ["the website's menu", () => write("website/sidebars.ts"), "website"],
  ["how pages quote files", () => write("website/quote.mts"), "website"],
  ["the design of the bundled docs", () => write("website/design/design.yaml"), "website"],
  ["the logo, which they have", () => write("website/static/img/logo.svg"), "website"],
  ["an example", () => write("examples/a/a.md"), "website"],
  ["the main README", () => write("README.md"), "documentation"],
  ["an unknown file", () => write("docs/a.svg"), "code"],
  ["documentation elsewhere", () => write("crates/docs/a.md"), "code"],
  [
    "code renamed to documentation",
    () => renameSync(join(folder, "crates/a.rs"), join(folder, "docs/b.md")),
    "code",
  ],
  ["nothing", () => {}, "code"],
])("%s", (_, change, changed) => {
  git("reset", "--quiet", "--hard", "base");
  change();
  commit();
  const compare = (commit: string, target: string) =>
    Bun.spawnSync(["sh", join(import.meta.dirname, "code-changed.sh"), commit], {
      cwd: folder,
      env: { ...process.env, GITHUB_BASE_REF: target },
    });
  expect(compare("base", "trunk").stdout.toString()).toBe(`changed=${changed}\n`);
  expect(compare("base", "another-branch").stdout.toString()).toBe("changed=code\n");
  expect(compare("missing", "trunk").success).toBe(false);
});

const workflow = readFileSync(join(import.meta.dirname, "../.github/workflows/ci.yml"), "utf8");
type Workflow = { jobs: { required: { needs: string[]; steps: Array<{ run: string }> } } };
// oxlint-disable-next-line typescript/no-unsafe-type-assertion -- our own file
const { required } = (Bun.YAML.parse(workflow) as Workflow).jobs;
type Results = Record<string, string>;

const skipped = "skipped";
const docsOnly = { changed: "documentation", tests: skipped, mutation: skipped };
const websiteOnly = { changed: "website", tests: skipped, mutation: skipped };

onUnix.each<[string, Results, boolean]>([
  ["everything for code passed", { website: skipped }, true],
  ["only documentation", { ...docsOnly, website: skipped }, true],
  ["only the website's docs", websiteOnly, true],
  ["the website's tests were skipped for its docs", { ...websiteOnly, website: skipped }, false],
  ["the website's tests failed", { ...websiteOnly, website: "failure" }, false],
  ["the website's tests were cancelled", { ...websiteOnly, website: "cancelled" }, false],
  ["tests skipped for code", { tests: skipped, website: skipped }, false],
  ["mutation skipped for code", { mutation: skipped, website: skipped }, false],
  ["tests skipped for no known reason", { changed: "", tests: skipped }, false],
  ["gates skipped", { ...docsOnly, website: skipped, gates: skipped }, false],
  ["gates skipped for the website's docs", { ...websiteOnly, gates: skipped }, false],
  ["tests failed", { tests: "failure", website: skipped }, false],
  ["tests cancelled", { ...docsOnly, website: skipped, tests: "cancelled" }, false],
  [
    "the first job failed",
    { ...docsOnly, website: skipped, changed: "", changes: "failure" },
    false,
  ],
  ["it failed late", { ...docsOnly, website: skipped, changes: "failure" }, false],
])("Required, when %s", (_, { changed = "code", ...results }, passes) => {
  const needs = Object.fromEntries(
    required.needs.map((job) => [
      job,
      { result: results[job] ?? "success", outputs: job === "changes" ? { changed } : {} },
    ]),
  );
  const env = { ...process.env, NEEDS: JSON.stringify(needs) };
  expect(Bun.spawnSync(["bash", "-e", "-c", required.steps[0]?.run ?? ""], { env }).success).toBe(
    passes,
  );
});
