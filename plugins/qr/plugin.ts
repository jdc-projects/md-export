// Draws QR codes for code blocks marked `qr`.
import { encode } from "uqr";
import {
  type Asked,
  type Asset,
  type NewNode,
  type Node,
  type Problem,
  problemOf,
  type Replacement,
  serve,
} from "../shared/messages.ts";
import { addPicture } from "../shared/pictures.ts";
import { readSettings } from "../shared/settings.ts";

const SETTINGS = { text: "text", size: "text", correction: "text" } as const;
/** How much of a code may be missing: about 7, 15, 25 and 30%. */
const LEVELS = { low: "L", medium: "M", high: "Q", highest: "H" } as const;
/** The bytes that the largest code of each holds. Digits and capital letters take less. */
const MOST = { low: 2953, medium: 2331, high: 1663, highest: 1273 };
/** As many light squares as the standard asks for on each side. */
const BORDER = 4;
/** In millimetres. Phones do not see smaller squares well at the distance of a hand. */
const SMALLEST_SQUARE = 0.25;
const UNITS = { mm: 1, cm: 10, in: 25.4, pt: 25.4 / 72 };
const [LEAST_SIZE, MOST_SIZE] = [5, 1000];
/** Against white, for the dark colour of a design. The least that readers are made for is far lower. */
const CONTRAST = 4.5;

const isKey = <T extends object>(table: T, key: string): key is Extract<keyof T, string> =>
  Object.hasOwn(table, key);

const readSize = (size: string) => {
  const [, number, unit = ""] = /^(\d*\.?\d+)\s*([a-z]+)$/.exec(size.trim().toLowerCase()) ?? [];
  const wide = isKey(UNITS, unit) ? Number(number) * UNITS[unit] : Number.NaN;
  if (!(wide >= LEAST_SIZE && wide <= MOST_SIZE))
    throw new Error(`size must be such as 30mm, 3cm or 1.2in, from ${LEAST_SIZE}mm to 1m`);
  return wide;
};

const readLevel = (level: string) => {
  if (isKey(LEVELS, level)) return level;
  throw new Error(`correction must be one of: ${Object.keys(LEVELS).join(", ")}`);
};

/** By the formula of WCAG. */
const contrastWithWhite = (colour: string) => {
  const parts = colour.match(/[\da-f]{2}/gi) ?? [];
  const [red = 1, green = 1, blue = 1] = parts.map((part) => {
    const value = Number.parseInt(part, 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 1.05 / (0.2126 * red + 0.7152 * green + 0.0722 * blue + 0.05);
};

const darkOf = (design: Asked<"code">["design"]) => {
  const main = design?.pictures?.main.clear;
  return main && contrastWithWhite(main) >= CONTRAST ? main : "#000000";
};

const makeCode = (text: string, correction: keyof typeof LEVELS) => {
  if (!text.trim()) throw new Error("text is empty");
  if (!text.isWellFormed()) throw new Error("text has half a character, which no code can hold");
  try {
    return encode(text, { ecc: LEVELS[correction], boostEcc: true, border: BORDER });
  } catch {
    // Digits and capital letters take less, so that what fits is more than the numbers below.
    if (/^[\dA-Z $%*+./:-]+$/.test(text))
      throw new Error(`text is too long: no code holds ${text.length} characters of it`);
    const bytes = Buffer.byteLength(text);
    const level = correction === "low" ? "" : ", or more with a lower one";
    throw new Error(
      `text is too long: it has ${bytes} bytes, and ${MOST[correction]} fit with the correction ${correction}${level}`,
    );
  }
};

/** Each row of dark squares that touch is one shape, so that no light lines show between them. */
const pathOf = (rows: boolean[][]) =>
  rows
    .flatMap((row, y) =>
      [
        ...row
          .map((isDark) => (isDark ? "#" : " "))
          .join("")
          .matchAll(/#+/g),
      ].map(({ index, 0: run }) => `M${index} ${y}h${run.length}v1h-${run.length}z`),
    )
    .join("");

type Drawing = { assets: Record<string, Asset>; warnings: Problem[]; dark: string };

const draw = (
  id: string,
  node: Extract<Node, { type: "code" }>,
  { assets, warnings, dark }: Drawing,
): NewNode => {
  const settings = readSettings(node, SETTINGS, { canHaveComments: false });
  const { text, size = "30mm", correction = "medium" } = settings;
  if (text === undefined) throw new Error("needs `text`, such as `text: https://example.com`");
  const wide = readSize(size);
  const isLink = /^https?:\/\/\S+$/i.test(text) && URL.canParse(text);
  // Some readers take other letters for those of another alphabet, and in an address they need not be there.
  const encoded = isLink && !/^[\x20-\x7e]*$/.test(text) ? new URL(text).href : text;
  const { data, size: count } = makeCode(encoded, readLevel(correction));
  const square = wide / count;
  if (square < SMALLEST_SQUARE) {
    const least = Math.ceil(count * SMALLEST_SQUARE);
    const message = `so much text makes squares of ${square.toFixed(2)} mm, which phones may not read; use a size of ${least}mm or more`;
    warnings.push({ id, message });
  }
  const pixels = (wide / 25.4) * 96;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${pixels}" height="${pixels}" viewBox="0 0 ${count} ${count}"><path fill="#ffffff" d="M0 0h${count}v${count}H0z"/><path fill="${dark}" shape-rendering="crispEdges" d="${pathOf(data)}"/></svg>`;
  const image = addPicture(assets, `qr-${id}`, { svg, alt: `QR code: ${text}` });
  return {
    type: "paragraph",
    children: [isLink ? { type: "link", url: text, children: [image] } : image],
  };
};

await serve<"code">(({ nodes, design }) => {
  const assets: Record<string, Asset> = {};
  const warnings: Problem[] = [];
  const replacements: Replacement[] = [];
  const errors: Problem[] = [];
  const dark = darkOf(design);
  for (const { id, node } of nodes) {
    try {
      replacements.push({ id, nodes: [draw(id, node, { assets, warnings, dark })] });
    } catch (error) {
      errors.push(problemOf(id, error));
    }
  }
  return { contract: 1, replacements, assets, warnings, errors };
});
