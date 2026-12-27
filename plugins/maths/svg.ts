// Works on the SVG that MathJax makes, through its `adaptor`.

import type { Adaptor, Part } from "mathjax";

export const EM = 1000; // MathJax's units
export const MOST_EMS = 1000; // md-export's own limit
const MOST_LEVELS = 1000; // the PDF plugin cannot read an SVG that is much deeper

/** Takes out MathJax's notes to itself, which hold the formula's text many times, and what is meant for browsers. */
export const clean = (node: Part, adaptor: Adaptor) => {
  if (adaptor.kind(node) === "#text") return;
  for (const { name } of adaptor.allAttributes(node))
    if (/^(data-|class$|id$|style$)/.test(name)) adaptor.removeAttribute(node, name);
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

/** A point, by its 0 for across and 1 for down. */
const each = (side: (i: 0 | 1) => number): Point => [side(0), side(1)];

/** The points that a path goes through, and where its curves are furthest out. */
const pathPoints = (path: string) => {
  const points: Point[] = [];
  let at: Point = [0, 0];
  let control = at;
  const go = (point: Point) => {
    points.push(point);
    at = point;
  };
  const curve = (middle: Point, end: Point) => {
    // Halfway between a control point and the line is as far out as such a curve gets.
    points.push(each((i) => (at[i] + 2 * middle[i] + end[i]) / 4));
    for (const i of [0, 1] as const) {
      const time = (at[i] - middle[i]) / (at[i] - 2 * middle[i] + end[i]);
      if (time > 0 && time < 1)
        points.push(
          each(
            (j) => (1 - time) ** 2 * at[j] + 2 * time * (1 - time) * middle[j] + time ** 2 * end[j],
          ),
        );
    }
    control = middle;
    go(end);
  };
  for (const [, command, list = ""] of path.matchAll(/([A-Za-z])([^A-Za-z]*)/g)) {
    const n = (list.match(/-?(\d+\.?\d*|\.\d+)/g) ?? []).map(Number);
    const point = (i: number): Point => [n[i] ?? NaN, n[i + 1] ?? NaN];
    if (command === "M" || command === "L") for (let i = 0; i < n.length; i += 2) go(point(i));
    else if (command === "H") n.forEach((x) => go([x, at[1]]));
    else if (command === "V") n.forEach((y) => go([at[0], y]));
    else if (command === "Q") for (let i = 0; i < n.length; i += 4) curve(point(i), point(i + 2));
    else if (command === "T")
      for (let i = 0; i < n.length; i += 2)
        curve(
          each((j) => 2 * at[j] - control[j]),
          point(i),
        );
    else if (command === "C")
      for (let i = 0; i < n.length; i += 2) go(point(i)); // at most as far as these
    else if (command !== "Z" && command !== "z")
      throw new Error(`MathJax uses ${command} in a path`);
    if (command !== "Q" && command !== "T") control = at;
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
