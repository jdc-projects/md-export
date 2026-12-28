import type { IRunPropertiesOptions } from "docx";

/** Where something is on the page. Widths are in twips, twentieths of a point, as Word has them. */
export type Place = {
  /** How far from the edge of the page's text, or of the cell. */
  indent: number;
  /** From there to the other edge. */
  width: number;
  /** How many lists it is in. */
  depth: number;
  /** Whether it is in a list without space between its items. */
  isTight: boolean;
  /** Of the text, in points. */
  size: number;
  /** The block of colour that it is on, and the colour of the text there. */
  block?: { fill: string; ink: string };
};

/** What may be taken from each side of `width`, so that some is left however deep the place is. */
export const roomIn = (width: number, wanted: number) => Math.min(wanted, Math.floor(width / 5));

export type Look = IRunPropertiesOptions;
