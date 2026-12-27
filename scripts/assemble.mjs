// Lays out what Cargo built as a release:
// bun scripts/assemble.mjs <Cargo's output> <folder to replace> [folder of licences] [Bun, by default the one running this]
import { cpSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const [built, to, licences, bun = process.execPath] = process.argv.slice(2);
if (!to) throw new Error("needs the folder of Cargo's output, and the one to replace");

const root = join(import.meta.dirname, "..");
const exe = process.platform === "win32" ? ".exe" : "";
const library = {
  win32: "md_export_mermaid_text.dll",
  darwin: "libmd_export_mermaid_text.dylib",
  linux: "libmd_export_mermaid_text.so",
}[process.platform];

const files = {
  [`md-export${exe}`]: join(built, `md-export${exe}`),
  [`runtimes/bun${exe}`]: bun,
  [`plugins/html/md-export-html${exe}`]: join(built, `md-export-html${exe}`),
  [`plugins/shared/md-export-typst${exe}`]: join(built, `md-export-typst${exe}`),
  "plugins/shared/text.node": join(built, library),
  "plugins/mermaid/mermaid.min.js": join(root, "node_modules/mermaid/dist/mermaid.min.js"),
  "plugins/charts/vega.min.js": join(root, "node_modules/vega/build/vega.min.js"),
  "plugins/charts/vega-lite.min.js": join(root, "node_modules/vega-lite/build/vega-lite.min.js"),
};
for (const name of [
  // What the maths plugin uses of MathJax. The folders hold what it loads when a formula needs it.
  ...[
    "package.json",
    "node-main.mjs",
    "node-main.js",
    "node-main-setup.cjs",
    "require.mjs",
    "core.js",
  ].map((name) => `mathjax/${name}`),
  ...["adaptors/liteDOM.js", "input/tex.js", "input/tex", "output/svg.js"].map(
    (name) => `mathjax/${name}`,
  ),
  ...["package.json", "svg.js", "svg"].map((name) => `@mathjax/mathjax-newcm-font/${name}`),
  ...["package.json", "svg.js"].map((name) => `@mathjax/mathjax-mhchem-font-extension/${name}`),
])
  files[`plugins/maths/node_modules/${name}`] = join(root, "node_modules", name);
for (const name of ["vega-interpreter", "vega-util"])
  for (const part of ["package.json", "build"])
    files[`plugins/charts/node_modules/${name}/${part}`] = join(root, "node_modules", name, part);
for (const name of ["package.json", "dist"])
  files[`plugins/shared/node_modules/yaml/${name}`] = join(root, "node_modules/yaml", name);
for (const name of [
  "LICENSE-APACHE",
  "LICENSE-MIT",
  "plugins/defaults.yaml",
  "plugins/callouts/md-export-plugin.yaml",
  "plugins/callouts/plugin.ts",
  "plugins/callouts/sample.md",
  "plugins/charts/clock.ts",
  "plugins/charts/md-export-plugin.yaml",
  "plugins/charts/plugin.ts",
  "plugins/charts/sample.md",
  "plugins/charts/vega.ts",
  "plugins/html/md-export-plugin.yaml",
  "plugins/html/sample.md",
  "plugins/includes/md-export-plugin.yaml",
  "plugins/includes/plugin.ts",
  "plugins/includes/sample.md",
  "plugins/maths/md-export-plugin.yaml",
  "plugins/maths/plugin.ts",
  "plugins/maths/sample.md",
  "plugins/maths/svg.ts",
  "plugins/pdf/md-export-plugin.yaml",
  "plugins/pdf/sample.md",
  "plugins/png/md-export-plugin.yaml",
  "plugins/png/sample.md",
  "plugins/mermaid/md-export-plugin.yaml",
  "plugins/mermaid/sample.md",
  "plugins/mermaid/plugin.ts",
  "plugins/mermaid/host.ts",
  "plugins/shared/messages.ts",
  "plugins/shared/settings.ts",
  "plugins/shared/text.ts",
  "plugins/shared/utc.ts",
  "plugins/tables/md-export-plugin.yaml",
  "plugins/tables/plugin.ts",
  "plugins/tables/sample.csv",
  "plugins/tables/sample.md",
])
  files[name] = join(root, name);

rmSync(to, { recursive: true, force: true });
for (const [name, from] of Object.entries(files)) {
  mkdirSync(dirname(join(to, name)), { recursive: true });
  cpSync(from, join(to, name), {
    dereference: true,
    recursive: true,
    filter: (path) => !/\.(map|d\.ts)$/.test(path), // only for those who change the code
  });
}
writeFileSync(join(to, "runtimes/bunfig.toml"), "");
if (licences) cpSync(licences, join(to, "licences"), { recursive: true });
