// Pictures that plugins draw.
import type { Asset, NewNode } from "./messages.ts";

type Picture = { svg: string; alt: string | undefined; inline?: Asset["inline"] };

/** Adds an SVG to `assets`, and gives the image that shows it. */
export const addPicture = (
  assets: Record<string, Asset>,
  name: string,
  { svg, alt, inline }: Picture,
): NewNode => {
  assets[name] = { type: "image/svg+xml", data: Buffer.from(svg).toString("base64"), inline };
  return { type: "image", url: `asset:${name}`, alt };
};
