// Characters that need care in pictures and in Word files.

/** For a class in a regular expression. */
export const RIGHT_TO_LEFT = String.raw`\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufeff`;
const ONE = new RegExp(`[${RIGHT_TO_LEFT}]`, "u");

/** Whether any of it is of a script that runs from right to left. */
export const hasRightToLeft = (text: string) => ONE.test(text);

/** With `other` for the characters that XML cannot hold, which would make a file unreadable. */
export const forXml = (text: string, other = "") =>
  text.toWellFormed().replace(/[^\t\n\r\u0020-\ud7ff\ue000-\ufffd\u{10000}-\u{10ffff}]/gu, other);
