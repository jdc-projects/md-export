// Checks the job that makes one document of these pages, which every release has.
import { expect, test } from "bun:test";
import { join } from "node:path";
import sidebars from "../sidebars.js";

const { jobs, plugins } = Bun.YAML.parse(
  await Bun.file(join(import.meta.dir, "../../md-export.yaml")).text(),
);

const pages = (item) => {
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
