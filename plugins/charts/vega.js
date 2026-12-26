// Sets Vega-Lite up to draw without a browser, the network, or running code from a document.
import "./clock.js"; // first, as Vega keeps the clock that it finds
import { expressionInterpreter } from "vega-interpreter";
const { width } = require("../shared/text.node");

// Not imported, as they are scripts that Bun would first have to translate.
for (const name of ["vega", "vega-lite"])
  (0, eval)(await Bun.file(`${import.meta.dir}/${name}.min.js`).text());
const { vega, vegaLite } = globalThis;

vega.textMetrics.width = (item, text) => {
  const size = item.fontSize ?? 11;
  const isBold = item.fontWeight === "bold" || item.fontWeight >= 600;
  const isItalic = item.fontStyle === "italic";
  return size * width(String(text ?? ""), item.font ?? "sans-serif", false, isBold, isItalic);
};

const MARKS = [
  ...["arc", "area", "bar", "boxplot", "circle", "errorband", "errorbar", "geoshape", "line"],
  ...["point", "rect", "rule", "square", "text", "tick", "trail"],
];

const MOST_ROWS = 1_000_000; // that a chart may make up
const MOST_MARKS = 100_000; // each is a shape in the PDF
const MOST_PIXELS = 10_000; // across or down

/** Vega-Lite's own errors for these say nothing, or do not come. */
const check = (chart) => {
  if (!chart || typeof chart !== "object") return;
  const { mark, data, width, height } = chart;
  const type = typeof mark === "object" ? mark?.type : mark;
  if (type === "image") throw new Error("images in charts are not supported");
  if (mark !== undefined && !MARKS.includes(type))
    throw new Error(`unknown mark ${JSON.stringify(type)}; expected one of: ${MARKS.join(", ")}`);
  for (const [name, size] of Object.entries({ width, height }))
    if (typeof size === "number" && size <= 0) throw new Error(`${name} must be more than 0`);
  const { start = 0, stop, step = 1 } = data?.sequence ?? {};
  if (Math.abs((stop - start) / step) > MOST_ROWS)
    throw new Error("`sequence` makes more than a million rows");
  for (const inside of ["layer", "concat", "hconcat", "vconcat"])
    if (Array.isArray(chart[inside])) chart[inside].forEach(check);
  check(chart.spec);
};

const countMarks = ({ items = [] }) =>
  items.reduce((sum, item) => sum + (item.items ? countMarks(item) : 1), 0);

const checkSize = async (view) => {
  await view.runAsync();
  const { root } = view.scenegraph();
  if (countMarks(root) > MOST_MARKS)
    throw new Error("has more than 100,000 marks; show fewer, such as with `aggregate` or `bin`");
  const { bounds } = root;
  const size = Math.max(bounds.x2 - bounds.x1, bounds.y2 - bounds.y1);
  if (size > MOST_PIXELS) throw new Error("is more than 10,000 pixels wide or high");
};

/** Makes Vega's warnings clearer. Those about data that it cannot read become errors. */
const explain = (message) => {
  const [, url, why] =
    /^(?:Loading|Data ingestion) failed (\S+) (?:\w*Error: )?(.*)/s.exec(message) ?? [];
  if (url) return { error: `${url} cannot be read: ${why.replace("JSON Parse error: ", "")}` };
  const [, field] = /^Infinite extent for field "(.*?)(?:_start|_end)?"/.exec(message) ?? [];
  if (field) return { warning: `there is nothing to draw for "${field}": does the data have it?` };
  return { warning: message };
};

/** Gives the SVG and Vega's warnings. `read` gives the text of a data file. */
export const draw = async (chart, config, read) => {
  check(chart);
  vega.setRandom(vega.randomLCG(1)); // the same for each chart, each time
  const warnings = new Set();
  const errors = [];
  const logger = {
    level: () => logger,
    error: (...parts) => (errors.push(parts.join(" ")), logger),
    warn: (...parts) => {
      const { error, warning } = explain(parts.join(" "));
      if (error) errors.push(error);
      else warnings.add(warning);
      return logger;
    },
    info: () => logger,
    debug: () => logger,
  };
  const loader = {
    // Vega only logs that loading failed.
    load: async (url) => {
      try {
        return read(url);
      } catch (error) {
        errors.unshift(error.message);
        throw error;
      }
    },
    // Links and images lead nowhere. Vega crashes if this fails.
    sanitize: async (_, { context }) => {
      if (context === "image") errors.push("images in charts are not supported");
      return {};
    },
  };
  const { spec } = vegaLite.compile(chart, { config, logger });
  const view = new vega.View(vega.parse(spec, null, { ast: true }), {
    expr: expressionInterpreter, // the usual way makes JavaScript of what the document says
    loader,
    logger,
    renderer: "none",
  });
  await checkSize(view);
  if (errors.length) throw new Error(errors[0]);
  const drawn = await view.toSVG();
  // Data may have characters that no SVG can.
  const svg = drawn.toWellFormed().replace(/[\0-\x08\v\f\x0e-\x1f\ufffe\uffff]/g, "\ufffd");
  view.finalize();
  if (errors.length) throw new Error(errors[0]);
  return { svg, warnings: [...warnings] };
};
