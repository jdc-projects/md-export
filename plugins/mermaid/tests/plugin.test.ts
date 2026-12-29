// Runs the plugin that MD_EXPORT_BIN comes with, as md-export does.
import { expect, test } from "bun:test";
import { dirname, join } from "node:path";
import type { Request } from "../../../crates/md-export-contract/types/1/transform-request.ts";
import type { Response } from "../../../crates/md-export-contract/types/1/transform-response.ts";
import { inkOn, tint } from "../../shared/colours.ts";
import type { Options } from "../host.ts";

const { MD_EXPORT_BIN } = process.env;
if (!MD_EXPORT_BIN) throw new Error("needs $MD_EXPORT_BIN");
const release = dirname(MD_EXPORT_BIN);
const plugin = join(release, "plugins/mermaid");
const exe = process.platform === "win32" ? ".exe" : "";

/** Runs Bun with only these arguments and this environment, and gives what it writes. */
const run = async (args: string[], { input = "", env = { TZ: "UTC" } } = {}) => {
  const child = Bun.spawn([join(release, `runtimes/bun${exe}`), ...args], {
    cwd: plugin,
    env: { ...process.env, ...env },
    stdin: new Blob([input]),
    stdout: "pipe",
    stderr: "pipe",
  });
  const [output, log] = await Promise.all([child.stdout.text(), child.stderr.text()]);
  expect(log).toMatch(/^(diagram on line \d+\n)*$/);
  expect(await child.exited).toBe(0);
  return output;
};

type Settings = { before?: string[]; env?: { TZ: string } };
const ask = async (
  options: Partial<Options>,
  sources: string[],
  { before = [], env }: Settings = {},
) => {
  const request: Request = {
    contract: 1,
    kind: "transform",
    date: "2026-01-31T09:00:00Z",
    options: { theme: "default", shadows: false, config: {}, ...options },
    nodes: sources.map((value, index) => ({
      id: `n${index}`,
      node: { type: "code", lang: "mermaid", meta: null, value },
    })),
  };
  const input = JSON.stringify(request);
  const answer: Response = JSON.parse(await run([...before, "plugin.ts"], { input, env }));
  expect(answer.contract).toBe(1);
  return answer;
};

const svgs = ({ assets = {} }: Response) =>
  Object.values(assets).map(({ data }) => Buffer.from(data, "base64").toString());

test.concurrent("shadows are an option", async () => {
  const plain = "flowchart LR\n a --> b";
  const coloured = `---
config:
  theme: neo
  themeVariables:
    primaryColor: '#ff0000'
---
${plain}`;
  const config = { themeVariables: { lineColor: "#123456" } };
  for (const shadows of [false, true]) {
    const drawn = svgs(await ask({ shadows, config }, [plain, coloured]));
    expect(drawn).toHaveLength(2);
    for (const svg of drawn) {
      expect(svg.includes("drop-shadow")).toBe(shadows);
      expect(svg).toContain("#123456");
    }
  }
});

test.concurrent("reserved settings are refused", async () => {
  const names = [
    "secure",
    "securityLevel",
    "startOnLoad",
    "maxTextSize",
    "maxEdges",
    "suppressErrorRendering",
    "limits",
    "measurer",
    "deterministic",
    "idPrefix",
    "output",
    "linkSchemes",
    "imageLabels",
    "fontTables",
  ];
  const config = Object.fromEntries(names.map((name) => [name, 1]));
  const { errors } = await ask({ config }, []);
  const expected = names.map((name) => ({
    option: `config.${name}`,
    message: "cannot be changed",
  }));
  expect(errors).toHaveLength(expected.length);
  expect(errors).toEqual(expect.arrayContaining(expected));
});

test.concurrent.each(["nope", "auto", ""])("%p is not a theme", async (theme) => {
  const { errors } = await ask({ theme }, ['pie\n "a": 1']);
  expect(errors).toEqual([{ option: "theme", message: `unknown theme ${JSON.stringify(theme)}` }]);
});

test.concurrent("themes in the config are checked", async () => {
  const { errors } = await ask({ config: { theme: "dark", pie: { theme: "nope" } } }, []);
  expect(errors).toEqual([
    { option: "config.theme", message: "belongs in the option `theme`" },
    { option: "config.pie.theme", message: 'unknown theme "nope"' },
  ]);
  const allowed = await ask({ theme: "forest", config: { pie: { theme: "dark" } } }, []);
  expect(allowed.errors).toEqual([]);
});

