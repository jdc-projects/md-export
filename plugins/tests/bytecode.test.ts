// Looks at the plugins that MD_EXPORT_BIN comes with.
import { expect, test } from "bun:test";
import { existsSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";

const { MD_EXPORT_BIN } = process.env;
if (!MD_EXPORT_BIN) throw new Error("needs $MD_EXPORT_BIN");
const release = dirname(MD_EXPORT_BIN);
const plugins = join(release, "plugins");
const bun = join(release, `runtimes/bun${process.platform === "win32" ? ".exe" : ""}`);
const scripts = readdirSync(plugins).filter((name) => existsSync(join(plugins, name, "plugin.js")));

test("there are scripts", () => {
  expect(scripts).toContain("docx");
});

// Bun says nothing if it cannot, such as with that of another version, and is only slower.
test.each(scripts)("Bun uses the bytecode of %s", (name) => {
  const { stderr, success } = Bun.spawnSync([bun, "run", "plugin.js"], {
    cwd: join(plugins, name),
    env: { ...process.env, BUN_JSC_verboseDiskCache: "1" },
    stdin: new Blob([]),
  });
  // It also says that it misses something of its own, for any script.
  expect(stderr.toString()).toContain("[Disk Cache] Cache hit");
  expect(success).toBe(true);
});
