import { afterEach, beforeEach, expect, test } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

let folder = "";
const work = () => join(folder, "work");

function git(...args: string[]) {
  const settings = [
    "-c",
    "user.name=a",
    "-c",
    "user.email=a@example.com",
    "-c",
    "commit.gpgsign=false",
  ];
  const { exitCode, stdout, stderr } = Bun.spawnSync(["git", ...settings, ...args], {
    cwd: folder,
  });
  if (exitCode !== 0) throw new Error(stderr.toString());
  return stdout.toString().trim();
}

function commit(version: string) {
  writeFileSync(
    join(work(), "Cargo.toml"),
    version && `[workspace.package]\nversion = "${version}"\n`,
  );
  git("-C", "work", "add", ".");
  git("-C", "work", "commit", "--quiet", "--allow-empty", "--message", "One");
}

beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), "new-version-"));
  git("init", "--quiet", "--bare", "origin");
  git("init", "--quiet", "work");
  git("-C", "work", "remote", "add", "origin", join(folder, "origin"));
});

afterEach(() => rmSync(folder, { recursive: true }));

/** What it says of a merge, from the version before to the one now, with these tags on the first. */
function merge(before: string, now: string, tags: string[]) {
  commit(before);
  for (const tag of tags) git("-C", "work", "push", "--quiet", "origin", `HEAD:refs/tags/${tag}`);
  commit(now);
  const script = join(import.meta.dirname, "new-version.sh");
  const { exitCode, stdout } = Bun.spawnSync(["sh", script], { cwd: work() });
  return { exitCode, said: stdout.toString().trim() };
}

const unix = test.skipIf(process.platform === "win32");

unix.each([
  ["a new version", "1.9.0", "1.10.0", ["v1.9.0"], "new=true"],
  ["a pre-release", "1.9.0", "2.0.0-rc.1", ["v1.9.0"], "new=true"],
  ["a release after its pre-release", "2.0.0-rc.1", "2.0.0", ["v2.0.0-rc.1"], "new=true"],
  ["the first", "0.1.0", "1.0.0", [], "new=true"],
  ["the same version", "2.0.0", "2.0.0", ["v2.0.0"], "new=false"],
  ["the same version, which failed to be released", "2.0.0", "2.0.0", ["v1.0.0"], "new=false"],
  ["back to one that is out", "2.0.0", "1.0.0", ["v1.0.0", "v2.0.0"], "new=false"],
])("releases only a merge with a new version: %s", (_, before, now, tags, said) => {
  expect(merge(before, now, tags)).toEqual({ exitCode: 0, said });
});

unix("refuses a version that is lower than one that is out, or none", () => {
  expect(merge("1.10.0", "1.9.0", ["v1.10.0"])).toEqual({ exitCode: 1, said: "" });
  expect(merge("1.10.0", "", [])).toEqual({ exitCode: 1, said: "" });
});
