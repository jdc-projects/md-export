// Checks the job that makes one document of these pages, which every release has.
import { expect, test } from "bun:test";
import { join } from "node:path";
import sidebars from "../sidebars.ts";

type Job = { files: string[]; strict: boolean };
// oxlint-disable-next-line typescript/no-unsafe-type-assertion -- our own file
const { jobs, plugins } = Bun.YAML.parse(
  await Bun.file(join(import.meta.dir, "../../md-export.yaml")).text(),
) as { jobs: { website: Job; design: Job }; plugins?: unknown };

type Item = string | { link?: { type: string; id?: string }; items: Item[] };
const pages = (item: Item): string[] => {
  if (typeof item === "string") return [item];
  return [item.link?.id ?? [], item.items.flatMap(pages)].flat();
};

test("it has every page, in the order of the menu", () => {
  const files = sidebars.docs.flatMap(pages).map((page) => `website/docs/${page}.md`);
  expect(jobs.website.files).toEqual(files);
});

test("a warning fails it, and it needs no trust", () => {
  expect(jobs.website.strict).toBe(true);
  expect(jobs.design.strict).toBe(true);
  expect(plugins).toBeUndefined();
});

test("it has the colours of the website", async () => {
  const text = (path: string) => Bun.file(join(import.meta.dir, "..", path)).text();
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- our own file
  const design = Bun.YAML.parse(await text("design/design.yaml")) as {
    primary: unknown;
    text: unknown;
    colours: { quiet: { light: string }; line: { light: string } };
  };
  /** The values of a variable in a style sheet, of which the first is for light and the second for dark. */
  const values = (css: string, name: string) =>
    [...css.matchAll(new RegExp(`${name}: (#\\w+);`, "g"))].map(([, value = ""]) => value);
  const [light, dark] = values(await text("src/css/custom.css"), "--ifm-color-primary");
  expect(design.primary).toEqual({ light, dark });
  const theme = await text("node_modules/infima/dist/css/default/default.css");
  expect(design.text).toEqual({
    light: values(theme, "--ifm-color-gray-900")[0],
    dark: values(theme, "--ifm-color-content")[0],
  });
  expect(design.colours.quiet.light).toBe(values(theme, "--ifm-color-content-secondary")[0] ?? "");
  expect(design.colours.line.light).toBe(values(theme, "--ifm-color-gray-300")[0] ?? "");
});
