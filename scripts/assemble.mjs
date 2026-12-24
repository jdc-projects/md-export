// Lays out md-export as a release would be: assemble.mjs <built files> <where to> [<Bun>]
import { cpSync, chmodSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { join } from "node:path";

const [built, to, given] = process.argv.slice(2);
const bun = given ?? execFileSync("mise", ["which", "bun"], { encoding: "utf8" }).trim();
const exe = process.platform === "win32" ? ".exe" : "";
const addOn =
  {
    win32: "md_export_mermaid_text.dll",
    darwin: "libmd_export_mermaid_text.dylib",
  }[process.platform] ?? "libmd_export_mermaid_text.so";
const root = join(import.meta.dirname, "..");
const copy = (from, name) => cpSync(from, join(to, name), { dereference: true });

rmSync(to, { recursive: true, force: true });
for (const folder of ["runtimes", "plugins/pdf", "plugins/mermaid"])
  mkdirSync(join(to, folder), { recursive: true });
copy(join(built, `md-export${exe}`), `md-export${exe}`);
copy(bun, `runtimes/bun${exe}`);
chmodSync(join(to, `runtimes/bun${exe}`), 0o755);
writeFileSync(join(to, "runtimes/bunfig.toml"), "");
copy(join(root, "plugins/defaults.yaml"), "plugins/defaults.yaml");
copy(join(root, "plugins/pdf/md-export-plugin.yaml"), "plugins/pdf/md-export-plugin.yaml");
copy(join(built, `md-export-pdf${exe}`), `plugins/pdf/md-export-pdf${exe}`);
for (const name of ["md-export-plugin.yaml", "plugin.js", "host.js", "utc.js"])
  copy(join(root, "plugins/mermaid", name), `plugins/mermaid/${name}`);
copy(join(root, "node_modules/mermaid/dist/mermaid.min.js"), "plugins/mermaid/mermaid.min.js");
copy(join(built, addOn), "plugins/mermaid/text.node");
