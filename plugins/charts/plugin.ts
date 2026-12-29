// Draws Vega-Lite's charts, for code blocks marked `vega-lite`.
import {
  answer,
  type Asset,
  isObject,
  type Need,
  type NewNode,
  type Node,
  PlacedError,
  type Problem,
  problemOf,
  readRequest,
  type Replacement,
} from "../shared/messages.ts";
import { pictureColours } from "../shared/colours.ts";
import { jsonMistake, pathFrom } from "../shared/settings.ts";
import { label } from "../shared/text.ts";
import { setNow } from "../shared/clock.ts";
import { type Chart, draw } from "./vega.ts";

const request = await readRequest<"code", { config: Record<string, unknown> }>();
const { options, date, nodes, design, files = {} } = request;
const colours = pictureColours(design);
setNow(Date.parse(date));
const needs = new Map<string, Need>();

const parse = (text: string, first: number): Chart => {
  let chart: unknown;
  try {
    chart = JSON.parse(text);
  } catch (error) {
    const { message, line } = jsonMistake(text, error);
    throw new PlacedError(message, { line: line && first + line });
  }
  if (!isObject(chart) || Array.isArray(chart))
    throw new Error('must be a chart, such as { "data": …, "mark": "bar", "encoding": … }');
  return chart;
};

/** Gives the text of the data files that `node` names, or notes that they are needed. */
const reader = (node: Node) => (url: string) => {
  if (/^[\w+.-]{2,}:|^\/\//.test(url)) throw new Error(`${url} is not a file on this computer`);
  if (url.includes("\\")) throw new Error("folders in `url` are separated by /");
  const path = pathFrom(node.data?.file, url);
  const file = files[path];
  if (file?.error) throw new Error(`${path}: ${file.error}`);
  if (!file) needs.set(path, { path, as: "text" });
  return file?.text ?? "";
};

const describe = ({ description, title }: Chart, labels: string) => {
  const heading = [(isObject(title) ? title.text : undefined) ?? title].flat().join(" ");
  return [description, heading, labels].find(
    (text): text is string => typeof text === "string" && text.trim() !== "",
  );
};

const replacements: Replacement[] = [];
const assets: Record<string, Asset> = {};
const errors: Problem[] = [];
const warnings: Problem[] = [];
for (const { id, node } of nodes) {
  const first = node.position?.start.line ?? 1;
  console.error(`chart on line ${first}`); // shown if md-export has to stop this, or it crashes
  try {
    const chart = parse(node.value, first);
    const drawn = await draw(chart, options.config, reader(node), colours);
    const labelled = label(drawn.svg);
    const data = Buffer.from(labelled.svg).toString("base64");
    assets[id] = { type: "image/svg+xml", data };
    const alt = describe(chart, labelled.alt);
    const image: NewNode = { type: "image", url: `asset:${id}`, alt };
    replacements.push({ id, nodes: [{ type: "paragraph", children: [image] }] });
    warnings.push(...drawn.warnings.map((message): Problem => ({ id, message })));
  } catch (error) {
    errors.push(problemOf(id, error));
  }
}
// Without its data, a chart may have had errors of its own.
await answer(
  needs.size
    ? { contract: 1, needs: [...needs.values()] }
    : { contract: 1, replacements, assets, errors, warnings },
);
