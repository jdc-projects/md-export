// Draws Vega-Lite's charts, for code blocks marked `vega-lite`.
import { jsonMistake, pathFrom } from "../shared/settings.js";
import { setNow } from "./clock.js";
import { draw } from "./vega.js";
const { label } = require("../shared/text.node");

const { options, date, nodes, files = {} } = await Bun.stdin.json();
setNow(Date.parse(date));
const needs = new Map();

const parse = (text, first) => {
  let chart;
  try {
    chart = JSON.parse(text);
  } catch (error) {
    const { message, line } = jsonMistake(text, error);
    throw Object.assign(new Error(message), { place: { line: line && first + line } });
  }
  if (!chart || typeof chart !== "object" || Array.isArray(chart))
    throw new Error('must be a chart, such as { "data": …, "mark": "bar", "encoding": … }');
  return chart;
};

/** Gives the text of the data files that `node` names, or notes that they are needed. */
const reader = (node) => (url) => {
  if (/^[\w+.-]{2,}:|^\/\//.test(url)) throw new Error(`${url} is not a file on this computer`);
  if (url.includes("\\")) throw new Error("folders in `url` are separated by /");
  const path = pathFrom(node.data?.file, url);
  const file = files[path];
  if (file?.error) throw new Error(`${path}: ${file.error}`);
  if (!file) needs.set(path, { path, as: "text" });
  return file?.text ?? "";
};

const describe = ({ description, title }, labels) => {
  const heading = [title?.text ?? title].flat().join(" ");
  return [description, heading, labels].find((text) => typeof text === "string" && text.trim());
};

const response = { contract: 1, replacements: [], assets: {}, errors: [], warnings: [] };
for (const { id, node } of nodes) {
  const first = node.position?.start.line ?? 1;
  console.error(`chart on line ${first}`); // shown if md-export has to stop this, or it crashes
  try {
    const chart = parse(node.value, first);
    const { svg, warnings } = await draw(chart, options.config, reader(node));
    const labelled = label(svg);
    const data = Buffer.from(labelled.svg).toString("base64");
    response.assets[id] = { type: "image/svg+xml", data };
    const image = { type: "image", url: `asset:${id}`, alt: describe(chart, labelled.alt) };
    response.replacements.push({ id, nodes: [{ type: "paragraph", children: [image] }] });
    response.warnings.push(...warnings.map((message) => ({ id, message })));
  } catch (error) {
    response.errors.push({ id, message: String(error?.message ?? error), ...error?.place });
  }
}
// Without its data, a chart may have had errors of its own.
const answer = needs.size ? { contract: 1, needs: [...needs.values()] } : response;
await Bun.write(Bun.stdout, JSON.stringify(answer));
