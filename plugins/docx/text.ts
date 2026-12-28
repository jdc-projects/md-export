// Text as Word takes it: what XML cannot hold, how wide it is, and which way it runs.
import { type IRunPropertiesOptions, TextRun } from "docx";

const RIGHT_TO_LEFT =
  /[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufeff](?:[^A-Za-z\u00c0-\u058f]*[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufeff])*/gu;
const SCRIPTS = ["Adlm", "Arab", "Hebr", "Mand", "Nkoo", "Rohg", "Samr", "Syrc", "Thaa"];

/** Without the characters that XML cannot hold, with which Word would not open the file. */
export const clean = (text: string) =>
  text.toWellFormed().replace(/[^\t\n\r\u0020-\ud7ff\ue000-\ufffd\u{10000}-\u{10ffff}]/gu, "");

const locale = (language: string) => {
  try {
    return new Intl.Locale(language).maximize();
  } catch {
    return undefined;
  }
};

/** Word checks spelling only if the language has a region. */
export const withRegion = (language: string) => {
  const full = locale(language);
  return full?.region ? `${full.language}-${full.region}` : language;
};

export const isRightToLeft = (language: string) => SCRIPTS.includes(locale(language)?.script ?? "");

/** Whether a character is of a script that runs from right to left. */
export const runsLeft = (character = "") =>
  /[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufeff]/u.test(character) || undefined;

/** The text in runs, each of which runs one way. */
export const textRuns = (text: string, look: IRunPropertiesOptions = {}) => {
  const words = clean(text).replace(/[\t\n\r]/g, " ");
  const runs: TextRun[] = [];
  const add = (text: string, rightToLeft?: true) => {
    if (text) runs.push(new TextRun({ ...look, text, rightToLeft }));
  };
  let done = 0;
  for (const { 0: found, index } of words.matchAll(RIGHT_TO_LEFT)) {
    add(words.slice(done, index));
    add(found, true);
    done = index + found.length;
  }
  add(words.slice(done));
  return runs;
};

/** About how wide text is, in ems. Measuring it would need the fonts of whoever reads it. */
export const widthOf = (text: string) => {
  let width = 0;
  for (const character of text) {
    if (/[ijl.,;:'|!()[\]\s]/.test(character)) width += 0.3;
    else if (/[MWmw@%]/.test(character)) width += 0.85;
    else if (/\p{Lu}/u.test(character)) width += 0.62;
    else width += 0.52 * Bun.stringWidth(character);
  }
  return width;
};
