// Checks the pages against the program that MD_EXPORT_BIN names, or updates what is made from it if MD_EXPORT_APPROVE is set.
import { afterAll, expect, setDefaultTimeout, test } from "bun:test";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { withQuotes } from "../quote.mts";

setDefaultTimeout(60_000); // some start the program many times, which is slow on Windows

const program = process.env.MD_EXPORT_BIN;
if (!program) throw new Error("needs $MD_EXPORT_BIN");
const docs = join(import.meta.dir, "../docs");
const repository = join(import.meta.dir, "../..");
const example = join(repository, "crates/md-export-tests/cases/pdf/website");
const builtIn = join(repository, "crates/md-export-tests/cases/fonts/built-in");

const scratch = mkdtempSync(join(tmpdir(), "md-export-docs-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const read = (...path: string[]) => readFileSync(join(...path), "utf8").replaceAll("\r\n", "\n");

const run = (args: string[], cwd = scratch) => {
  const { exitCode, stdout, stderr } = Bun.spawnSync([program, ...args], {
    cwd,
    env: {
      ...process.env,
      XDG_CONFIG_HOME: scratch,
      APPDATA: scratch,
      MD_EXPORT_CONFIG: undefined,
    },
  });
  return { code: exitCode, output: stdout.toString(), log: stderr.toString() };
};

/** The file at `path` must hold `expected`. */
const approve = (path: string, expected: string | Buffer) => {
  if (process.env.MD_EXPORT_APPROVE) writeFileSync(path, expected);
  expect(
    readFileSync(path).equals(typeof expected === "string" ? Buffer.from(expected) : expected),
  ).toBe(true);
};

/** Which the designs on a page name. */
const logo = join(repository, "examples/designs/ferries/logo.svg");

const pagesIn = (folder: string) =>
  readdirSync(folder, { recursive: true, encoding: "utf8" })
    .map((page) => page.replaceAll("\\", "/"))
    .filter((page) => page.endsWith(".md"));
const pages = pagesIn(docs);

/** The code blocks of a page that have a title, which is the name of a file. */
const files = (page: string) =>
  [
    ...withQuotes(read(docs, page), repository).matchAll(
      /^(`{3,})\w+ title="([^"]+)"\n([\s\S]*?)^\1$/gm,
    ),
  ].map(([, , name = "", text = ""]) => ({ name, text }));

test.each(pages.filter((page) => files(page).length))(
  "the files on %s work, in the order it gives them",
  async (page) => {
    const folder = mkdtempSync(join(scratch, "page-"));
    copyFileSync(logo, join(folder, "logo.svg"));
    let config: string[] = [];
    for (const { name, text } of files(page)) {
      mkdirSync(dirname(join(folder, name)), { recursive: true });
      writeFileSync(join(folder, name), text);
      if (/plugins\/|^\.github\//.test(name)) continue;
      if (name.endsWith(".md")) {
        const { code, log } = run([...config, "convert", "--strict", name], folder);
        expect({ code, log }).toEqual({ code: 0, log: "" });
      } else if (basename(name) === "design.yaml") {
        // The config after it names it.
        copyFileSync(logo, join(folder, dirname(name), "logo.svg"));
      } else if (/\.(ya?ml|toml)$/.test(name)) {
        config = ["--config", name]; // which needs no trust
        const { code, log } = run([...config, "plugins", "check"], folder);
        expect({ code, log }).toEqual({ code: 0, log: "" });
        expect(run([...config, "config", "check"], folder).code).toBe(0);
        if (/^(quick-start|guides\/.*)\.md$/.test(page) && text.includes("jobs:"))
          expect(run(config, folder)).toEqual({ code: 0, output: "", log: "" });
      }
    }
  },
);

const [latest] = JSON.parse(read(docs, "../versions.json"));

test.each(["docs", `versioned_docs/version-${latest}`])(
  "each page of %s has a description of its own, short enough for a search result",
  (name) => {
    const folder = join(docs, "..", name);
    const seen = new Set();
    const wrong = pagesIn(folder).filter((page) => {
      const [, matter = ""] = /^---\n([\s\S]*?\n)---\n/.exec(read(folder, page)) ?? [];
      const description =
        // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- our own file
        (Bun.YAML.parse(matter) as { description?: string } | null)?.description ?? "";
      const fine = /^\S.{29,158}\.$/.test(description) && !seen.has(description);
      seen.add(description);
      return !fine;
    });
    expect(wrong).toEqual([]);
  },
);

test("the versions to install are of the minor version that this will be", () => {
  const minor = /^version = "(\d+\.\d+)\./m.exec(read(repository, "Cargo.toml"))?.[1];
  const named = pages.flatMap((page) => [
    ...read(docs, page).matchAll(
      /jdc-projects\/md-export(?:\/releases\/download\/|@)v(\d+\.\d+)\./g,
    ),
  ]);
  expect(new Set(named.map(([, version]) => version))).toEqual(new Set([minor]));
});

test("the first page shows a picture of its example", () => {
  approve(join(docs, "images/report.png"), readFileSync(join(example, "page-1.png")));
});

test("an include that the website would leave out is an error", () => {
  for (const page of [
    "- a\n\n  ```include\n  file: a\n  ```\n",
    "~~~include\nfile: a\n~~~\n",
    "```include \nfile: a\n```\n\n``` include\nfile: a\n```\n",
    "```include\nfile: README.md\nlines: 1\n```\n",
  ])
    expect(() => withQuotes(page, repository)).toThrow();
  const example = "````md\n```include\nfile: a\n```\n````\n";
  expect(withQuotes(example, repository)).toBe(example);
});

test("the docs of released versions keep the text of their time", () => {
  const versions = join(docs, "../versioned_docs");
  const quoting = pagesIn(versions).filter((page) => {
    const text = read(versions, page);
    return withQuotes(text, repository) !== text;
  });
  expect(quoting).toEqual([]);
});

test.each([
  ["libertinus-serif", "text"],
  ["dejavu-sans-mono", "code"],
  ["arimo", "text"],
  ["noto-color-emoji", "emoji"],
])("the picture of %s is the one that the tests draw", (font, document) => {
  const drawn = readFileSync(join(builtIn, `approved-${font}-${document}.png`));
  approve(join(docs, `images/font-${font}.png`), drawn);
});

/** A folder with all the files of a page. */
const filesOf = (page: string) => {
  const folder = mkdtempSync(join(scratch, "files-"));
  for (const { name, text } of files(page)) {
    mkdirSync(dirname(join(folder, name)), { recursive: true });
    writeFileSync(join(folder, name), text);
  }
  return folder;
};

test.each([
  ["cards", "plugins/examples.md", "cards"],
  ["endpoint", "plugins/examples.md", "api"],
  ["qr", "plugins/qr.md", "poster"],
])("the picture %s is what the page %s draws", (picture, page, document) => {
  const folder = filesOf(page);
  const to = join(folder, "drawn.png");
  const args = ["--config", "md-export.yaml", "convert", `${document}.md`, "-o", to];
  expect(run(args, folder)).toEqual({ code: 0, output: "", log: "" });
  approve(join(docs, `plugins/images/${picture}.png`), readFileSync(to));
});

test.each([
  ["cards", "", "needs a list of cards"],
  ["cards", "- figure: 5\n  text: No label", "needs a text for label"],
  ["cards", "- one", "needs a text for figure"],
  ["endpoint", "method: GET", "needs a text for path"],
  ["endpoint", "GET /users", "needs a text for method"],
  ["endpoint", "{ method: get, path: /, about: All, parameters: [id] }", "needs a line such as"],
  [
    "endpoint",
    "{ method: get, path: /, about: All, answer: { id: 7 } }",
    "needs a text for answer",
  ],
])("the example %s says what is wrong with %j", (name, value, message) => {
  const folder = filesOf("plugins/examples.md");
  writeFileSync(join(folder, "wrong.md"), `\`\`\`${name}\n${value}\n\`\`\`\n`);
  const args = ["--config", "md-export.yaml", "convert", "wrong.md", "-o", "wrong.html"];
  const { code, log } = run(args, folder);
  expect(code).toBe(1);
  expect(log).toContain(`wrong.md: line 1: ${name}: ${message}`);
});

test("the guide to GitHub Actions uploads the files that its config makes", () => {
  const folder = mkdtempSync(join(scratch, "actions-"));
  const all = files("guides/github-actions.md");
  mkdirSync(join(folder, "docs"));
  for (const { name, text } of all)
    if (!name.startsWith(".")) writeFileSync(join(folder, name), text);
  expect(run(["--config", "md-export.yaml"], folder).code).toBe(0);
  const workflows = all.map(({ text }) => text).join("");
  const [, uploaded = ""] = /gh release upload "\$TAG" (\S+)/.exec(workflows) ?? [];
  expect([...new Bun.Glob(uploaded).scanSync(folder)]).toHaveLength(1);
});

test.each([
  ["pdf-with-mermaid", ["convert", "orders.md"]],
  ["word", ["convert", "proposal.md"]],
  ["folder-as-one-pdf", ["run", "book"]],
])("the picture of the guide %s is its document", (name, args) => {
  const folder = mkdtempSync(join(scratch, "guide-"));
  mkdirSync(join(folder, "handbook"));
  for (const { name: file, text } of files(`guides/${name}.md`))
    if (!existsSync(join(folder, file))) writeFileSync(join(folder, file), text);
  // The first page, as a PDF has it.
  const settings = {
    version: 1,
    plugins: { png: { options: { paper: "a5", pages: "separate", scale: 3 } } },
  };
  const path = join(folder, "md-export.yaml");
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the guide's own file
  const own = (existsSync(path) ? Bun.YAML.parse(readFileSync(path, "utf8")) : {}) as {
    jobs?: { book: object };
  };
  const jobs = own.jobs && { book: { ...own.jobs.book, output: "out.png" } };
  writeFileSync(path, JSON.stringify({ ...settings, ...(jobs && { jobs }) }));
  const to = jobs ? [] : ["-o", "out.png"];
  expect(run([...args, ...to, "--config", path], folder)).toEqual({ code: 0, output: "", log: "" });
  approve(join(docs, `guides/images/${name}.png`), readFileSync(join(folder, "out-1.png")));
});

/** Each option and its default, such as `titles.note` for one in a table. */
type Options = { [name: string]: string | number | boolean | Options };
const flat = (options: Options, before = ""): string[][] =>
  Object.entries(options).flatMap(([name, value]) => {
    if (typeof value !== "object") return [[before + name, String(value)]];
    return Object.keys(value).length ? flat(value, `${before}${name}.`) : [[before + name, "{}"]];
  });

test.each(["html", "pdf", "png", "docx", "mermaid", "callouts", "charts", "maths"])(
  "the page on %s lists its options and their defaults",
  (name) => {
    const manifest = read(repository, `plugins/${name}/md-export-plugin.yaml`);
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- our own file
    const { defaults } = Bun.YAML.parse(manifest) as { defaults: Options };
    const rows = read(docs, `plugins/${name}.md`).matchAll(/^\| `([\w.]+)` +\| `([^`]+)` +\|/gm);
    expect([...rows].map(([, option, value]) => [option, value])).toEqual(flat(defaults));
  },
);

test("the page on front matter lists every field that is read", () => {
  const code = read(repository, "crates/md-export-core/src/parse.rs");
  const [, fields = ""] = /^struct FrontMatter \{\n([\s\S]*?)^\}/m.exec(code) ?? [];
  const names = [...fields.matchAll(/^ {4}(\w+):/gm)].map(([, name]) => name);
  expect(names).toContain("title");
  const [table = ""] = /^## Fields\n[\s\S]*?^## /m.exec(read(docs, "front-matter.md")) ?? [];
  expect([...table.matchAll(/^\| `(\w+)` /gm)].map(([, name]) => name)).toEqual(names);
});

test("the config that turns on all plugins names each that is off", () => {
  const [config] = files("plugins/index.md");
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the page's own file
  const { plugins } = Bun.YAML.parse(config?.text ?? "") as { plugins: object };
  const off = run(["plugins", "list"]).output.matchAll(/^(\w+) .* no /gm);
  expect(Object.keys(plugins)).toEqual([...off].map(([, name = ""]) => name).toSorted());
});

/** The help of a command, then that of each command inside it. */
const help = (...command: string[]): Array<{ command: string; text: string }> => {
  const { output } = run([...command, "--help"]);
  const listed = /^Commands:\n((?: .*\n)+)/m.exec(output)?.[1] ?? "";
  const inside = [...listed.matchAll(/^  (\w+)/gm)].map(([, name = ""]) => name);
  return [
    {
      command: ["md-export", ...command].join(" "),
      text: output.replaceAll("md-export.exe", "md-export").replace(/ +$/gm, ""),
    },
    ...inside.filter((name) => name !== "help").flatMap((name) => help(...command, name)),
  ];
};

test("the command reference is what --help says", () => {
  const parts = help().map(
    ({ command, text }) => `## ${command}\n\n\`\`\`text\n${text.trim()}\n\`\`\`\n`,
  );
  const intro =
    "---\ndescription: Every command and option of md-export, as its own help describes them.\n---\n\n# Command reference\n\nWhat `--help` says for each command. [How to use them](../command-line.md) has examples.\n";
  approve(join(docs, "reference/commands.md"), [intro, ...parts].join("\n"));
});

// People forget such lists when they add to what is listed.
test("the specs name every command, and everything at the top of a release", () => {
  const specs = join(repository, "docs/specs");
  const commands = run(["--help"]).output.split("Commands:")[1]?.split("Options:")[0] ?? "";
  const names = [...commands.matchAll(/^ {2}(\w+) /gm)].map(([, name]) => name);
  expect(names).toContain("convert");
  const overview = read(specs, "product/overview.md");
  const isNamed = (name = "") => new RegExp(`\`md-export ${name}\\b`).test(overview);
  expect(names.filter((name) => name !== "help" && !isNamed(name))).toEqual([]);

  const system = read(specs, "architecture/overview.md");
  const release = readdirSync(dirname(program)).map((name) => name.replace(/\.exe$/, ""));
  expect(release).toContain("plugins");
  release.push("licences"); // which only the archives have
  expect(release.filter((name) => !new RegExp(`^${name}(/|$)`, "m").test(system))).toEqual([]);
});
