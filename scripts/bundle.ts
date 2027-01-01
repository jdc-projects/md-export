// Makes one script of a plugin and its libraries: bun scripts/bundle.ts <folder of its source> <folder for plugin.js>
import { join } from "node:path";

const modules = join(import.meta.dirname, "../node_modules");

/** With bytecode, which is the script as Bun would otherwise translate it at every start. Gives the files that are in it. */
export const bundle = async (from: string, to: string) => {
  const { metafile } = await Bun.build({
    entrypoints: [join(from, "plugin.ts")],
    outdir: to,
    target: "bun",
    format: "cjs", // the only one that can have bytecode
    bytecode: true,
    // Not made smaller, as an error shows a piece of it, and it would start no faster.
    metafile: true,
    external: ["mathjax", "*/text.node"], // MathJax finds its own files by where it is
    plugins: [
      {
        name: "Vega in one file, without what draws on a canvas",
        setup: (build) => {
          build.onResolve({ filter: /^vega(-lite)?$/ }, ({ path }) => ({
            path: join(modules, path, `build/${path}.min.js`),
          }));
        },
      },
    ],
  });
  return Object.keys(metafile?.inputs ?? {}).map((name) => name.replaceAll("\\", "/"));
};

if (import.meta.main) {
  const [from, to] = process.argv.slice(2);
  if (!from || !to) throw new Error("needs the folder of a plugin's source, and one for plugin.js");
  await bundle(from, to);
}
