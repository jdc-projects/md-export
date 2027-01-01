// Lays out what Cargo built as a release:
// bun scripts/assemble.ts <Cargo's output> <folder to replace> [folder of licences] [Bun, by default the one running this]
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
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
};
for (const name of [
  // What the maths plugin uses of MathJax. The folders hold what it loads when a formula needs it.
  ...[
    "package.json",
    "node-main.cjs",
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
  "plugins/callouts/sample.md",
  "plugins/charts/md-export-plugin.yaml",
  "plugins/charts/sample.md",
  "plugins/contents/md-export-plugin.yaml",
  "plugins/contents/sample.md",
  "plugins/docx/md-export-plugin.yaml",
  "plugins/docx/sample.md",
  "plugins/emoji/md-export-plugin.yaml",
  "plugins/emoji/sample.md",
  "plugins/html/md-export-plugin.yaml",
  "plugins/html/sample.md",
  "plugins/includes/md-export-plugin.yaml",
  "plugins/includes/sample.md",
  "plugins/maths/md-export-plugin.yaml",
  "plugins/maths/sample.md",
  "plugins/numbering/md-export-plugin.yaml",
  "plugins/numbering/sample.md",
  "plugins/pdf/md-export-plugin.yaml",
  "plugins/pdf/sample.md",
  "plugins/png/md-export-plugin.yaml",
  "plugins/png/sample.md",
  "plugins/mermaid/md-export-plugin.yaml",
  "plugins/mermaid/sample.md",
  "plugins/qr/md-export-plugin.yaml",
  "plugins/qr/sample.md",
  "plugins/tables/md-export-plugin.yaml",
  "plugins/tables/sample.csv",
  "plugins/tables/sample.md",
])
  files[name] = join(root, name);
const scripts = Object.keys(files).flatMap((name) => {
  const plugin = /^plugins\/([\w-]+)\/md-export-plugin\.yaml$/.exec(name)?.[1];
  return plugin && existsSync(join(root, "plugins", plugin, "plugin.ts")) ? [plugin] : [];
});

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

// Each script with its libraries in one file, and that file as Bun would otherwise translate it at every start. MathJax stays out,
// as it finds its own files by where it is.
const bundled = new Set<string>();
for (const plugin of scripts) {
  const { metafile } = await Bun.build({
    entrypoints: [join(root, "plugins", plugin, "plugin.ts")],
    outdir: join(to, "plugins", plugin),
    target: "bun",
    format: "cjs", // the only one that can have bytecode
    bytecode: true,
    // Not made smaller, as an error shows a piece of it, and it would start no faster.
    metafile: true,
    external: ["mathjax", "*/text.node"],
    plugins: [
      {
        name: "Vega in one file, without what draws on a canvas",
        setup: (build) => {
          build.onResolve({ filter: /^vega(-lite)?$/ }, ({ path }) => ({
            path: join(root, "node_modules", path, `build/${path}.min.js`),
          }));
        },
      },
    ],
  });
  for (const name of Object.keys(metafile?.inputs ?? {})) bundled.add(name.replaceAll("\\", "/"));
}
if (licences) {
  cpSync(licences, join(to, "licences"), { recursive: true });
  const texts = readdirSync(licences, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => readFileSync(join(entry.parentPath, entry.name), "utf8"));
  // The fonts of MathJax have no licence of their own: its is theirs too.
  const packages = [...Object.keys(files), ...bundled].flatMap(
    (name) => /node_modules\/(?!@mathjax\/)((?:@[^/]+\/)?[^/]+)/.exec(name)?.[1] ?? [],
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
