import { expect, test } from "bun:test";

import { folded, places, summary } from "./profile-read.ts";

test("the time of a place in the template is without that of the ones in it, and counts once if it calls itself", () => {
  const event = (name: string, ph: string, ts: number, line?: number) => ({
    name,
    ph,
    ts,
    tid: 1,
    args: line ? { file: "/page.typ", line } : null,
  });
  const events = [
    event("compile", "B", 0),
    event("call", "B", 10_000, 3),
    event("call", "B", 20_000, 3),
    event("call", "E", 50_000),
    event("call", "E", 60_000),
    event("compile", "E", 200_000),
  ];
  expect(summary("Typst", places(JSON.stringify(events)), "ms").split("\n")).toEqual([
    "## Typst: 200 ms",
    "By itself:",
    " 75%    150 ms  compile",
    " 25%     50 ms  call page.typ:3",
    "With what it calls:",
    "100%    200 ms  compile",
    " 25%     50 ms  call page.typ:3",
    "",
  ]);
});

test("memory is by function, without what starts each program", () => {
  const text =
    "std::rt::lang_start;app::main;app::read 3145728\nstd::rt::lang_start;app::main 1048576\n";
  expect(summary("app", folded(text), "MB").split("\n")).toEqual([
    "## app: 4 MB",
    "By itself:",
    " 75%      3 MB  app::read",
    " 25%      1 MB  app::main",
    "With what it calls:",
    "100%      4 MB  app::main",
    " 75%      3 MB  app::read",
    "",
  ]);
});
