import { afterAll, expect, test } from "bun:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const repository = join(import.meta.dirname, "..");
const program = process.platform === "win32" ? "md-export.exe" : "md-export";
const folder = mkdtempSync(join(tmpdir(), "action-"));
afterAll(() => rmSync(folder, { recursive: true, maxRetries: 5 }));

type Matcher = {
  severity: string;
  pattern: [{ regexp: string; file: number; line: number; message: number }];
};

test("GitHub finds the line of what md-export warns of", () => {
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
