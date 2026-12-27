// Stops the clock, in UTC.
import { type DateParts, UtcDate } from "../shared/utc.ts";

let now = 0;
export const setNow = (time: number) => {
  now = time;
};

class StoppedDate extends UtcDate {
  constructor(...parts: DateParts) {
    super(...(parts.length ? parts : ([now] as const)));
  }
  static override now() {
    return now;
  }
}
Object.assign(globalThis, { Date: StoppedDate });
