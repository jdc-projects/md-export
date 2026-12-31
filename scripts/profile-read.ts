// Reads what `scripts/profile.ts` recorded, and says which functions, or places in our template, took the most.
import { gunzipSync } from "node:zlib";

/** The functions that were running, the outermost first, and how much time or memory that was. */
export type Stack = { names: string[]; size: number };

type Table<Row> = { [Key in keyof Row]: Row[Key][] };
type Profile = {
  libs: { codeId: string | null; debugName: string }[];
  threads: {
    processName: string;
    stringArray: string[];
    samples: { stack: (number | null)[]; threadCPUDelta: (number | null)[] };
    stackTable: Table<{ prefix: number | null; frame: number }>;
    frameTable: Table<{ address: number; func: number }>;
    funcTable: Table<{ name: number; resource: number }>;
    resourceTable: Table<{ lib: number | null }>;
  }[];
};
type Symbols = {
  string_table: string[];
  data: {
    code_id: string | null;
    debug_name: string;
    symbol_table: { symbol: number }[];
    known_addresses: [number, number][];
  }[];
};

const parse = <Type>(text: string) =>
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- from the program that made it, whose version is pinned
  JSON.parse(text) as Type;

/** The time of each program on a processor, in microseconds, by samply. */
export function times(profile: Uint8Array<ArrayBuffer>, symbols: string) {
  const { libs, threads } = parse<Profile>(gunzipSync(profile).toString());
  const { data, string_table: strings } = parse<Symbols>(symbols);
  const named = new Map(
    data.map(({ code_id, debug_name, known_addresses, symbol_table }) => [
      `${debug_name} ${code_id}`,
      new Map(known_addresses.map(([at, to]) => [at, strings[symbol_table[to]?.symbol ?? -1]])),
    ]),
  );
  const programs = new Map<string, Stack[]>();
  for (const thread of threads) {
    const { frameTable, funcTable, resourceTable, samples, stackTable } = thread;
    const nameOf = (frame: number) => {
      const func = frameTable.func[frame] ?? -1;
      const lib = libs[resourceTable.lib[funcTable.resource[func] ?? -1] ?? -1];
      const known = lib && named.get(`${lib.debugName} ${lib.codeId}`);
      const name = known?.get(frameTable.address[frame] ?? -1);
      return name ?? `${lib?.debugName ?? "?"} ${thread.stringArray[funcTable.name[func] ?? -1]}`;
    };
    const stacks = programs.get(thread.processName) ?? [];
    programs.set(thread.processName, stacks);
    for (const [index, stack] of samples.stack.entries()) {
      const names = [];
      for (let at = stack; at !== null; at = stackTable.prefix[at] ?? null)
        names.push(nameOf(stackTable.frame[at] ?? -1));
      stacks.push({ names: names.reverse(), size: samples.threadCPUDelta[index] ?? 0 });
    }
  }
  return programs;
}

/** Stacks with a number each, as programs for flame graphs read them. */
export const folded = (text: string): Stack[] =>
  text
    .split("\n")
    .filter(Boolean)
    .map((line) => {
      const space = line.lastIndexOf(" ");
      return { names: line.slice(0, space).split(";"), size: Number(line.slice(space + 1)) };
    });

type Event = { name: string; ph: "B" | "E"; ts: number; tid: number; args: Place | null };
type Place = { file: string; line: number };

/** The time of each place in our template, in microseconds, by Typst. */
export function places(text: string): Stack[] {
  const stacks: Stack[] = [];
  const threads = new Map<number, { name: string; start: number; inner: number }[]>();
  for (const { args, name, ph, tid, ts } of parse<Event[]>(text)) {
    const open = threads.get(tid) ?? [];
    threads.set(tid, open);
    if (ph === "B") {
      const place = args?.file ? ` ${args.file.slice(1)}:${args.line}` : "";
      open.push({ name: name + place, start: ts, inner: 0 });
      continue;
    }
    const names = open.map((one) => one.name);
    const last = open.pop();
    if (!last) continue;
    const whole = ts - last.start;
    stacks.push({ names, size: whole - last.inner });
    const outer = open.at(-1);
    if (outer) outer.inner += whole;
  }
  return stacks;
}

/** The first of `sizes`, as rows of text. */
const rows = (sizes: Map<string, number>, total: number, unit: "ms" | "MB", count: number) =>
  [...sizes]
    .sort(([, a], [, b]) => b - a)
    .slice(0, count)
    .filter(([, size]) => size > total / 200)
    .map(([name, size]) => {
      const share = `${Math.round((size / total) * 100)}%`.padStart(4);
      const short = name.length > 140 ? `${name.slice(0, 137)}...` : name;
      return `${share} ${amount(size, unit).padStart(9)}  ${short}`;
    });

/** `size` is in microseconds or bytes. */
const amount = (size: number, unit: "ms" | "MB") => {
  const value = size / (unit === "ms" ? 1000 : 1024 ** 2);
  return `${value.toLocaleString("en", { maximumFractionDigits: value < 10 ? 1 : 0 })} ${unit}`;
};

/** What starts a program or a thread, and Rust's own library, are in every stack. */
const OUTER = /^(<?(std|core|alloc)::|<alloc|<std|start$|main$|_pthread_start$)/;

/** What took the most by itself, and with all that it called. */
export function summary(title: string, stacks: Stack[], unit: "ms" | "MB"): string {
  const [own, whole] = [new Map<string, number>(), new Map<string, number>()];
  let total = 0;
  const add = (to: Map<string, number>, name: string, size: number) =>
    to.set(name, (to.get(name) ?? 0) + size);
  for (const { names, size } of stacks) {
    total += size;
    add(own, names.at(-1) ?? "?", size);
    for (const name of new Set(names)) if (!OUTER.test(name)) add(whole, name, size); // once, also if it calls itself
  }
  const head = `## ${title}: ${amount(total, unit)}`;
  const named = stacks.filter(({ names }) => !names.at(-1)?.startsWith("fun_"));
  if (named.length < stacks.length / 2) return `${head}\nIts functions have no names.\n`; // as in Bun
  return [
    head,
    "By itself:",
    ...rows(own, total, unit, 15),
    "With what it calls:",
    ...rows(whole, total, unit, 40),
    "",
  ].join("\n");
}
