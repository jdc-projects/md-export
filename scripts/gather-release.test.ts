import { afterEach, beforeEach, expect, setDefaultTimeout, test } from "bun:test";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";

setDefaultTimeout(60_000); // they start many programs, which is slow on Windows

const archives = ["a.tar.gz", "b.zip", "schemas.tar.gz"].map((end) => `md-export-1.2.3-${end}`);
let folder: string;
beforeEach(() => (folder = mkdtempSync(join(tmpdir(), "gather "))));
afterEach(() => rmSync(folder, { recursive: true }));

/** Writes an archive that holds these docs. */
function pack(name: string, docs: string | null = "The docs") {
  const work = mkdtempSync(join(tmpdir(), "pack "));
  const inside = basename(name).replace(/\.(zip|tar\.gz)$/, "");
  mkdirSync(join(work, inside));
  writeFileSync(join(work, inside, docs === null ? "other.html" : "docs.html"), docs ?? "");
  const command = name.endsWith(".zip")
    ? ["python", "-m", "zipfile", "-c", "archive", inside]
    : ["tar", "-czf", "archive", inside];
  expect(Bun.spawnSync(command, { cwd: work }).success).toBe(true);
  writeFileSync(join(folder, name), readFileSync(join(work, "archive")));
  rmSync(work, { recursive: true });
}

function gather(names: string[], ...targets: string[]) {
  for (const name of names) if (!readdirSync(folder).includes(name)) pack(name);
  // Windows has Git's sh, as the workflow does.
  const script = join(import.meta.dirname, "gather-release.sh");
  return Bun.spawnSync(["bash", script, folder, "1.2.3", ...targets], { stderr: "pipe" });
}

test("adds the scripts, with their version, and every checksum", () => {
  expect(gather(archives, "a", "b").exitCode).toBe(0);
  const docs = "md-export-1.2.3-docs.html";
  const files = [...archives, docs, "install.ps1", "install.sh"].sort();
  expect(readFileSync(join(folder, docs), "utf8")).toBe("The docs");
  expect(readdirSync(folder).sort()).toEqual(["SHA256SUMS", ...files]);
  expect(readFileSync(join(folder, "install.sh"), "utf8")).toContain("MD_EXPORT_VERSION:-1.2.3}");
  expect(readFileSync(join(folder, "install.ps1"), "utf8")).not.toContain("@VERSION@");
  const sum = (name: string) =>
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
  ["others", "Other docs", "differ from those in the archives before it"],
  ["none", null, "No docs.html in md-export-1.2.3-b"],
  ["empty ones", "", "No docs.html in md-export-1.2.3-b"],
])("stops if an archive has %s", (_, docs, message) => {
  pack("md-export-1.2.3-b.zip", docs);
  const { exitCode, stderr } = gather(archives, "a", "b");
  expect(exitCode).toBe(1);
  expect(stderr.toString()).toContain(message);
  expect(readdirSync(folder)).not.toContain("SHA256SUMS");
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
