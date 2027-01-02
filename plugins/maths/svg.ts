// Works on the SVG that MathJax makes, through its `adaptor`.

import type { Adaptor, Part } from "mathjax";

export const EM = 1000; // MathJax's units
export const MOST_EMS = 1000; // md-export's own limit
const MOST_LEVELS = 1000; // the PDF plugin cannot read an SVG that is much deeper

/** What is only in MathJax's stylesheet, or a style: without it, lines have no width and a frame is a black box. */
const attributesOf = (node: Part, adaptor: Adaptor): Record<string, string> => {
  const get = (name: string) => adaptor.getAttribute(node, name) ?? "";
  const [, width] = /(?:^|;)\s*stroke-width:\s*([\d.]+)/.exec(get("style")) ?? [];
  if (width) return { "stroke-width": width };
  if (!get("data-line") && !get("data-frame")) return {};
  const kind = get("class");
  return {
    "stroke-width": "70",
    fill: "none",
    ...(kind === "mjx-dashed" && { "stroke-dasharray": "140" }),
  };
};

/** Takes out MathJax's notes to itself, which hold the formula's text many times, and what is meant for browsers. */
export const clean = (node: Part, adaptor: Adaptor) => {
  if (adaptor.kind(node) === "#text") return;
  for (const [name, value] of Object.entries(attributesOf(node, adaptor)))
    adaptor.setAttribute(node, name, value);
  for (const { name, value } of adaptor.allAttributes(node)) {
    // An empty colour is that of what is around it, which only browsers know. Quotes are the author's, as in [mathcolor="red"].
    const isColour = name === "stroke" || name === "fill";
    const colour = isColour ? value.replaceAll('"', "").trim() : value;
    if (/^(data-|class$|id$|style$)/.test(name) || (isColour && !colour))
      adaptor.removeAttribute(node, name);
    else if (colour !== value) adaptor.setAttribute(node, name, colour);
  }
  for (const child of adaptor.childNodes(node)) clean(child, adaptor);
};

/** An attribute that MathJax always gives. */
export const needed = <T>(value: T | undefined, name: string) => {
  if (value === undefined) throw new Error(`MathJax gives no ${name}`);
  return value;
};

type Four = [number, number, number, number];
export const viewBoxOf = (svg: Part, adaptor: Adaptor): Four => {
  const text = needed(adaptor.getAttribute(svg, "viewBox"), "viewBox");
  const [left = NaN, top = NaN, width = NaN, height = NaN] = text.split(" ").map(Number);
  return [left, top, width, height];
};

type Matrix = [number, number, number, number, number, number];
type Point = [number, number];

// Matrices are [a, b, c, d, e, f], as in SVG.
const multiply = ([a, b, c, d, e, f]: Matrix, [g, h, i, j, k, l]: Matrix): Matrix => [
  a * g + c * h,
  b * g + d * h,
  a * i + c * j,
  b * i + d * j,
  a * k + c * l + e,
  b * k + d * l + f,
];

const matrixOf = (text = "") => {
  let matrix: Matrix = [1, 0, 0, 1, 0, 0];
  for (const [, name = "", list = ""] of text.matchAll(/(\w+)\(([^)]*)\)/g)) {
    const [a = NaN, b, c = NaN, d = NaN, e = NaN, f = NaN] = list.split(/[\s,]+/).map(Number);
    const turn = (a * Math.PI) / 180;
    const known: Record<string, () => Matrix> = {
      translate: () => [1, 0, 0, 1, a, b ?? 0],
      scale: () => [a, 0, 0, b ?? a, 0, 0],
      rotate: () => [Math.cos(turn), Math.sin(turn), -Math.sin(turn), Math.cos(turn), 0, 0],
      matrix: () => [a, b ?? NaN, c, d, e, f],
    };
    const next = known[name];
    if (!next) throw new Error(`MathJax uses ${name} in a picture`);
    matrix = multiply(matrix, next());
  }
  return matrix;
};

