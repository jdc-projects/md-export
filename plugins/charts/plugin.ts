// Draws Vega-Lite's charts, for code blocks marked `vega-lite`.
import {
  type Asset,
  isObject,
  type Node,
  PlacedError,
  type Problem,
  problemOf,
  type Replacement,
  serve,
} from "../shared/messages.ts";
import { Files } from "../shared/files.ts";
import { addPicture } from "../shared/pictures.ts";
import { jsonMistake, pathFrom } from "../shared/settings.ts";
import { label } from "../shared/text.ts";
import { setNow } from "../shared/clock.ts";
import { type Chart, draw, vega } from "./vega.ts";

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
const reader = (node: Node, files: Files) => (url: string) => {
  if (/^[\w+.-]{2,}:|^\/\//.test(url)) throw new Error(`${url} is not a file on this computer`);
  if (url.includes("\\")) throw new Error("folders in `url` are separated by /");
  return files.read(pathFrom(node.data?.file, url), "text") ?? "";
};

const describe = ({ description, title }: Chart, labels: string) => {
  const words = isObject(title) && !Array.isArray(title) ? (title.text ?? title.subtitle) : title;
  const heading = [words].flat().join(" ");
  return [description, heading, labels].find(
    (text): text is string => typeof text === "string" && text.trim() !== "",
  );
};

void serve<"code", { config: Record<string, unknown> }>(async (request) => {
  const { options, date, nodes, design } = request;
  const files = new Files(request.files);
  setNow(Date.parse(date));
  vega.resetSVGDefIds();
  const replacements: Replacement[] = [];
  const assets: Record<string, Asset> = {};
  const errors: Problem[] = [];
  const warnings: Problem[] = [];
  for (const { id, node } of nodes) {
    const first = node.position?.start.line ?? 1;
    console.error(`chart on line ${first}`); // shown if md-export has to stop this, or it crashes
    try {
      const chart = parse(node.value, first);
      const drawn = await draw(chart, options.config, reader(node, files), design?.pictures);
      const labelled = label(drawn.svg);
      const alt = describe(chart, labelled.alt);
      const image = addPicture(assets, id, { svg: labelled.svg, alt });
      replacements.push({ id, nodes: [{ type: "paragraph", children: [image] }] });
      warnings.push(...drawn.warnings.map((message): Problem => ({ id, message })));
    } catch (error) {
      errors.push(problemOf(id, error));
    }
  }
  return files.answer({ contract: 1, replacements, assets, errors, warnings });
});
