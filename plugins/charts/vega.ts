// Sets Vega-Lite up to draw without a browser, the network, or running code from a document.
import "../shared/clock.ts"; // first, as Vega keeps the clock that it finds
import type { Loader, LoggerInterface, Scene, View } from "vega";
import { expressionInterpreter } from "vega-interpreter";
import type { TopLevelSpec } from "vega-lite";
import { forXml } from "../shared/characters.ts";
import { mix } from "../shared/colours.ts";
import { isObject, messageOf, type PictureColours } from "../shared/messages.ts";
import { width } from "../shared/text.ts";

/** Text on a chart, as Vega measures it. */
type Text = {
  font?: string;
  fontSize?: number;
  fontStyle?: string;
  fontWeight?: string | number;
};
declare global {
  var vega: typeof import("vega") & {
    // These lack types of its own.
    randomLCG(seed: number): () => number;
    setRandom(random: () => number): void;
    textMetrics: { width(item: Text & { limit?: number }, text: TextLine): number };
  };
  var vegaLite: typeof import("vega-lite");
}
/** One of the lines of a text. */
type TextLine = string | number | boolean | Date | null | undefined;
/** What a document says, which nothing has checked. */
export type Chart = Record<string, unknown>;

// Not imported, as they are scripts that Bun would first have to translate.
for (const name of ["vega", "vega-lite"])
  // oxlint-disable-next-line eslint/no-eval -- the library's own file, which comes with the plugin
  (0, eval)(await Bun.file(`${import.meta.dir}/${name}.min.js`).text());
export const { vega, vegaLite } = globalThis;

vega.textMetrics.width = (item, text) => {
  const size = item.fontSize ?? 11;
  const isBold = item.fontWeight === "bold" || Number(item.fontWeight) >= 600;
  const isItalic = item.fontStyle === "italic";
  const full = size * width(String(text ?? ""), item.font ?? "sans-serif", false, isBold, isItalic);
  // What is longer is cut when it is drawn, so it takes no more room than that.
  return item.limit ? Math.min(full, item.limit) : full;
};

const MARKS = [
  ...["arc", "area", "bar", "boxplot", "circle", "errorband", "errorbar", "geoshape", "line"],
  ...["point", "rect", "rule", "square", "text", "tick", "trail"],
];

const MOST_ROWS = 1_000_000; // that a chart may make up
const MOST_MARKS = 100_000; // each is a shape in the PDF
const MOST_PIXELS = 10_000; // across or down

/** Vega-Lite's own errors for these say nothing, or do not come. */
const check = (chart: unknown) => {
  if (!isObject(chart)) return;
  const { mark, data, width, height } = chart;
  const type = isObject(mark) ? mark.type : mark;
  if (type === "image") throw new Error("images in charts are not supported");
  if (mark !== undefined && !(typeof type === "string" && MARKS.includes(type)))
    throw new Error(`unknown mark ${JSON.stringify(type)}; expected one of: ${MARKS.join(", ")}`);
  for (const [name, size] of Object.entries({ width, height }))
    if (typeof size === "number" && size <= 0) throw new Error(`${name} must be more than 0`);
  const sequence = isObject(data) && isObject(data.sequence) ? data.sequence : {};
  const { start = 0, stop, step = 1 } = sequence;
  if (Math.abs((Number(stop) - Number(start)) / Number(step)) > MOST_ROWS)
    throw new Error("`sequence` makes more than a million rows");
  for (const inside of ["layer", "concat", "hconcat", "vconcat"]) {
    const charts = chart[inside];
    if (Array.isArray(charts)) charts.forEach(check);
  }
  check(chart.spec);
};

type Marks = { items?: readonly Marks[] };
const countMarks = ({ items = [] }: Marks): number =>
  items.reduce((sum, item) => sum + (item.items ? countMarks(item) : 1), 0);

const checkSize = async (view: View) => {
  await view.runAsync();
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- its types leave out `root`
  const { root } = view.scenegraph() as Scene & { root: Scene };
  if (countMarks(root) > MOST_MARKS)
    throw new Error("has more than 100,000 marks; show fewer, such as with `aggregate` or `bin`");
  const { bounds } = root;
  const size = Math.max(bounds.x2 - bounds.x1, bounds.y2 - bounds.y1);
  if (size > MOST_PIXELS) throw new Error("is more than 10,000 pixels wide or high");
};

