// Footnotes. Word has them only where the text refers to them, once each, and never inside another.
import { Bookmark, FootnoteReferenceRun, type ParagraphChild, TextRun } from "docx";
import type { Prepared } from "./prepared.ts";
import { field } from "./xml.ts";

const LOOK = { style: "FootnoteReference" };

export class Notes {
  readonly #leads;
  readonly #numbers = new Map<string, number>();
  constructor({ leads }: Pick<Prepared, "leads">) {
    this.#leads = leads;
  }

  /** In the order of their numbers. */
  get names() {
    return [...this.#numbers.keys()];
  }

  /** What the text has where it refers to a note: the note, and those that only it leads to. */
  refer(name: string): ParagraphChild[] {
    if (this.#numbers.has(name)) return this.again(name);
    const names = this.#leads[name] ?? [name];
    return names
      .filter((name) => !this.#numbers.has(name))
      .flatMap((name, index) => {
        const number = this.#numbers.size + 1;
        this.#numbers.set(name, number);
        const reference = new FootnoteReferenceRun(number);
        return [
          ...(index ? [new TextRun({ ...LOOK, text: ", " })] : []),
          new Bookmark({ id: placeOf(number), children: [reference] }),
        ];
      });
  }

  /** The number of a note that is elsewhere. */
  again(name: string): ParagraphChild[] {
    const number = this.#numbers.get(name);
    if (number === undefined) return [];
    return field(`NOTEREF ${placeOf(number)} \\f \\h`, String(number), LOOK);
  }
}

/** Word hides those that start with `_`. */
const placeOf = (number: number) => `_Ref_note_${number}`;
