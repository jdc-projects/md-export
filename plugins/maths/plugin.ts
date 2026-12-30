// Draws formulas as SVG with MathJax.
import MathJax, { type Part } from "mathjax";
import {
  answer,
  type Asset,
  type NewNode,
  type Problem,
  problemOf,
  readRequest,
  type Replacement,
} from "../shared/messages.ts";
import { bounds, clean, EM, MOST_EMS, needed, viewBoxOf } from "./svg.ts";

type Type = "inlineMath" | "math";
const { options, nodes } = await readRequest<Type, { macros: Record<string, unknown> }>();
const errors: Problem[] = Object.entries(options.macros)
  .filter(([, macro]) => {
    const [text, count = 0, first = ""] = [macro].flat();
    return typeof text !== "string" || !Number.isInteger(count) || typeof first !== "string";
  })
  .map(([name]): Problem => ({
    option: `macros.${name}`,
    message:
      "must be text, or a list of the text, how many arguments it takes, and the default of the first",
  }));

// A formula can load these with \require, or by using them, and no others.
const ALLOWED = [
  ...["amscd", "boldsymbol", "braket", "bussproofs", "cancel", "cases", "centernot", "color"],
  ...["empheq", "enclose", "extpfeil", "gensymb", "mathtools", "mhchem", "textcomp", "unicode"],
  ...["units", "upgreek", "verb"],
];
// MathJax does not load these by itself when it meets one of their commands.
const LOADED = [
  "cases",
  "centernot",
  "empheq",
  "gensymb",
  "mathtools",
  "textcomp",
  "units",
  "upgreek",
];

const setUp = () =>
  MathJax.init({
    loader: { load: ["input/tex", "output/svg", ...LOADED.map((name) => `[tex]/${name}`)] },
    tex: {
      packages: { "[+]": LOADED, "[-]": ["noundefined"] }, // which would draw an unknown command in red
      require: {
        defaultAllow: false,
        allow: {
          base: false,
          "all-packages": false,
          ...Object.fromEntries(ALLOWED.map((name) => [name, true])),
        },
      },
      autoload: { action: [], bbox: [], html: [], texhtml: [] },
      macros: options.macros,
      ignoreDuplicateLabels: true, // files that a document includes may use the same ones; the last counts
      formatError: (_: unknown, error: unknown) => {
        throw error;
      },
    },
    // In paths, not text, and in one piece, not one for each place where a line could break.
    svg: { fontCache: "none", linebreaks: { inline: false } },
  });

/** Refuses what MathJax would draw wrongly, or take all the memory for. */
const check = ({ type, value }: { type: Type; value: string }) => {
  if (!value.trim()) throw new Error("is empty");
  if (value.length > 10_000) throw new Error("is longer than 10,000 characters");
  if (/\\mmlToken/.test(value)) throw new Error("\\mmlToken is not allowed"); // it can make links and load images
  if (/(\*|at\*?\})\s*\{\s*\d{4,}/.test(value)) throw new Error("has too many columns");
  if (type === "inlineMath" && /\\tag\b/.test(value))
    throw new Error("\\tag needs a formula of its own, between lines of $$");
};

