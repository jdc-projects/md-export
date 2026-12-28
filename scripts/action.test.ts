import { afterAll, expect, test } from "bun:test";
import { createHash } from "node:crypto";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const repository = join(import.meta.dirname, "..");
const program = process.platform === "win32" ? "md-export.exe" : "md-export";
const folder = mkdtempSync(join(tmpdir(), "action-"));
afterAll(() => rmSync(folder, { recursive: true, maxRetries: 5 }));

type Matcher = {
  severity: string;
  pattern: [{ regexp: string; file: number; line: number; message: number }];
};

// The Release workflow has only packed files here, not the md-export that `mise run dist` makes. CI tries this for it.
const released = Boolean(process.env.MD_EXPORT_RELEASE_FILES);

test.skipIf(released)("GitHub finds the line of what md-export warns of", () => {
  const text = readFileSync(join(repository, "action/problems.json"), "utf8");
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- our own file
  const { problemMatcher } = JSON.parse(text) as { problemMatcher: Matcher[] };
  writeFileSync(join(folder, "a page.md"), "# Page\n\n[Nowhere](#nowhere)\n\n![](gone.png)\n");
  writeFileSync(join(folder, "warned.md"), "# Page\n\n[Nowhere](#nowhere)\n");
  const jobs = "all: { files: ['*.md'], output: out, mode: files }";
  writeFileSync(join(folder, "md-export.yaml"), `version: 1\njobs:\n  ${jobs}\n`);
  const { stderr } = Bun.spawnSync([join(repository, "target/dist", program)], { cwd: folder });
  const found = stderr
    .toString()
    .split(/\r?\n/)
    .flatMap((line) =>
      problemMatcher.flatMap(({ severity, pattern: [pattern] }) => {
        const match = new RegExp(pattern.regexp).exec(line);
        return match ? [[severity, match[pattern.file], match[pattern.line]].join(" ")] : [];
      }),
    );
  expect(found.sort()).toEqual(["error a page.md 5", "warning warned.md 3"]);
});

const windows = process.platform === "win32";

test.skipIf(windows)("jobs side by side on one runner all get md-export, once", async () => {
  const version = /^version = "(.+)"$/m.exec(readFileSync(join(repository, "Cargo.toml"), "utf8"));
  const name = `md-export-${version?.[1]}-aarch64-unknown-linux-gnu`;
  const release = join(folder, `releases/download/v${version?.[1]}`);
  mkdirSync(join(release, name), { recursive: true });
  writeFileSync(join(release, name, "md-export"), `#!/bin/sh\necho md-export ${version?.[1]}\n`, {
    mode: 0o755,
  });
  Bun.spawnSync(["tar", "-czf", `${name}.tar.gz`, name], { cwd: release });
  const archive = readFileSync(join(release, `${name}.tar.gz`));
  const sum = createHash("sha256").update(archive).digest("hex");
  writeFileSync(join(release, "SHA256SUMS"), `${sum}  ${name}.tar.gz\n`);

  const install = async (cache: string, job: string, releases: string) => {
    const paths = join(folder, job);
    const made = Bun.spawn([join(repository, "action/install.sh")], {
      cwd: folder,
      stdout: "ignore",
      stderr: "ignore",
      env: {
        PATH: process.env.PATH,
        HOME: folder,
        GITHUB_ACTION_PATH: repository,
        GITHUB_ENV: `${paths}.env`,
        GITHUB_OUTPUT: `${paths}.output`,
        GITHUB_PATH: `${paths}.path`,
        MD_EXPORT_RELEASES: releases,
        RUNNER_ARCH: "ARM64",
        RUNNER_OS: "Linux",
        RUNNER_TOOL_CACHE: cache,
      },
    });
    expect(await made.exited).toBe(0);
    return readFileSync(`${paths}.path`, "utf8").trim();
  };
  const releases = pathToFileURL(join(folder, "releases")).href;
  for (const round of ["a", "b", "c", "d", "e"]) {
    const cache = join(folder, `cache-${round}`);
    const jobs = [1, 2, 3, 4, 5, 6].map((job) => install(cache, `${round}${job}`, releases));
    const found = await Promise.all(jobs);
    expect(new Set(found).size).toBe(1);
    expect(existsSync(join(found[0] ?? "", "md-export"))).toBe(true);
    // One copy, and the file that names it.
    expect(readdirSync(join(cache, "md-export", version?.[1] ?? ""))).toHaveLength(2);
    // Nothing is there to download now.
    expect(await install(cache, `${round}7`, "https://127.0.0.1:1")).toBe(found[0] ?? "");
  }
});
