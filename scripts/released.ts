// What the package managers' scripts share: the release that they were started for.
import { readFileSync } from "node:fs";

const [given, sums] = process.argv.slice(2);
if (!given || !sums) throw new Error("needs a version and the release's SHA256SUMS");
const known = new Map(
  readFileSync(sums, "utf8")
    .trim()
    .split("\n")
    .map((line) => {
      const [sum = "", name = ""] = line.split("  ");
      return [name, sum] as const;
    }),
);

export const version = given;

export function archive(target: string, ending: string) {
  const folder = `md-export-${version}-${target}`;
  const name = `${folder}.${ending}`;
  const sum = known.get(name);
  if (!sum) throw new Error(`the release has no ${name}`);
  const url = `https://github.com/jdc-projects/md-export/releases/download/v${version}/${name}`;
  return { folder, url, sum };
}
