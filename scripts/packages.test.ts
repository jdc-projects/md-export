import { expect, test } from "bun:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const archives = [
  "aarch64-apple-darwin.tar.gz",
  "aarch64-unknown-linux-gnu.tar.gz",
  "x86_64-unknown-linux-gnu.tar.gz",
  "x86_64-pc-windows-msvc.zip",
  "aarch64-pc-windows-msvc.zip",
].map((ending, index) => ({ name: `md-export-1.2.3-${ending}`, sum: `${index}${index}` }));
const address = "https://github.com/jdc-projects/md-export/releases/download/v1.2.3";

function run(script: string, assets: typeof archives) {
  const folder = mkdtempSync(join(tmpdir(), "md-export package "));
  const sums = join(folder, "SHA256SUMS");
  writeFileSync(sums, assets.map(({ name, sum }) => `${sum}  ${name}\n`).join(""));
  const command = [process.execPath, join(import.meta.dirname, script), "1.2.3", sums];
  const { success, stdout, stderr } = Bun.spawnSync(command);
  rmSync(folder, { recursive: true });
  return { success, out: stdout.toString(), err: stderr.toString() };
}

test("the Homebrew formula has each archive with its own checksum", () => {
  const { out } = run("homebrew.ts", archives);
  const found = [...out.matchAll(/url "(.*)"\n *sha256 "(.*)"/g)].map(([, url, sum]) => [url, sum]);
  expect(found).toEqual(archives.slice(0, 3).map(({ name, sum }) => [`${address}/${name}`, sum]));
});

test("the Scoop manifest has each archive with its own checksum and folder", () => {
  const { version, architecture } = JSON.parse(run("scoop.ts", archives).out);
  expect(version).toBe("1.2.3");
  const [intel, arm] = archives.slice(3).map(({ name, sum }) => ({
    url: `${address}/${name}`,
    hash: sum,
    extract_dir: name.replace(".zip", ""),
  }));
  expect(architecture).toEqual({ "64bit": intel, arm64: arm });
});

test.each([
  ["homebrew.ts", 0],
  ["scoop.ts", 3],
])("%s refuses a release without one of its archives", (script, missing) => {
  const { success, err } = run(script, archives.toSpliced(missing, 1));
  expect(success).toBe(false);
  expect(err).toContain(`no ${archives[missing]?.name}`);
});

test("apt and dnf users are given the same key", () => {
  const read = (name: string) =>
    readFileSync(join(import.meta.dirname, "../website/static/linux", name), "utf8");
  const [, key = ""] = read("md-export.sources").split("Signed-By:\n");
  const plain = key.replace(/^ /gm, "").replace(/^[.]$/gm, "");
  expect(plain).toBe(read("md-export.asc"));
});
