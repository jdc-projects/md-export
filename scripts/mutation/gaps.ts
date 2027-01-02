// Writes down each change that no test noticed, at once, so that a run that is stopped keeps what it found.
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import type { MutantResult } from "@stryker-mutator/api/core";
import type { Reporter } from "@stryker-mutator/api/report";
import { NO_DIFFERENCE } from "./no-difference.ts";
import { isInPart } from "./parts.ts";

const folder = join(import.meta.dirname, "../../target/mutation");
const gaps = join(folder, "missed.txt");
const LONGEST = 160;

const inOneLine = (code: string) => {
  const line = code.replace(/\s+/g, " ");
  return line.length > LONGEST ? `${line.slice(0, LONGEST)}…` : line;
};

/** Such as `plugins/a.ts:3:7: EqualityOperator: a > b -> a >= b`. */
export const described = (
  file: string,
  text: string,
  { location: { start, end }, mutatorName, replacement }: MutantResult,
) => {
  const lines = text.split("\n").slice(start.line - 1, end.line);
  const last = lines.length - 1;
  lines[last] = lines[last]?.slice(0, end.column - 1) ?? "";
  lines[0] = lines[0]?.slice(start.column - 1) ?? "";
  const change = `${inOneLine(lines.join("\n"))} -> ${inOneLine(replacement || "nothing")}`;
  return `${file}:${start.line}:${start.column}: ${mutatorName}: ${change}`;
};

export class Gaps implements Reporter {
  constructor() {
    mkdirSync(folder, { recursive: true });
    writeFileSync(gaps, "");
  }

  onMutantTested(result: MutantResult) {
    const isGap = result.status === "Survived" || result.status === "NoCoverage";
    if (!isGap || !isInPart(result.id, process.env["MUTATION_PART"] ?? "")) return;
    const file = relative(process.cwd(), result.fileName).replaceAll("\\", "/");
    const source = readFileSync(result.fileName, "utf8");
    const gap = described(file, source, result);
    const change = gap.replace(/^.*?:\d+:\d+: /, "");
    const line = source.split("\n")[result.location.start.line - 1] ?? "";
    const isKnown = (known: (typeof NO_DIFFERENCE)[number]) =>
      known.file === file && known.change.test(change) && (known.line?.test(line) ?? true);
    if (NO_DIFFERENCE.some(isKnown)) return;
    console.log(gap);
    appendFileSync(gaps, `${gap}\n`);
  }
}
