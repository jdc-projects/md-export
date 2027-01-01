// Says what takes meaningfully more memory or processor time than in the version before, or fails now, if anything does:
// bun scripts/performance-worse.ts <performance.json>
import { readFileSync } from "node:fs";

type Measured = {
  processor?: number;
  memory?: number;
  programs?: Record<string, number>;
  failure?: string;
};
export type Results = {
  version: string;
  before?: string;
  scenarios: Array<Measured & { name: string; about: string; before?: Measured }>;
};

/**
 * Worse is only what is beyond both. On GitHub's computers, the same version differs from itself by up to 5% in memory and 4% in
 * processor time, and for a single page by up to 11% in memory, which is 10 MB.
 */
const LIMITS = {
  processor: { percent: 10, least: 0.01 },
  memory: { percent: 10, least: 15 },
};

const isWorse = (what: keyof typeof LIMITS, now?: number, before?: number) => {
  const { percent, least } = LIMITS[what];
  return Boolean(now && before && now - before >= least && now >= before * (1 + percent / 100));
};

const change = (now: number, before: number) => `+${Math.round((now / before - 1) * 100)}%`;

/** One that is ending has its name in brackets on some systems, and counts with the others then. */
const isRunning = (name: string) => !/^[(<]/.test(name);

/** The programs of md-export that have more than before when all have the most, those with the most more first. */
function growing(now: Record<string, number> = {}, before: Record<string, number> = {}): string {
  return Object.entries(now)
    .map(([name, size]) => ({ name, size, old: before[name] ?? 0 }))
    .filter(({ name, old, size }) => isRunning(name) && size - old >= LIMITS.memory.least / 2)
    .toSorted((a, b) => b.size - b.old - (a.size - a.old))
    .map(({ name, old, size }) => `${name} ${old} → ${size} MB`)
    .join(", ");
}

/** As code in a cell of a table. */
const quoted = (text: string) =>
  `\`${text.replaceAll("`", "'").replaceAll("|", "\\|").replaceAll(/\s+/g, " ")}\``;

/** A table in Markdown, or nothing. */
export function worse({ before: last, scenarios, version }: Results): string {
  const rows = scenarios.flatMap(
    ({ about, before, failure, memory, name, processor, programs }) => {
      if (!before || before.failure !== undefined) return [];
      const what = `${about} (\`${name}\`)`;
      if (failure !== undefined) return [`| ${what} | Fails now | | | | ${quoted(failure)} |`];
      const found = [];
      if (memory && before.memory && isWorse("memory", memory, before.memory)) {
        const more = growing(programs, before.programs);
        found.push(
          `| ${what} | Memory | ${before.memory} MB | ${memory} MB | ${change(memory, before.memory)} | ${more} |`,
        );
      }
      if (processor && before.processor && isWorse("processor", processor, before.processor)) {
        const [old, now] = [before.processor, processor].map(
          (seconds) => `${seconds.toFixed(2)} s`,
        );
        found.push(
          `| ${what} | Processor time | ${old} | ${now} | ${change(processor, before.processor)} | |`,
        );
      }
      return found;
    },
  );
  if (rows.length === 0) return "";
  return `${version} does worse than ${last}, measured on the same computer:

| What | Worse | Before | Now | Change | Details |
| --- | --- | ---: | ---: | ---: | --- |
${rows.join("\n")}
`;
}

if (import.meta.main) {
  const [path] = process.argv.slice(2);
  if (!path) throw new Error("needs the results");
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- performance.ts wrote it
  process.stdout.write(worse(JSON.parse(readFileSync(path, "utf8")) as Results));
}
