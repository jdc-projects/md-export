// The numbering of lists. Word keeps it apart from their paragraphs.
import type { ILevelsOptions, INumberingOptions } from "docx";
import { type Place, roomIn } from "./place.ts";
import { points } from "./styles.ts";
import { widthOf } from "./text.ts";

const BULLETS = ["•", "◦", "▪"];
/** Takes no space. After a per cent sign, it keeps Word from putting a number there. */
const JOINER = "\u2060";
/** Word has no more. */
const LEVELS = 9;

type List = Pick<Place, "depth" | "indent" | "width"> & {
  ordered: boolean;
  start: number;
  count: number;
  /** Instead of a bullet. */
  mark?: string;
  /** Of what the bullet is beside, if it is larger than the text. */
  scale?: number;
};

export class Lists {
  readonly #shapes = new Map<string, ILevelsOptions[]>();
  readonly #size;
  readonly #name;
  #count = 0;
  /** The library finds lists by names in the text, so no text may hold `name`. */
  constructor(size: number, name: string) {
    this.#size = size;
    this.#name = name;
  }

  /** What the paragraphs of a list have in common, and how much its marks take. */
  add({ ordered, start, count, mark, scale = 1, depth, indent, width }: List) {
    const longest = ordered ? `${start + Math.max(0, count - 1)}.` : (mark ?? "");
    const wide = longest ? widthOf(longest) + 0.5 : 0;
    const hanging = roomIn(width, points(this.#size * Math.max(1.6, wide) * scale));
    const level = Math.min(depth, LEVELS - 1);
    // The library does not find a name with some characters, such as "<".
    const drawn = mark && [...mark].map((character) => character.codePointAt(0)).join("_");
    const kind = ordered ? `from${start}` : drawn ? `mark${drawn}` : "bullet";
    const shape = [kind, level, indent, hanging].join("-");
    const reference = `${this.#name}-${shape}`;
    if (!this.#shapes.has(reference))
      this.#shapes.set(reference, this.#levels({ ordered, start, mark, level, indent, hanging }));
    if (ordered) this.#count++;
    return { numbering: { reference, level, instance: ordered ? this.#count : 0 }, hanging };
  }

  /** Word counts by itself, and comes to the same number as long as nobody changes a heading. */
  heading(number: string) {
    const reference = `${this.#name}-headings`;
    if (!this.#shapes.has(reference)) {
      const levels = Array.from({ length: LEVELS }, (_, level): ILevelsOptions => {
        const text = Array.from({ length: level + 1 }, (_, above) => `%${above + 1}`).join(".");
        return { level, format: "decimal", text, alignment: "left", suffix: "space", start: 1 };
      });
      this.#shapes.set(reference, levels);
    }
    return { reference, level: number.split(".").length - 1, instance: 0 };
  }

  /** The level that the list is on, and others for whoever moves an item in or out. */
  #levels(list: Omit<List, "count" | "depth" | "width"> & { level: number; hanging: number }) {
    return Array.from({ length: LEVELS }, (_, level): ILevelsOptions => {
      const left = Math.max(0, list.indent + (level - list.level) * list.hanging) + list.hanging;
      return {
        level,
        // Some programs show only the first character of a bullet.
        format: list.ordered || (list.mark?.length ?? 0) > 1 ? "decimal" : "bullet",
        text: list.ordered
          ? `%${level + 1}.`
          : (list.mark?.replaceAll("%", `%${JOINER}`) ?? BULLETS[level % BULLETS.length] ?? "•"),
        alignment: "left",
        start: list.ordered && level === list.level ? list.start : 1,
        style: { paragraph: { indent: { left, hanging: list.hanging } } },
      };
    });
  }

  get options(): INumberingOptions {
    return {
      config: [...this.#shapes].map(([reference, levels]) => ({ reference, levels })),
    };
  }
}
