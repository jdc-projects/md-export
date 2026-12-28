// The colours, fonts and sizes that the styles are made of: those of the config's design, or else the plugin's own.
import type {
  Data,
  Design,
  HeadingLook,
  Line,
} from "../../crates/md-export-contract/types/1/render-request.ts";
import type { Place } from "./place.ts";
import type { Options } from "./prepared.ts";

export type BoxLook = NonNullable<Data["look"]>;
export type Colour = NonNullable<BoxLook["accent"]>;
/** A line, with its width in eighths of a point as Word has it. */
export type Edge = { style: "single"; size: number; color: string };

const INK = "1F2328";
const FAINT = "59636E";
const LINE = "D1D9E0";
const LINK = "0550AE";
/** As in a PDF, the sizes of headings go with that of the text. */
const HEADINGS = [1.7, 1.35, 1.15, 1, 1, 1];
/** Word has no thicker lines. */
const THICKEST = 96;
/** Which Word has on Windows and macOS. */
export const CODE_FONT = "Consolas";
/** The most similar to those that md-export has, which readers may not. */
const LIKE: Record<string, string> = {
  arimo: "Arial",
  "libertinus serif": "Cambria",
  "dejavu sans mono": CODE_FONT,
};

const like = (font: string) => LIKE[font.toLowerCase()] ?? font;

export class Theme {
  readonly design: Design;
  readonly hasDesign: boolean;
  /** The document's own colours, by the names that plugins have for them. */
  readonly tones;
  readonly fonts;
  /** How much further in than large headings all else is, in points. */
  readonly indent;

  constructor(design: Design | null | undefined, options: Options) {
    this.design = design ?? {};
    this.hasDesign = Boolean(design);
    const { text, quiet, link, line } = this.design.colours ?? {};
    const own = (colour: Colour | null | undefined, usual: string) =>
      colour ? hex(colour) : usual;
    this.tones = {
      text: own(text, INK),
      quiet: own(quiet, FAINT),
      link: own(link, LINK),
      line: own(line, LINE),
    };
    const { body_font: body, heading_font: heading, code_font: code } = this.design;
    // Another one that the user names is as they say.
    const font = body && body === options.font ? like(body) : options.font;
    this.fonts = {
      body: font,
      heading: heading ? like(heading) : font,
      code: code ? like(code) : CODE_FONT,
    };
    this.indent = options.indent;
  }

  /** As Word writes it. Paper is always light. */
  colour(colour: Colour) {
    const tone = typeof colour === "string" ? colour : colour.light;
    return this.#isTone(tone) ? this.tones[tone] : hex(tone);
  }

  #isTone(tone: string): tone is keyof Theme["tones"] {
    return Object.hasOwn(this.tones, tone);
  }

  heading(depth: number): HeadingLook {
    const levels = this.design.headings ?? {};
    return [levels[1], levels[2], levels[3], levels[4], levels[5], levels[6]][depth - 1] ?? {};
  }

  /** The block of colour that text of this look is on, if any. */
  block({ fill, colour }: { fill?: Colour | null; colour?: Colour | null }): Place["block"] {
    if (!fill) return undefined;
    return { fill: this.colour(fill), ink: colour ? this.colour(colour) : this.tones.text };
  }

  headingSize(depth: number, size: number) {
    return size * (this.heading(depth).size ?? HEADINGS[depth - 1] ?? 1);
  }

  /** Whether headings of this level start further out than the text. */
  isOut(depth: number) {
    return this.indent > 0 && depth < 3;
  }

  /** Nothing if it has no width. */
  edge(line: Line | null | undefined, usual = this.tones.line): Edge | undefined {
    const { width, colour } = line ?? {};
    if (width === 0) return undefined;
    const size = Math.min(THICKEST, Math.max(2, Math.round((width ?? 0.75) * 8)));
    return { style: "single", size, color: colour ? this.colour(colour) : usual };
  }
}

const hex = (colour: Colour) =>
  (typeof colour === "string" ? colour : colour.light).slice(1).toUpperCase();
