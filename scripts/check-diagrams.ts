// Fails when a Mermaid block in the documentation does not render.
import { readFileSync } from "node:fs";
import mermaid from "mermaid";

const { success, stdout } = Bun.spawnSync(
  [
    "git",
    "ls-files",
    "-z",
    "--cached",
    "--others",
    "--exclude-standard",
    "*.md",
    ":!crates/md-export-tests/cases",
  ],
  { stderr: "inherit" },
);
if (!success) throw new Error("git could not list the files");
const files = stdout.toString().split("\0").filter(Boolean);

let count = 0;
for (const file of files) {
  for (const [, , source = ""] of readFileSync(file, "utf8").matchAll(
    /^[ \t]*(`{3,}|~{3,})[ \t]*mermaid\b.*\n([\s\S]*?)^[ \t]*\1/gm,
  )) {
    count++;
    try {
      await mermaid.render(`diagram${count}`, source);
    } catch (error) {
      console.error(`${file}: ${error instanceof Error ? error.message : String(error)}`);
      process.exitCode = 1;
    }
  }
}
console.log(`${count} diagrams in ${files.length} files`);
