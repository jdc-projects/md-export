// Writes the Scoop manifest of a release: bun scripts/scoop.ts <version> <its SHA256SUMS> > md-export.json
import { archive, version } from "./released.ts";

function source(target: string) {
  const { folder, url, sum } = archive(target, "zip");
  return { url, hash: sum, extract_dir: folder };
}

const manifest = {
  "##": "Written by md-export's release workflow. Change scripts/scoop.ts there instead.",
  version,
  description: "Convert Markdown to PDF, Word, HTML or PNG, with diagrams, charts and maths",
  homepage: "https://md-export.jdc-projects.dev/",
  license: "MIT|Apache-2.0",
  architecture: {
    "64bit": source("x86_64-pc-windows-msvc"),
    arm64: source("aarch64-pc-windows-msvc"),
  },
  bin: "md-export.exe",
};
process.stdout.write(`${JSON.stringify(manifest, null, 4)}\n`);