/** The points that a path goes through, and how far out its curves can be. */
const pathPoints = (path: string) => {
  const points: Point[] = [];
  let at: Point = [0, 0];
  for (const [, command = "", list = ""] of path.matchAll(/([A-Za-z])([^A-Za-z]*)/g)) {
    const n = (list.match(/-?(\d+\.?\d*|\.\d+)/g) ?? []).map(Number);
    if ("MLCl".includes(command)) {
      // The points that pull a curve are at least as far out as it goes.
      for (let i = 0; i < n.length; i += 2) {
        const [x = NaN, y = NaN] = n.slice(i);
        at = command === "l" ? [at[0] + x, at[1] + y] : [x, y];
        points.push(at);
      }
      // Only long division has an arc, which bends into its frame, and so goes no further out than what is after it.
    } else if (!"aZz".includes(command)) throw new Error(`MathJax uses ${command} in a path`);
  }
  return points;
};

const corners = (left: number, top: number, width: number, height: number): Point[] => [
  [left, top],
  [left + width, top],
  [left, top + height],
  [left + width, top + height],
];

const SHIFTS: Record<string, number> = { Min: 0, Mid: 0.5, Max: 1 };

/**
 * For a picture in another, with a line of a formula or its tag, at which side of the other it is. Others are parts of
 * tall or wide signs, which they cut to their length.
 */
export const alignOf = (svg: Part, adaptor: Adaptor) =>
  /^x(Min|Mid|Max)/.exec(adaptor.getAttribute(svg, "preserveAspectRatio") ?? "")?.[1];

/** What `node` draws, in the units of the picture. */
export const bounds = (svg: Part, adaptor: Adaptor) => {
  const all = { left: Infinity, top: Infinity, right: -Infinity, bottom: -Infinity };
  const visit = (node: Part, outer: Matrix, frame: Point, level: number) => {
    if (level > MOST_LEVELS) throw new Error("is nested too deeply to draw");
    const kind = adaptor.kind(node);
    if (kind === "#text") return;
    const get = (name: string) => adaptor.getAttribute(node, name);
    const number = (name: string) => Number.parseFloat(get(name) ?? "0");
    let matrix = multiply(outer, matrixOf(get("transform")));
    let points: Point[] = [];
    let isCut = false;
    if (kind === "path") points = pathPoints(get("d") ?? "");
    else if (kind === "rect")
      points = corners(number("x"), number("y"), number("width"), number("height"));
    else if (kind === "line")
      points = [
        [number("x1"), number("y1")],
        [number("x2"), number("y2")],
      ];
    else if (kind === "ellipse") {
      const [x, y, rx, ry] = [number("cx"), number("cy"), number("rx"), number("ry")];
      points = corners(x - rx, y - ry, 2 * rx, 2 * ry);
    } else if (kind === "text") {
      // Nothing here knows how wide these are. No letter is wider than an emoji, which is 1.25 em.
      const size = number("font-size");
      const text = adaptor.textContent(node);
      const width =
        [...new Intl.Segmenter().segment(text)].length *
        (/\p{Emoji_Presentation}/u.test(text) ? 1.25 : 0);
      points = width ? corners(0, -0.95 * size, width * size, 1.2 * size) : [];
    } else if (kind === "svg" && node !== svg) {
      const align = alignOf(node, adaptor);
      if (align) {
        const [left, top, width, height] = viewBoxOf(node, adaptor);
        const scale = Math.min(frame[0] / width, frame[1] / height);
        const shift = (frame[0] - width * scale) * needed(SHIFTS[align], align);
        const down = (frame[1] - height * scale) / 2;
        matrix = multiply(matrix, [scale, 0, 0, scale, shift - left * scale, down - top * scale]);
      } else points = corners(number("x"), number("y"), number("width"), number("height"));
      isCut = !align;
    }
    // A line is as far out as half of its width.
    const half = number("stroke-width") / 2;
    if (half) points = points.flatMap(([x, y]) => corners(x - half, y - half, 2 * half, 2 * half));
    for (const [x, y] of points) {
      const [a, b, c, d, e, f] = matrix;
      const [px, py] = [a * x + c * y + e, b * x + d * y + f];
      all.left = Math.min(all.left, px);
      all.right = Math.max(all.right, px);
      all.top = Math.min(all.top, py);
      all.bottom = Math.max(all.bottom, py);
    }
    if (isCut) return;
    for (const child of adaptor.childNodes(node)) visit(child, matrix, frame, level + 1);
  };
  const [, , width, height] = viewBoxOf(svg, adaptor);
  visit(svg, [1, 0, 0, 1, 0, 0], [width, height], 0);
  return all;
};
