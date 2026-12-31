// Makes the documents in `examples` as their README says, and checks that they show all that md-export has, and the website's page on them.
import { afterAll, beforeAll, expect, setDefaultTimeout, test } from "bun:test";
import {
  cpSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";

setDefaultTimeout(60_000);

const program = process.env.MD_EXPORT_BIN;
if (!program) throw new Error("needs $MD_EXPORT_BIN");
const website = join(import.meta.dir, "..");
const scratch = mkdtempSync(join(tmpdir(), "md-export-examples-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const examples = join(scratch, "examples");
cpSync(join(website, "../examples"), examples, {
  recursive: true,
  filter: (path) => basename(path) !== "out",
});

const run = async (...args: string[]) => {
  const env = {
    ...process.env,
    XDG_CONFIG_HOME: scratch,
    APPDATA: scratch,
    SOURCE_DATE_EPOCH: "1767225600",
  };
  const { exited, stdout, stderr } = Bun.spawn([program, ...args], {
    env,
    stdout: "pipe",
    stderr: "pipe",
  });
  const [output, log] = await Promise.all([
    new Response(stdout).text(),
    new Response(stderr).text(),
  ]);
  expect({ args, code: await exited, log }).toEqual({ args, code: 0, log: "" });
  return output;
};

type Job = {
  files: string[];
  output: string;
  mode: string;
  format?: string;
  design?: string | object;
};
type Config = { plugins: { [name: string]: object }; jobs: { [name: string]: Job } };
const configOf = (path: string): Config =>
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- our own file
  Bun.YAML.parse(readFileSync(join(examples, path), "utf8")) as Config;
const main = configOf("md-export.yaml");
const cards = configOf("cards/md-export.yaml");
const designs = configOf("designs/md-export.yaml");

/** Runs the jobs of a config that is changed, whose outputs go to `folder`, and gives what they hold. */
const runChanged = async (folder: string, config: Config, from = "") => {
  const jobs = Object.entries(config.jobs).map(([name, job]) => [
    name,
    { ...job, output: join(scratch, folder, job.output.replace(/^(\.\.\/)?out/, "")) },
  ]);
  const file = join(examples, from, `${folder}.yaml`);
  writeFileSync(file, JSON.stringify({ ...config, jobs: Object.fromEntries(jobs) }));
  await run("--config", file);
  return new Map(filesIn(join(scratch, folder)).map((name) => [name, read(folder, name)]));
};
const read = (...path: string[]) => readFileSync(join(scratch, ...path));
const filesIn = (folder: string) =>
  readdirSync(folder, { recursive: true, encoding: "utf8" })
    .filter((name) => statSync(join(folder, name)).isFile())
    .map((name) => name.replaceAll("\\", "/"))
    .sort();

let made: string[] = [];
beforeAll(async () => {
  await Promise.all(
    ["md-export.yaml", "designs/md-export.yaml", "cards/md-export.yaml"].map((config) =>
      run("--config", join(examples, config)),
    ),
  );
  made = filesIn(join(examples, "out"));
});

/** The plugins that come with md-export, from the table of `plugins list`. */
const plugins = async () =>
  [
    ...(await run("--config", join(examples, "md-export.yaml"), "plugins", "list")).matchAll(
      /^(\S+) +(transform|renderer) .*?(\S+)$/gm,
    ),
  ].map(([, name = "", kind = "", last = ""]) => ({ name, kind, last }));

test("each renderer that comes with md-export writes an example", async () => {
  const formats = (await plugins()).filter(({ kind }) => kind === "renderer");
  expect(formats.length).toBeGreaterThan(3);
  const missing = formats.filter(({ last }) => !made.some((name) => name.endsWith(`.${last}`)));
  expect(missing).toEqual([]);
});

test("each transform that comes with md-export changes an example", async () => {
  const jobs = Object.fromEntries(
    Object.entries(main.jobs).filter(([, { format, output }]) =>
      (format ?? output).endsWith("html"),
    ),
  );
  const names = (await plugins()).filter(({ kind }) => kind === "transform");
  expect(names.length).toBeGreaterThan(6);
  const [all, again] = await Promise.all([
    runChanged("all", { ...main, jobs }),
    runChanged("again", { ...main, jobs }),
  ]);
  // Or every transform would seem to change something.
  expect(again).toEqual(all);
  const unused = await Promise.all(
    names.map(async ({ name }) => {
      const without = { ...main.plugins, [name]: { enabled: false } };
      const outputs = await runChanged(`without-${name}`, { ...main, plugins: without, jobs });
      expect([...outputs.keys()]).toEqual([...all.keys()]);
      return [...all].every(([file, text]) => outputs.get(file)?.equals(text)) ? [name] : [];
    }),
  );
  // One that is named here needs an example that shows it.
  expect(unused.flat()).toEqual([]);
});

const designsPage = readFileSync(join(website, "docs/designs.md"), "utf8");
const page = readFileSync(join(website, "docs/examples.md"), "utf8") + designsPage;
/** Those that come with md-export, but for the one that changes nothing. */
const ours = readdirSync(join(website, "../designs"))
  .filter((name) => name !== "plain")
  .sort();

test("each design has an example in each format, and is on the page on designs", () => {
  expect(ours.length).toBeGreaterThan(5);
  const jobs = Object.values(designs.jobs);
  for (const name of ours) {
    const formats = jobs.filter(({ design }) => design === name).map(({ format }) => format);
    expect({ name, formats }).toEqual({ name, formats: ["pdf", "html", "docx"] });
    expect(designsPage).toContain(`images/examples/design-${name}.png`);
  }
});

test("the design that the docs show is the one in the examples", () => {
  const own = readFileSync(join(examples, "designs/ferries/design.yaml"), "utf8");
  expect(designsPage.replaceAll("\r\n", "\n")).toContain(
    `title="ferries/design.yaml"\n${own.replaceAll("\r\n", "\n")}\`\`\``,
  );
});

test("the pages on examples and designs have each output, and only those", () => {
  const linked = page.matchAll(/https:\/\/md-export\.jdc-projects\.dev\/examples\/files\/([^)]+)/g);
  expect([...linked].map(([, name = ""]) => name).sort()).toEqual(made);
});

test("no example links to a file that is not made", () => {
  const pages = made.filter((name) => name.endsWith(".html"));
  expect(pages.length).toBeGreaterThan(3);
  const links = pages.flatMap((name) =>
    [...readFileSync(join(examples, "out", name), "utf8").matchAll(/<a [^>]*href="([^"#]+)/g)]
      .map(([, link = ""]) => link)
      .filter((link) => !/^(https|mailto):/.test(link)),
  );
  expect(links).toEqual([]);
});

test("the pictures on the page on examples are what they look like", async () => {
  const look = { png: { pages: "separate", scale: 1.5 } };
  const pictures = (config: Config, wanted: string[]): Config => ({
    ...config,
    jobs: Object.fromEntries(
      Object.entries(config.jobs)
        .filter(([name]) => wanted.includes(name))
        .map(([name, job]) => [
          name,
          {
            ...job,
            format: "png",
            output: job.output.replace(/\.pdf$/, ".png"),
            options: look,
          },
        ]),
    ),
  });
  const looks = [...ours, "options", "own"];
  const [documents, own, styled] = await Promise.all([
    runChanged("pictures", pictures(main, ["pdf", "handbook-pdf"])),
    runChanged("pictures-cards", pictures(cards, ["pdf"]), "cards"),
    runChanged("pictures-designs", pictures(designs, looks), "designs"),
  ]);
  const drawn = new Map([
    ...documents,
    ...own,
    ...looks.map((name): [string, Buffer | undefined] => [
      `design-${name}.png`,
      styled.get(`designs/${name}/review-1.png`),
    ]),
  ]);
  const shown = [...page.matchAll(/\]\(images\/examples\/([\w-]+)\.png\)/g)];
  expect(shown.length).toBe(5 + looks.length);
  for (const [, name = ""] of shown) {
    const picture =
      drawn.get(`${name.replace(/-\d+$/, "")}/${name}.png`) ?? drawn.get(`${name}.png`);
    if (!picture) throw new Error(`no ${name}.png in ${[...drawn.keys()].join(", ")}`);
    const path = join(website, "docs/images/examples", `${name}.png`);
    if (process.env.MD_EXPORT_APPROVE) writeFileSync(path, picture);
    expect(readFileSync(path).equals(picture)).toBe(true);
  }
});

test("the plugin of the cards is the one that the docs explain", () => {
  const docs = readFileSync(join(website, "docs/plugins/examples.md"), "utf8");
  for (const file of ["md-export-plugin.yaml", "plugin.js"]) {
    const own = readFileSync(join(examples, "cards/plugins/cards", file), "utf8");
    expect(docs.replaceAll("\r\n", "\n")).toContain(
      `title="plugins/cards/${file}"\n${own.replaceAll("\r\n", "\n")}\`\`\``,
    );
  }
});
