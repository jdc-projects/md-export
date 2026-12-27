import { expect, test } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const changelog = `# Changelog

## [Unreleased]

### Added

- Soon.

## [1.10.0] - 2026-02-01

### Fixed

<!-- Nothing yet -->

## [1.1.0] - 2026-01-01

Read [this](https://example.com) and [that][g].

~~~md
## Not a heading
~~~

[g]: https://example.com/g

### Added

- One.

[1.1.0]: https://example.com/1.1.0
`;

function notes(version: string) {
  const folder = mkdtempSync(join(tmpdir(), "notes-"));
  try {
    const file = join(folder, "CHANGELOG.md");
    writeFileSync(file, changelog);
    const script = join(import.meta.dirname, "release-notes.ts");
    const { exitCode, stdout, stderr } = Bun.spawnSync([process.execPath, script, version, file]);
    return { exitCode, stdout: stdout.toString(), stderr: stderr.toString() };
  } finally {
    rmSync(folder, { recursive: true });
  }
}

test("a release has its own part, without the addresses after it", () => {
  const [, stdout = ""] = /- 2026-01-01\n\n([^]*- One\.\n)/.exec(changelog) ?? [];
  expect(notes("1.1.0")).toEqual({ exitCode: 0, stdout, stderr: "" });
});

test("a pre-release has what is unreleased", () => {
  expect(notes("1.2.0-rc.1").stdout).toBe("### Added\n\n- Soon.\n");
});

test.each(["1.10.0", "1.1", "2.0.0"])("%s, with an empty part or none, fails", (version) => {
  const { exitCode, stdout, stderr } = notes(version);
  expect({ exitCode, stdout }).toEqual({ exitCode: 1, stdout: "" });
  expect(stderr).toContain(`"${version}"`);
});
