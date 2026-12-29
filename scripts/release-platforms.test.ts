import { afterAll, beforeAll, expect, test } from "bun:test";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const repository = join(import.meta.dirname, "..");
const folder = mkdtempSync(join(tmpdir(), "platforms-"));
type Platform = { target: string; install_in?: string };
const git = (...args: string[]) =>
  expect(Bun.spawnSync(["git", "-C", folder, ...args], { stderr: "pipe" }).success).toBe(true);
const setVersion = (version: string) =>
  writeFileSync(join(folder, "Cargo.toml"), `version = "${version}"\n`);

beforeAll(() => {
  mkdirSync(join(folder, ".github"));
  cpSync(
    join(repository, ".github/release-platforms.yml"),
    join(folder, ".github/release-platforms.yml"),
  );
  setVersion("1.0.0");
  git("init", "--quiet");
  git("add", ".");
  const who = ["-c", "user.name=Test", "-c", "user.email=test@example.com"];
  git(...who, "-c", "core.hooksPath=/dev/null", "commit", "--quiet", "--no-gpg-sign", "-m", "Base");
});

afterAll(() => rmSync(folder, { recursive: true }));

// Only the Release workflow uses it, on Linux, whose runners have yq.
test
  .skipIf(process.platform === "win32" || !Bun.which("yq"))
  .each<[string, { version: string; env: Record<string, string> }, boolean]>([
    ["a merge into trunk", { version: "1.0.0", env: { BASE: "" } }, true],
    ["a pull request that releases", { version: "1.1.0-rc.1", env: { BASE: "HEAD" } }, true],
    ["a label", { version: "1.0.0", env: { BASE: "HEAD", LABELLED: "true" } }, true],
    [
      "any other pull request",
      { version: "1.0.0", env: { BASE: "HEAD", LABELLED: "false" } },
      false,
    ],
  ])("%s", (_, { version, env }, all) => {
  setVersion(version);
  const script = join(import.meta.dirname, "release-platforms.sh");
  const ran = Bun.spawnSync(["sh", script], { cwd: folder, env: { ...process.env, ...env } });
  const lines = ran.stdout.toString().trim().split("\n");
  const {
    build = "",
    images = "",
    release,
  } = Object.fromEntries(
    lines.map((line) => [line.slice(0, line.indexOf("=")), line.slice(line.indexOf("=") + 1)]),
  );
  const builds: Platform[] = JSON.parse(build);
  const linux = "x86_64-unknown-linux-gnu";
  expect(builds.map(({ target }) => target)).toEqual(
    all ? expect.arrayContaining([linux]) : [linux],
  );
  expect(builds).toHaveLength(all ? 5 : 1);
  // Containers are only for Linux.
  expect(JSON.parse(images)).toEqual(builds.filter(({ target }) => target.includes("linux")));
  expect(release).toBe(all ? "release" : "release-of-few");
});

test("every platform is installed on", () => {
  const file = readFileSync(join(repository, ".github/release-platforms.yml"), "utf8");
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- our own file
  for (const { target, install_in: images } of Bun.YAML.parse(file) as Platform[])
    if (target.includes("linux") && !target.startsWith("x86_64")) expect(images).toBeTruthy();
});
