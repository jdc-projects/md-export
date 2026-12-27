// Makes every date work in UTC, whatever the computer's time zone.
const Native = Date;
const fromParts: (...parts: number[]) => number = Native.UTC;
// An offset only counts after a time, as a date can end with "-2026".
const HAS_ZONE = /(Z|UTC|GMT|:\d\d(\.\d+)?\s*[+-]\d\d:?\d\d)\s*(\(.*\))?$/i;
const utc = (text: string | number | Date) => {
  if (typeof text !== "string" || HAS_ZONE.test(text.trim())) return text;
  const iso = Native.parse(text.trim() + "Z");
  if (!Number.isNaN(iso)) return iso;
  const other = Native.parse(text + " UTC");
  if (!Number.isNaN(other)) return other;
  const local = new Native(text);
  return local.getTime() + local.getTimezoneOffset() * -60_000;
};
export type DateParts = [] | [string | number | Date] | [number, number, ...number[]];
export class UtcDate extends Native {
  constructor(...a: DateParts) {
    if (a.length === 0) super();
    else if (a.length === 1) super(utc(a[0]));
    else super(fromParts(...a.map(Number)));
  }
  static override parse(text: string) {
    return new UtcDate(String(text)).getTime();
  }
  override getTimezoneOffset() {
    return 0;
  }
  override toString() {
    return this.toUTCString();
  }
}
for (const name of Object.getOwnPropertyNames(Native.prototype)) {
  const [, verb, field] = /^([gs]et)UTC(.+)$/.exec(name) ?? [];
  if (verb && field)
    Reflect.set(UtcDate.prototype, verb + field, Reflect.get(Native.prototype, name));
}
Object.assign(globalThis, { Date: UtcDate });