test.concurrent.each([
  [{ nope: 1 }, 'Unknown config key "nope".'],
  [{ layout: "elk" }, 'in a flowchart: Layout "elk"'],
  [{ flowchart: { nodeSpacing: 1e9 } }, "in a flowchart: Ignored flowchart.nodeSpacing"],
])("%j is a warning", async (config, expected) => {
  const { errors, warnings } = await ask({ config }, []);
  expect(errors).toEqual([]);
  expect(warnings).toEqual([{ option: "config", message: expect.stringContaining(expected) }]);
});

test.concurrent("warnings about the config are given once", async () => {
  const diagram = "flowchart LR\n a --> b";
  const config = { nope: 1, layout: "elk" };
  const { warnings } = await ask({ config }, [diagram, diagram]);
  expect(warnings).toEqual([
    { option: "config", message: expect.stringContaining('"nope"') },
    { id: "n0", message: expect.stringMatching(/^Layout "elk"/) },
  ]);
});

test.concurrent("too long a key in the config is an error there", async () => {
  const { errors } = await ask({ config: { ["a".repeat(60_000)]: 1 } }, []);
  expect(errors).toEqual([{ option: "config", message: expect.any(String) }]);
});

test.concurrent("a long message is cut", async () => {
  const { errors } = await ask({ theme: "x".repeat(1000) }, []);
  expect(errors?.[0]?.message).toHaveLength(301);
  expect(errors?.[0]?.message).toEndWith("x…");
});

test.concurrent("deep nesting is an error, not a crash", async () => {
  // Mermaid refuses more than 50,000 characters before it reads them.
  const deep = `flowchart TB\n${"subgraph s\n".repeat(3000)}x\n${"end\n".repeat(3000)}`;
  const { errors, replacements } = await ask({}, [deep, 'pie\n "a": 1']);
  expect(errors).toEqual([expect.objectContaining({ id: "n0" })]);
  expect(replacements).toHaveLength(1);
});

test.concurrent("dates never use the time zone", async () => {
  const sources = [
    "gantt\n dateFormat YYYY-MM-DD\n axisFormat %a %d %b %Y %H:%M %j %U\n excludes weekends\n a :a, 2026-03-27, 5d\n b :after a, 1w",
    "gantt\n dateFormat D MMM YYYY\n tickInterval 1week\n a :a, 29 Mar 2026, 2M",
  ];
  const before = ["--preload", join(import.meta.dir, "refuse-local-time.ts")];
  const refused = await ask({}, sources, { before });
  expect(refused.errors).toEqual([]);
  expect(refused.replacements).toHaveLength(2);

  const elsewhere = await ask({}, sources, { env: { TZ: "America/New_York" } });
  expect(elsewhere).toEqual(refused);
});

test.concurrent("dates without a time zone are in UTC", async () => {
  const script = `
    import "../shared/utc.ts";
    console.log(JSON.stringify([
      +new Date(2026, 2, 29, 2, 30),
      ...["2026-07-01T00:00", "1 July 2026", "2026-07-01T02:00+02:00", "1-Jul-2026", "07-01-2026", "Jul-01-2026"]
        .flatMap((text) => [+new Date(text), Date.parse(text)]),
      new Date(0).getHours(),
      new Date().getTimezoneOffset(),
    ]))`;
  const july = Date.UTC(2026, 6, 1);
  const expected = [Date.UTC(2026, 2, 29, 2, 30), ...Array(12).fill(july), 0, 0];
  for (const TZ of ["UTC", "America/New_York", "Asia/Tokyo"])
    expect(JSON.parse(await run(["--eval", script], { env: { TZ } }))).toEqual(expected);
});

test("text is readable on whatever colour a design has", async () => {
  const colours = Array.from({ length: 216 }, (_, at) => {
    const part = (by: number) => ((Math.floor(at / by) % 6) * 51).toString(16).padStart(2, "0");
    return `#${part(36)}${part(6)}${part(1)}`;
  });
  const light = (hex: string) =>
    [1, 3, 5]
      .map((at) => parseInt(hex.slice(at, at + 2), 16) / 255)
      .map((part) => (part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4))
      .reduce((sum, part, at) => sum + part * ([0.2126, 0.7152, 0.0722][at] ?? 0), 0.05);
  const contrast = (one: string, other: string) =>
    Math.max(light(one), light(other)) / Math.min(light(one), light(other));
  for (const colour of colours)
    for (const text of ["#000000", "#1f2328", "#59636e"]) {
      expect(contrast(tint(colour, text, 0.45), text)).toBeGreaterThanOrEqual(4.5);
      expect(contrast(colour, inkOn(colour))).toBeGreaterThanOrEqual(4.5);
    }
});
