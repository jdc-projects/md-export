// Opens pages in a browser, takes pictures of them, and looks for what is wrong with any page: `browser.mjs <folder>`, in which
// `pages.json` lists them. Prints what it finds as JSON, by the name of the view.
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";

import { chromium } from "playwright-core";

const folder = process.argv[2];
const views = JSON.parse(fs.readFileSync(path.join(folder, "pages.json"), "utf8"));
const axe = fs.readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");

/** Runs in the page. */
const mistakes = async () => {
  const found = [];
  const wide = document.scrollingElement.scrollWidth;
  if (wide > innerWidth)
    found.push(`the page is ${wide} pixels wide, and the window ${innerWidth}`);

  // The middle of each line of each text, as lines may be closer than the height of a font.
  const lines = [];
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = node.data.trim();
    if (
      !text ||
      !node.parentElement.checkVisibility({ visibilityProperty: true, opacityProperty: true })
    )
      continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    const scrolls = [];
    for (let at = node.parentElement; at; at = at.parentElement)
      if (getComputedStyle(at).overflowX !== "visible") scrolls.push(at.getBoundingClientRect());
    for (const { left: start, right: end, top, height } of range.getClientRects()) {
      // Only what is not scrolled away.
      const left = Math.max(start, ...scrolls.map((box) => box.left));
      const right = Math.min(end, ...scrolls.map((box) => box.right));
      if (right - left < 2 || height < 2) continue;
      lines.push({
        text,
        left: left + 1,
        right: right - 1,
        top: top + height * 0.35,
        bottom: top + height * 0.65,
      });
    }
  }
  lines.sort((a, b) => a.top - b.top);
  lines.forEach((line, index) => {
    for (const other of lines.slice(index + 1)) {
      if (other.top >= line.bottom) break;
      if (other.left < line.right && line.left < other.right)
        found.push(`${JSON.stringify(line.text)} is on ${JSON.stringify(other.text)}`);
    }
  });

  // A caption is closer to what it is of than to what comes next.
  const edge = (node, side) => {
    const picture = node.querySelector("img");
    return (picture ?? node).getBoundingClientRect()[side];
  };
  for (const caption of document.querySelectorAll("figcaption:last-child")) {
    const next = caption.parentElement.nextElementSibling;
    const range = document.createRange();
    range.selectNodeContents(caption);
    const { top, bottom } = range.getBoundingClientRect();
    const above = top - edge(caption.previousElementSibling, "bottom");
    if (above < 0 || (next && above >= edge(next, "top") - bottom))
      found.push(`${JSON.stringify(caption.textContent)} is too far from what it is of`);
  }

  const { violations } = await axe.run(document, {
    resultTypes: ["violations"],
    runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"],
  });
  for (const { id, nodes } of violations)
    for (const node of nodes)
      found.push(`${id}: ${node.html.slice(0, 200)}: ${node.failureSummary}`);
  return found;
};

/** In a virtual machine on a Mac, one start in four gives a browser in which every page crashes. */
const start = async (tries = 10) => {
  const browser = await chromium.launch();
  try {
    await (await browser.newPage()).close();
    return browser;
  } catch (error) {
    await browser.close();
    if (tries === 1) throw error;
    return start(tries - 1);
  }
};

const browser = await start();
const all = {};
const queue = [...views];
const work = async () => {
  for (let view = queue.shift(); view; view = queue.shift()) {
    const { name, page: file, width, dark, picture, printed } = view;
    const context = await browser.newContext({
      viewport: { width, height: 800 },
      colorScheme: dark ? "dark" : "light",
      reducedMotion: "reduce",
      bypassCSP: true, // for axe, as our pages let nothing run
    });
    const page = await context.newPage();
    const said = [];
    page.on("console", (message) => said.push(message.text()));
    await page.goto(`file://${path.resolve(folder, file)}`);
    await page.evaluate(() => document.fonts.ready);
    if (picture) await page.screenshot({ path: path.join(folder, picture), fullPage: true });
    if (printed) await page.pdf({ path: path.join(folder, printed) });
    await page.evaluate(axe);
    all[name] = [...said, ...(await page.evaluate(mistakes))];
    await context.close();
  }
};
await Promise.all(Array.from({ length: 4 }, work));
await browser.close();
console.log(JSON.stringify(all));
