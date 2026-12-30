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
    ...(kind === "mjx-dotted" && { "stroke-dasharray": "0,140", "stroke-linecap": "round" }),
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
export const needed = (value: string | undefined, name: string) => {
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

/** The ends of an arc, and those of its ellipse's furthest points that it goes through. */
const arcPoints = (
  at: Point,
  [rx, ry]: Point,
  isLarge: boolean,
  isClockwise: boolean,
  end: Point,
) => {
  // In a circle of 1: half of the way between the ends, and from the middle of that way to the centre.
  const way: Point = [(end[0] - at[0]) / 2 / rx, (end[1] - at[1]) / 2 / ry];
  const length = Math.hypot(...way);
  const grown = Math.max(1, length); // one that is too small to reach
  const aside = (isLarge === isClockwise ? 1 : -1) * Math.sqrt((grown / length) ** 2 - 1);
  const [x, y] = [
    (at[0] + end[0]) / 2 + aside * way[1] * rx,
    (at[1] + end[1]) / 2 - aside * way[0] * ry,
  ];
  const furthest: Point[] = [
    [x - rx * grown, y],
    [x + rx * grown, y],
    [x, y - ry * grown],
    [x, y + ry * grown],
  ];
  // An arc is all of its ellipse at one side of the line between its ends.
  const side = ([px, py]: Point) =>
    (end[0] - at[0]) * (py - at[1]) - (end[1] - at[1]) * (px - at[0]);
  return [at, end, ...furthest.filter((point) => side(point) < 0 === isClockwise)];
};

/** The points that a path goes through, and how far out its curves can be. */
const pathPoints = (path: string) => {
  const points: Point[] = [];
  let at: Point = [0, 0];
  for (const [, command = "", list = ""] of path.matchAll(/([A-Za-z])([^A-Za-z]*)/g)) {
    const n = (list.match(/-?(\d+\.?\d*|\.\d+)/g) ?? []).map(Number);
    const point = (i: number): Point => [n[i] ?? NaN, n[i + 1] ?? NaN];
    const from = (i: number): Point => [at[0] + (n[i] ?? NaN), at[1] + (n[i + 1] ?? NaN)];
    const go = (...through: Point[]) => {
      points.push(...through);
      at = points.at(-1) ?? at;
    };
    if (command === "H") n.forEach((x) => go([x, at[1]]));
    else if (command === "V") n.forEach((y) => go([at[0], y]));
    else if (command === "a") {
      const end = from(5);
      go(...arcPoints(at, point(0), n[3] === 1, n[4] === 1, end), end);
    } else if (/^[MLCl]$/.test(command)) {
      // The points that pull a curve are at least as far out as it goes.
      for (let i = 0; i < n.length; i += 2) go(command === "l" ? from(i) : point(i));
    } else if (!/^z$/i.test(command)) throw new Error(`MathJax uses ${command} in a path`);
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
      // Its view box is a line that is placed in the middle, or at one side, of the picture.
      const [left, top, width, height] = viewBoxOf(node, adaptor);
      const [w, h] = [number("width") || frame[0], number("height") || frame[1]];
      const scale = Math.min(w / width, h / height);
      const [, align = ""] = /^x(Min|Mid|Max)/.exec(get("preserveAspectRatio") ?? "xMid") ?? [];
      const shift = (w - width * scale) * (SHIFTS[align] ?? NaN);
      const down = (h - height * scale) / 2;
      matrix = multiply(matrix, [
        scale,
        0,
        0,
        scale,
        number("x") + shift - left * scale,
        number("y") + down - top * scale,
      ]);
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
    for (const child of adaptor.childNodes(node)) visit(child, matrix, frame, level + 1);
  };
  const [, , width, height] = viewBoxOf(svg, adaptor);
  visit(svg, [1, 0, 0, 1, 0, 0], [width, height], 0);
  return all;
};