/** Makes Vega's warnings clearer. Those about data that it cannot read become errors. */
const explain = (message: string): { error?: string; warning?: string } => {
  const [, url, why] =
    /^(?:Loading|Data ingestion) failed (\S+) (?:\w*Error: )?(.*)/s.exec(message) ?? [];
  if (url) return { error: `${url} cannot be read: ${why?.replace("JSON Parse error: ", "")}` };
  const [, field] = /^Infinite extent for field "(.*?)(?:_start|_end)?"/.exec(message) ?? [];
  if (field) return { warning: `there is nothing to draw for "${field}": does the data have it?` };
  return { warning: message };
};

/** Whether something in a chart is so thin that a pale colour would be hard to see. */
const hasThin = (chart: unknown): boolean => {
  if (Array.isArray(chart)) return chart.some(hasThin);
  if (!isObject(chart)) return false;
  const { mark, layer, concat, hconcat, vconcat, spec } = chart;
  const type = isObject(mark) ? mark.type : mark;
  return (
    ["line", "trail", "point", "circle", "square", "rule", "tick"].includes(String(type)) ||
    [layer, concat, hconcat, vconcat, spec].some(hasThin)
  );
};

/** Vega-Lite's configuration for the colours of a design. */
const configOf = ({ series, main, text, quiet }: PictureColours, isThin: boolean) => {
  const colours = series.map((one) => (isThin ? one.clear : one.colour));
  const { colour } = main;
  const steps = [
    mix(colour, "#ffffff", 0.88),
    mix(colour, "#ffffff", 0.35),
    mix(colour, "#000000", 0.3),
  ];
  const grid = mix(quiet, "#ffffff", 0.75); // lighter than some designs have lines
  return {
    mark: { color: colours[0] },
    text: { color: text },
    rule: { color: text },
    // Weaker than what a chart sets for its axes, legend or title, or in `style` itself.
    style: {
      "guide-label": { fill: quiet },
      "guide-title": { fill: text },
      "group-title": { fill: text },
      "group-subtitle": { fill: quiet },
    },
    axis: { domainColor: quiet, tickColor: quiet, gridColor: grid },
    view: { stroke: grid },
    range: {
      category: colours,
      // As a scheme, which has as many steps as there are values. Plain lists start again after the last.
      ordinal: { scheme: steps },
      ramp: { scheme: steps },
      heatmap: { scheme: steps },
    },
  };
};

/** Gives the SVG and Vega's warnings. `read` gives the text of a data file. */
export const draw = async (
  chart: Chart,
  config: Record<string, unknown>,
  read: (url: string) => string,
  colours?: PictureColours | null,
) => {
  check(chart);
  vega.setRandom(vega.randomLCG(1)); // the same for each chart, each time
  const warnings = new Set<string>();
  const errors: string[] = [];
  const logger: LoggerInterface = {
    level: () => logger,
    error: (...parts: unknown[]) => (errors.push(parts.join(" ")), logger),
    warn: (...parts: unknown[]) => {
      const { error, warning } = explain(parts.join(" "));
      if (error) errors.push(error);
      else if (warning !== undefined) warnings.add(warning);
      return logger;
    },
    info: () => logger,
    debug: () => logger,
  };
  const loader = {
    // Vega only logs that loading failed.
    load: async (url: string) => {
      try {
        return read(url);
      } catch (error) {
        errors.unshift(messageOf(error));
        throw error;
      }
    },
    // Links and images lead nowhere. Vega crashes if this fails.
    sanitize: async (_: string, { context }: { context: string }) => {
      if (context === "image") errors.push("images in charts are not supported");
      return {};
    },
  };
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- Vega-Lite says what is wrong with it
  const { spec } = vegaLite.compile(chart as unknown as TopLevelSpec, {
    config: colours ? vega.mergeConfig(configOf(colours, hasThin(chart)), config) : config,
    logger,
  });
  const view = new vega.View(vega.parse(spec, undefined, { ast: true }), {
    expr: expressionInterpreter, // the usual way makes JavaScript of what the document says
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- it uses no more of one here
    loader: loader as Loader,
    logger,
    renderer: "none",
  });
  await checkSize(view);
  if (errors.length) throw new Error(errors[0]);
  const drawn = await view.toSVG();
  // Data may have characters that no SVG can.
  const svg = forXml(drawn, "\ufffd");
  view.finalize();
  if (errors.length) throw new Error(errors[0]);
  return { svg, warnings: [...warnings] };
};
