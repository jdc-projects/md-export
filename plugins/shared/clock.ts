// Stops the clock. md-export has set the time zone to UTC.
type DateParts = [] | [string | number | Date] | [number, number, ...number[]];

/** Spaces around a date would make it none. */
const trimmed = (part: string | number | Date) => (typeof part === "string" ? part.trim() : part);

let now = 0;
export const setNow = (time: number) => {
  now = time;
};

class StoppedDate extends Date {
  constructor(...parts: DateParts) {
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- it takes more than one, but its types do not say so
    super(...((parts.length ? parts.map(trimmed) : [now]) as [number]));
  }
  static override parse(text: string) {
    return super.parse(text.trim());
  }
  static override now() {
    return now;
  }
}
Object.assign(globalThis, { Date: StoppedDate });
