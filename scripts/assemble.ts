// Lays out what Cargo built as a release:
// bun scripts/assemble.ts <Cargo's output> <folder to replace> [folder of licences] [Bun, by default the one running this]
import { cpSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

const [built, to, licences, bun = process.execPath] = process.argv.slice(2);
if (!built || !to) throw new Error("needs the folder of Cargo's output, and the one to replace");

const root = join(import.meta.dirname, "..");
const exe = process.platform === "win32" ? ".exe" : "";
const libraries: Partial<Record<NodeJS.Platform, string>> = {
  win32: "md_export_text_addon.dll",
  darwin: "libmd_export_text_addon.dylib",
  linux: "libmd_export_text_addon.so",
};
const library = libraries[process.platform];
if (!library) throw new Error(`no add-on is built for ${process.platform}`);

const files: Record<string, string> = {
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
for (const name of ["package.json", "dist/index.mjs"])
  files[`plugins/docx/node_modules/docx/${name}`] = join(root, "node_modules/docx", name);
for (const name of ["package.json", "dist"])
  files[`plugins/shared/node_modules/yaml/${name}`] = join(root, "node_modules/yaml", name);
for (const name of ["package.json", "index.js"])
  files[`plugins/emoji/node_modules/gemoji/${name}`] = join(root, "node_modules/gemoji", name);
for (const name of ["package.json", "dist/index.mjs"])
  files[`plugins/qr/node_modules/uqr/${name}`] = join(root, "node_modules/uqr", name);
for (const name of [
  "LICENSE-APACHE",
  "LICENSE-MIT",
  "designs/bold/design.yaml",
  "designs/compact/design.yaml",
  "designs/datasheet/design.yaml",
  "designs/formal/design.yaml",
  "designs/modern/design.yaml",
  "designs/plain/design.yaml",
  "designs/swiss/design.yaml",
  "plugins/defaults.yaml",
  "plugins/callouts/md-export-plugin.yaml",
  "plugins/callouts/plugin.ts",
  "plugins/callouts/sample.md",
  "plugins/charts/md-export-plugin.yaml",
  "plugins/charts/plugin.ts",
  "plugins/charts/sample.md",
  "plugins/charts/vega.ts",
  "plugins/contents/md-export-plugin.yaml",
  "plugins/contents/plugin.ts",
  "plugins/contents/sample.md",
  "plugins/docx/archive.ts",
  "plugins/docx/blocks.ts",
  "plugins/docx/contents.ts",
  "plugins/docx/counts.ts",
  "plugins/docx/fonts.ts",
  "plugins/docx/links.ts",
  "plugins/docx/lists.ts",
  "plugins/docx/look.ts",
  "plugins/docx/md-export-plugin.yaml",
  "plugins/docx/notes.ts",
  "plugins/docx/pictures.ts",
  "plugins/docx/place.ts",
  "plugins/docx/plugin.ts",
  "plugins/docx/prepared.ts",
  "plugins/docx/sample.md",
  "plugins/docx/styles.ts",
  "plugins/docx/tables.ts",
  "plugins/docx/text.ts",
  "plugins/docx/theme.ts",
  "plugins/docx/write.ts",
  "plugins/docx/write/boxes.ts",
  "plugins/docx/write/lines.ts",
  "plugins/docx/write/lists.ts",
  "plugins/docx/write/running.ts",
  "plugins/docx/write/tables.ts",
  "plugins/docx/write/text.ts",
  "plugins/docx/xml.ts",
  "plugins/emoji/md-export-plugin.yaml",
  "plugins/emoji/plugin.ts",
  "plugins/emoji/sample.md",
  "plugins/html/md-export-plugin.yaml",
  "plugins/html/sample.md",
  "plugins/includes/md-export-plugin.yaml",
  "plugins/includes/plugin.ts",
  "plugins/includes/sample.md",
  "plugins/maths/md-export-plugin.yaml",
  "plugins/maths/plugin.ts",
  "plugins/maths/sample.md",
  "plugins/maths/svg.ts",
  "plugins/numbering/md-export-plugin.yaml",
  "plugins/numbering/plugin.ts",
  "plugins/numbering/sample.md",
  "plugins/pdf/md-export-plugin.yaml",
  "plugins/pdf/sample.md",
  "plugins/png/md-export-plugin.yaml",
  "plugins/png/sample.md",
  "plugins/mermaid/md-export-plugin.yaml",
  "plugins/mermaid/sample.md",
  "plugins/mermaid/plugin.ts",
  "plugins/mermaid/host.ts",
  "plugins/qr/md-export-plugin.yaml",
  "plugins/qr/plugin.ts",
  "plugins/qr/sample.md",
  "plugins/shared/characters.ts",
  "plugins/shared/clock.ts",
  "plugins/shared/colours.ts",
  "plugins/shared/entries.ts",
  "plugins/shared/files.ts",
  "plugins/shared/messages.ts",
  "plugins/shared/pictures.ts",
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
if (licences) {
  cpSync(licences, join(to, "licences"), { recursive: true });
  const texts = readdirSync(licences, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => readFileSync(join(entry.parentPath, entry.name), "utf8"));
  // The fonts of MathJax, whose names start with @, have no licence of their own: its is theirs too.
  const packages = Object.keys(files).flatMap(
    (name) => /node_modules\/([^/@]+)/.exec(name)?.[1] ?? [],
  );
  for (const name of new Set(packages)) {
    const folder = join(root, "node_modules", name);
    const licence = readdirSync(folder).find((file) => /^licen[cs]e/i.test(file));
    const text = licence && readFileSync(join(folder, licence), "utf8");
    if (!text || !texts.some((other) => other.includes(text)))
      throw new Error(`scripts/licences.ts does not gather the licence of ${name}`);
  }
}

// Its own docs, by the md-export that it now holds. The job stops at any warning.
// Their date is the commit's, so that every platform makes the same file. If Git cannot say, as in a container, it is now.
const commit = Bun.which("git")
  ? Bun.spawnSync(["git", "log", "-1", "--format=%ct"], { cwd: root })
  : undefined;
const date = commit?.success && { SOURCE_DATE_EPOCH: commit.stdout.toString().trim() };
const { success } = Bun.spawnSync([resolve(to, `md-export${exe}`), "run", "website"], {
  cwd: root,
  env: {
    ...process.env,
    ...date,
    MD_EXPORT_CONFIG: "md-export.yaml",
    MD_EXPORT_NO_UPGRADE_CHECK: "1",
  },
  stdio: ["ignore", "inherit", "inherit"],
});
if (!success) throw new Error("the new md-export could not convert its own docs");
cpSync(join(root, "target/docs/website.html"), join(to, "docs.html"));
