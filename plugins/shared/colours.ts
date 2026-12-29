// What plugins that draw pictures make of a design's colours. Pictures always have a light page behind them.
import type { Colour, Design } from "./messages.ts";

const parts = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));

/** `colour` with `share` of `other` in it. */
export const mix = (colour: string, other: string, share: number) => {
  const others = parts(other);
  const mixed = parts(colour).map((part, at) => part + ((others[at] ?? 0) - part) * share);
  return `#${mixed.map((part) => Math.round(part).toString(16).padStart(2, "0")).join("")}`;
};

const luminance = (hex: string) => {
  const [red = 0, green = 0, blue = 0] = parts(hex).map((part) =>
    part / 255 <= 0.04045 ? part / 255 / 12.92 : ((part / 255 + 0.055) / 1.055) ** 2.4,
  );
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
};

const contrast = (one: string, other: string) => {
  const [darker = 0, lighter = 0] = [luminance(one), luminance(other)].toSorted((a, b) => a - b);
  return (lighter + 0.05) / (darker + 0.05);
};

/** As much of `colour` as a background can have, up to `most`, for `text` to be readable on it. */
export const tint = (colour: string, text: string, most: number) => {
  let share = 1 - most;
  while (share < 1 && contrast(mix(colour, "#ffffff", share), text) < 4.5) share += 0.05;
  return mix(colour, "#ffffff", Math.min(share, 1));
};

/** `colour`, or as much darker as its lines must be to be seen on a light page. */
export const clear = (colour: string) => {
  let share = 0;
  while (contrast(mix(colour, "#000000", share), "#ffffff") < 3) share += 0.05;
  return mix(colour, "#000000", share);
};

/** Black or white, whichever is clearer on `colour`. */
export const inkOn = (colour: string) =>
  contrast(colour, "#ffffff") >= contrast(colour, "#000000") ? "#ffffff" : "#000000";

const light = (colour: Colour | null | undefined, otherwise: string) => {
  const tone = (typeof colour === "object" ? colour?.light : colour) ?? otherwise;
  return tone.startsWith("#") ? tone : otherwise;
};

/** The colours for a picture, unless the design has none of its own. */
export const pictureColours = (design: Design | null | undefined) => {
  const [first, ...others] = (design?.charts ?? []).map((colour) => light(colour, "#256fd1"));
  if (!first) return undefined;
  const { primary, text, quiet, line, soft } = design?.colours ?? {};
  const main = clear(light(primary, first));
  return {
    /** For things that differ, the most important first. */
    series: [first, ...others],
    main,
    text: light(text, "#1f2328"),
    quiet: light(quiet, "#59636e"),
    line: light(line, "#d1d9e0"),
    soft: light(soft, mix(main, "#ffffff", 0.94)),
  };
};
export type PictureColours = NonNullable<ReturnType<typeof pictureColours>>;
