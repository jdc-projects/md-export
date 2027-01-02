// Asks a plugin that MD_EXPORT_BIN comes with for several things, however the system cuts up what md-export writes to it.
import { expect, test } from "bun:test";
import { dirname, join } from "node:path";

const { MD_EXPORT_BIN } = process.env;
if (!MD_EXPORT_BIN) throw new Error("needs $MD_EXPORT_BIN");
const release = dirname(MD_EXPORT_BIN);
const bun = join(release, `runtimes/bun${process.platform === "win32" ? ".exe" : ""}`);

const request = (value: string) =>
  JSON.stringify({
    contract: 1,
    kind: "transform",
    date: "2026-01-31T09:00:00Z",
    options: {},
    nodes: [{ id: "a", node: { type: "text", value } }],
  });

const ask = async (pieces: string[]) => {
  const child = Bun.spawn([bun, "plugin.js"], {
    cwd: join(release, "plugins/emoji"),
    stdin: "pipe",
    stdout: "pipe",
  });
  for (const piece of pieces) {
    await child.stdin.write(piece);
    await child.stdin.flush();
    await Bun.sleep(50); // so that it reads each by itself
  }
  await child.stdin.end();
  const text = await child.stdout.text();
  expect(await child.exited).toBe(0);
  return text.trim().split("\n");
};

test("each request gets its own answer", async () => {
  const [cat, dog] = [request("A :cat:"), request("A :dog:")];
  const [first = "", second = ""] = await ask([`${cat}\n${dog}\n`]);
  expect([first, second]).toEqual([expect.stringContaining("🐱"), expect.stringContaining("🐶")]);
  const both = [first, second];
  expect(await ask([cat.slice(0, 40), `${cat.slice(40)}\n`, `${dog}\n`])).toEqual(both);
  expect(await ask([`${cat}\n${dog.slice(0, 40)}`, dog.slice(40)])).toEqual(both);
});
