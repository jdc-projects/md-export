// `node put-quotes.mts <folder>…` puts the files that the pages in these folders quote into them, for good.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { withQuotes } from "./quote.mts";

for (const folder of process.argv.slice(2))
  for (const name of readdirSync(folder, { recursive: true, encoding: "utf8" }))
    if (/\.(md|txt)$/.test(name)) {
      const path = join(folder, name);
      const page = readFileSync(path, "utf8");
      const full = withQuotes(page, join(import.meta.dirname, ".."));
      if (full !== page) writeFileSync(path, full);
    }
