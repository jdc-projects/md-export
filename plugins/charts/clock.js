// Stops the clock, in UTC.
import "../shared/utc.js";

let now = 0;
export const setNow = (time) => {
  now = time;
};

globalThis.Date = class extends globalThis.Date {
  constructor(...parts) {
    super(...(parts.length ? parts : [now]));
  }
  static now() {
    return now;
  }
};
