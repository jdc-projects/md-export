import { expect, test } from "bun:test";

import { worse } from "./performance-worse.ts";

type Measured = Parameters<typeof worse>[0]["scenarios"][number]["before"];

const compare = (before: Measured, now: Measured) =>
  worse({
    version: "md-export 2.0.0",
    before: "md-export 1.0.0",
    scenarios: [{ name: "page", about: "One page", ...now, before }],
  })
    .split("\n")
    .slice(4)
    .filter(Boolean);

test("what differs by chance is not worse", () => {
  expect(compare({ memory: 400, processor: 5 }, { memory: 420, processor: 5.2 })).toEqual([]);
  // Much in percent, but little.
  expect(compare({ memory: 20, processor: 0.05 }, { memory: 27, processor: 0.058 })).toEqual([]);
  expect(compare({ memory: 400, processor: 5 }, { memory: 100, processor: 1 })).toEqual([]);
});

test("more memory is worse, and which programs have it is said", () => {
  const before = { memory: 109, programs: { bun: 90, "md-export": 47, "(bun)": 20 } };
  const now = { memory: 298, programs: { "md-export": 48, bun: 236, "(bun)": 200, other: 19 } };
  expect(compare(before, now)).toEqual([
    "| One page (`page`) | Memory | 109 MB | 298 MB | +173% | bun 90 → 236 MB, other 0 → 19 MB |",
  ]);
});

test("more processor time is worse, whatever the clock says", () => {
  expect(compare({ memory: 50, processor: 1 }, { memory: 50, processor: 1.5 })).toEqual([
    "| One page (`page`) | Processor time | 1.00 s | 1.50 s | +50% | |",
  ]);
});

test("a new failure is worse, but there is nothing to compare an old one with", () => {
  expect(compare({ memory: 50 }, { failure: "exit code 1" })).toEqual([
    "| One page (`page`) | Fails now | | | | |",
  ]);
  expect(compare({ failure: "exit code 1" }, { memory: 500 })).toEqual([]);
  expect(compare(undefined, { memory: 500 })).toEqual([]);
});

test("results without processor time, as of older versions, say nothing of it", () => {
  expect(compare({ memory: 50 }, { memory: 50, processor: 9 })).toEqual([]);
});
