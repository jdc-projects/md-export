// Runs in each plugin: writes down which changes its code reached, at once, as md-export stops plugins without notice.
import { appendFileSync } from "node:fs";

const folder = process.env["MUTATION_COVERAGE"];
if (folder) {
  const reached = new Proxy<Record<string, number>>(
    {},
    {
      set: (counts, id: string, count: number) => {
        if (!(id in counts)) appendFileSync(`${folder}/${process.pid}`, `${id}\n`);
        counts[id] = count;
        return true;
      },
    },
  );
  Object.assign(globalThis, { __stryker__: { mutantCoverage: { static: reached, perTest: {} } } });
}
