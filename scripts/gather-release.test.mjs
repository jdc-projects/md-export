import { afterEach, beforeEach, expect, test } from "bun:test";
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const archives = ["a.tar.gz", "b.zip", "schemas.tar.gz"].map((end) => `md-export-1.2.3-${end}`);
let folder;
beforeEach(() => (folder = mkdtempSync(join(tmpdir(), "gather "))));
afterEach(() => rmSync(folder, { recursive: true }));

function gather(names, ...targets) {
  for (const name of names) writeFileSync(join(folder, name), name);
  // Windows has Git's sh, as the workflow does.
  const script = join(import.meta.dirname, "gather-release.sh");
  return Bun.spawnSync(["bash", script, folder, "1.2.3", ...targets], { stderr: "pipe" });
}

test("adds the scripts, with their version, and every checksum", () => {
  expect(gather(archives, "a", "b").exitCode).toBe(0);
  const files = [...archives, "install.ps1", "install.sh"].sort();
  expect(readdirSync(folder).sort()).toEqual(["SHA256SUMS", ...files]);
  expect(readFileSync(join(folder, "install.sh"), "utf8")).toContain("MD_EXPORT_VERSION:-1.2.3}");
  expect(readFileSync(join(folder, "install.ps1"), "utf8")).not.toContain("@VERSION@");
  const sum = (name) =>
    new Bun.CryptoHasher("sha256").update(readFileSync(join(folder, name))).digest("hex");
  const lines = readFileSync(join(folder, "SHA256SUMS"), "utf8").trim().split("\n").sort();
  expect(lines).toEqual(files.map((name) => `${sum(name)}  ${name}`).sort());
});

test("includes Linux packages, if they are there", () => {
  const packages = ["md-export-1.2.3-a.deb", "md-export-1.2.3-a.rpm"];
  expect(gather([...archives, ...packages], "a", "b").exitCode).toBe(0);
  const sums = readFileSync(join(folder, "SHA256SUMS"), "utf8");
  for (const name of packages) expect(sums).toContain(`  ${name}\n`);
});

test.each([
  ["a missing archive", archives, ["a", "b", "c"]],
  ["one too many", archives, ["a"]],
  ["no schemas", archives.slice(0, 2), ["a", "b"]],
])("stops for %s", (_, names, targets) => {
  const { exitCode, stderr } = gather(names, ...targets);
  expect(exitCode).toBe(1);
  expect(stderr.toString()).toContain("Expected archives");
  expect(readdirSync(folder)).not.toContain("SHA256SUMS");
});
