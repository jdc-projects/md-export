(() => {
  const Native = Date;
  // An offset only counts after a time, as a date can end with "-2026".
  const HAS_ZONE = /(Z|UTC|GMT|:\d\d(\.\d+)?\s*[+-]\d\d:?\d\d)\s*(\(.*\))?$/i;
  const utc = (text) => {
    if (typeof text !== "string" || HAS_ZONE.test(text.trim())) return text;
    const iso = Native.parse(text.trim() + "Z");
    if (!Number.isNaN(iso)) return iso;
    const other = Native.parse(text + " UTC");
    if (!Number.isNaN(other)) return other;
    const local = new Native(text);
    return local.getTime() + local.getTimezoneOffset() * -60_000;
  };
  class UtcDate extends Native {
    constructor(...a) {
      if (a.length === 0) super();
      else if (a.length === 1) super(utc(a[0]));
      else super(Native.UTC(...a));
    }
    static parse(text) {
      return Native.parse(utc(String(text)));
    }
    getTimezoneOffset() {
      return 0;
    }
    toString() {
      return this.toUTCString();
    }
  }
  for (const name of Object.getOwnPropertyNames(Native.prototype)) {
    const [, verb, field] = /^([gs]et)UTC(.+)$/.exec(name) ?? [];
    if (verb) UtcDate.prototype[verb + field] = Native.prototype[name];
  }
  globalThis.Date = UtcDate;
})();