/** Makes an SVG that stands alone of MathJax's, which needs its style sheet and the width of a page. */
const finish = (svg: Part, type: Type): Asset => {
  const adaptor = MathJax.startup.adaptor;
  let scale = 1;
  if (adaptor.getAttribute(svg, "width") === "100%") {
    if (type === "inlineMath")
      throw new Error("\\\\ needs a formula of its own, between lines of $$");
    // A formula with a tag. It is drawn in pixels, with the tag against the right edge of whatever width it has.
    const child = adaptor.firstChild(svg);
    const transform = child && adaptor.getAttribute(child, "transform");
    scale = Number(needed(/scale\(([\d.]+)/.exec(transform ?? "")?.[1], "scale"));
    const viewBox = adaptor.getAttribute(svg, "data-mjx-viewBox");
    adaptor.setAttribute(svg, "viewBox", needed(viewBox, "data-mjx-viewBox"));
  }
  const [left, top, width, height] = viewBoxOf(svg, adaptor);
  // The top of a formula with a tag is at 0, and that of others above the baseline, which is at 0.
  const offset = scale === 1 ? 0 : top;
  const page = {
    left: left * scale,
    top: (top - offset) * scale,
    right: (left + width) * scale,
    bottom: (top - offset) * scale + height * scale,
  };
  adaptor.setAttribute(
    svg,
    "viewBox",
    [page.left, page.top, width * scale, height * scale].join(" "),
  );

  clean(svg, adaptor);
  // What goes outside its own box, such as with \smash or \mathclap, would be cut off.
  const drawn = bounds(svg, adaptor);
  const slack = 20 * scale; // most letters go a little over
  const box = {
    left: drawn.left < page.left - slack ? drawn.left : page.left,
    top: drawn.top < page.top - slack ? drawn.top : page.top,
    right: drawn.right > page.right + slack ? drawn.right : page.right,
    bottom: drawn.bottom > page.bottom + slack ? drawn.bottom : page.bottom,
  };
  const wide = (box.right - box.left) / scale / EM;
  const tall = (box.bottom - box.top) / scale / EM;
  if (!(wide < MOST_EMS && tall < MOST_EMS)) throw new Error("is too large to draw");

  for (const part of adaptor.tags(svg, "svg")) adaptor.setAttribute(part, "overflow", "visible");
  // Parts of a formula with a tag are placed by the size of the picture, so that cannot change.
  const inner = adaptor
    .childNodes(svg)
    .map((child) => adaptor.serializeXML(child))
    .join("");
  const size = (side: number) => side * scale * EM;
  const xmlns = 'xmlns="http://www.w3.org/2000/svg"';
  const view = (box: number[]) => `viewBox="${box.join(" ")}"`;
  const nested = [page.left, page.top, page.right - page.left, page.bottom - page.top];
  const [x, y, w, h] = nested;
  const text = `<svg ${xmlns} width="${wide * 16}" height="${tall * 16}" ${view([box.left, box.top, size(wide), size(tall)])}><svg x="${x}" y="${y}" width="${w}" height="${h}" ${view(nested)} overflow="visible">${inner}</svg></svg>`;
  if (/[^\t\n\r\x20-\ud7ff\ue000-\ufffd\u{10000}-\u{10ffff}]/u.test(text))
    throw new Error("has a character that no font can have");
  const depth = box.bottom / scale / EM + offset / EM;
  return {
    type: "image/svg+xml",
    data: Buffer.from(text).toString("base64"),
    inline: { height: tall, depth },
  };
};

const draw = async (node: { type: Type; value: string }) => {
  check(node);
  const adaptor = MathJax.startup.adaptor;
  const drawn = await MathJax.tex2svgPromise(node.value, { display: node.type === "math" });
  const [svg] = adaptor.tags(drawn, "svg");
  if (!svg) throw new Error("MathJax gives no picture");
  for (const link of adaptor.tags(svg, "a")) {
    if (adaptor.getAttribute(link, "href") === "#")
      throw new Error("refers to a label that is not above it, or that has no \\tag");
    adaptor.removeAttribute(link, "href"); // it leads nowhere in a picture
  }
  return finish(svg, node.type);
};

const RIGHT_TO_LEFT = /[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufeff]/;

const replacements: Replacement[] = [];
const assets: Record<string, Asset> = {};
const warnings: Problem[] = [];
if (!errors.length) await setUp();
// In order, as one can define a macro or label for those after it.
for (const { id, node } of errors.length ? [] : nodes) {
  try {
    assets[id] = await draw(node);
    if (RIGHT_TO_LEFT.test(node.value))
      warnings.push({ id, message: "right-to-left text in a formula is drawn from left to right" });
    const image: NewNode = { type: "image", url: `asset:${id}`, alt: node.value };
    replacements.push({
      id,
      nodes: [node.type === "math" ? { type: "paragraph", children: [image] } : image],
    });
  } catch (error) {
    errors.push(problemOf(id, error));
  }
}
await answer({ contract: 1, replacements, assets, errors, warnings });
