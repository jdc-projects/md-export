// Text as Word takes it: how wide it is, and which way it runs.
import { type IRunPropertiesOptions, TextRun } from "docx";
import { forXml, RIGHT_TO_LEFT } from "../shared/characters.ts";

const RIGHT_TO_LEFT_RUN = new RegExp(
  String.raw`[${RIGHT_TO_LEFT}](?:[^A-Za-z\u00c0-\u058f]*[${RIGHT_TO_LEFT}])*`,
  "gu",
);
/** `Aran` is how Urdu and some others write `Arab`. */
const SCRIPTS = ["Adlm", "Arab", "Aran", "Hebr", "Mand", "Nkoo", "Rohg", "Samr", "Syrc", "Thaa"];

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

export const isRightToLeft = (language: string | null) =>
  language !== null && SCRIPTS.includes(locale(language)?.script ?? "");

/** The text in runs, each of which runs one way. */
export const textRuns = (text: string, look: IRunPropertiesOptions = {}) => {
  const words = forXml(text).replace(/[\t\n\r]/g, " ");
  const runs: TextRun[] = [];
  const add = (text: string, rightToLeft?: true) => {
    if (text) runs.push(new TextRun({ ...look, text, rightToLeft }));
  };
  let done = 0;
  for (const { 0: found, index } of words.matchAll(RIGHT_TO_LEFT_RUN)) {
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
