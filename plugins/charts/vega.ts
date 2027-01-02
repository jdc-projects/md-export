// Sets Vega-Lite up to draw without a browser, the network, or running code from a document.
import "../shared/clock.ts"; // first, as Vega keeps the clock that it finds
import * as library from "vega";
import type { Loader, LoggerInterface, Scene, View } from "vega";
import { expressionInterpreter } from "vega-interpreter";
import * as vegaLite from "vega-lite";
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
/** With what its types lack. */
type Vega = typeof import("vega") & {
  randomLCG(seed: number): () => number;
  setRandom(random: () => number): void;
  textMetrics: { width(item: Text & { limit?: number }, text: TextLine): number };
};
/** One of the lines of a text. */
type TextLine = string | number | boolean | Date | null | undefined;
/** What a document says, which nothing has checked. */
export type Chart = Record<string, unknown>;

// oxlint-disable-next-line typescript/no-unsafe-type-assertion -- these are there
export const vega = library as Vega;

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
  if (mark !== undefined && !MARKS.some((known) => known === type))
    throw new Error(`unknown mark ${JSON.stringify(type)}; expected one of: ${MARKS.join(", ")}`);
  for (const [name, size] of Object.entries({ width, height }))
    if (typeof size === "number" && size <= 0) throw new Error(`${name} must be more than 0`);
  const sequence = isObject(data) && isObject(data.sequence) ? data.sequence : {};
  const { start, stop, step = 1 } = sequence;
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
const explain = (message: string): { error?: string; empty?: string; warning?: string } => {
  const [, url, why] =
    /^(?:Loading|Data ingestion) failed (\S+) (?:\w*Error: )?(.*)/s.exec(message) ?? [];
  if (url) return { error: `${url} cannot be read: ${why?.replace("JSON Parse error: ", "")}` };
  const [, field] = /^Infinite extent for field "(.*?)(?:_start|_end)?"/.exec(message) ?? [];
  if (field) return { empty: field };
  return { warning: message };
};

const NOT_THERE =
  "the data lacks something that the chart reads, such as the `a` in `datum.a.b`, or has it in another form";

const LOWER_BOX = "lower_box_";
/** What Vega-Lite makes of a field for a box plot. */
const OF_BOX = /^(?:lower|mid|upper)_(?:box|whisker)_/;

/** The fields that nothing is drawn for. Vega also names that of a box plot if only its outliers are missing. */
const missing = (empty: Set<string>, spec: unknown) => {
  const all = JSON.stringify(spec);
  const hasBox = (field: string) =>
    all.includes(JSON.stringify(LOWER_BOX + field)) && !empty.has(LOWER_BOX + field);
  return [...empty].filter((field) => !OF_BOX.test(field) && !hasBox(field));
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
  const empty = new Set<string>();
  const errors: string[] = [];
  const logger: LoggerInterface = {
    level: () => logger,
    error: (...parts: unknown[]) => {
      // JavaScript's own words for this are about the code of Vega.
      const isUnreadable = parts[0] instanceof TypeError;
      errors.push(isUnreadable ? NOT_THERE : parts.join(" "));
      return logger;
    },
    warn: (...parts: unknown[]) => {
      const found = explain(parts.join(" "));
      if (found.error) errors.push(found.error);
      if (found.empty) empty.add(found.empty);
      if (found.warning) warnings.add(found.warning);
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
  // It may not be able to draw what it has found a mistake in.
  if (errors.length) throw new Error(errors[0]);
  const drawn = await view.toSVG();
  // Data may have characters that no SVG can.
  const svg = forXml(drawn, "\ufffd");
  view.finalize();
  if (errors.length) throw new Error(errors[0]);
  for (const field of missing(empty, spec))
    warnings.add(`there is nothing to draw for "${field}": does the data have it?`);
  return { svg, warnings: [...warnings] };
};
