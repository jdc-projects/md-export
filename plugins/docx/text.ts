// Text as Word takes it: how wide it is, and which way it runs.
import { type IRunPropertiesOptions, TextRun } from "docx";
import { forXml } from "../shared/characters.ts";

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

/** The text in runs, each of which goes one way, as `ways` of crates/md-export-typst/src/ways.rs says. */
export const textRuns = (
  text: string,
  ways: number[] | null = null,
  look: IRunPropertiesOptions = {},
) => {
  let done = 0;
  return (ways ?? [text.length]).flatMap((length, index) => {
    const part = forXml(text.slice(done, done + length)).replace(/[\t\n\r]/g, " ");
    done += length;
    return part
      ? [new TextRun({ ...look, text: part, rightToLeft: index % 2 === 1 || undefined })]
      : [];
  });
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
