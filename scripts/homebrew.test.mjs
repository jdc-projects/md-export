import { expect, test } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const targets = ["aarch64-apple-darwin", "aarch64-unknown-linux-gnu", "x86_64-unknown-linux-gnu"];

function formula(lines) {
  const folder = mkdtempSync(join(tmpdir(), "md-export formula "));
  const sums = join(folder, "SHA256SUMS");
  writeFileSync(sums, lines.join("\n") + "\n");
  const script = join(import.meta.dirname, "homebrew.mjs");
  const { success, stdout, stderr } = Bun.spawnSync([process.execPath, script, "1.2.3", sums]);
  rmSync(folder, { recursive: true });
  return { success, out: stdout.toString(), err: stderr.toString() };
}

const lines = targets.map((target, index) => `${index}${index}  md-export-1.2.3-${target}.tar.gz`);

test("each archive has its own checksum", () => {
  const { out } = formula([...lines, "99  md-export-1.2.3-x86_64-pc-windows-msvc.zip"]);
  const found = [...out.matchAll(/url "(.*)"\n *sha256 "(.*)"/g)].map(([, url, sum]) => [url, sum]);
  const address =
    "https://github.com/jdc-projects/md-export/releases/download/v1.2.3/md-export-1.2.3";
  expect(found).toEqual(
    targets.map((target, index) => [`${address}-${target}.tar.gz`, `${index}${index}`]),
  );
});

test("a missing archive is an error", () => {
  const { success, err } = formula(lines.slice(1));
  expect(success).toBe(false);
  expect(err).toContain("no md-export-1.2.3-aarch64-apple-darwin.tar.gz");
});
