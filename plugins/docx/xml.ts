// What the library has no words for.
import { ImportedXmlComponent, type IRunPropertiesOptions, TextRun } from "docx";
import { forXml } from "../shared/characters.ts";

export const escape = (text: string) =>
  forXml(text)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

/** Only for text of ours, as nothing is escaped. */
export const xml = (text: string) => ImportedXmlComponent.fromXmlString(text);

const mark = (type: "begin" | "separate" | "end") =>
  new TextRun({ children: [xml(`<w:fldChar w:fldCharType="${type}"/>`)] });

export const fieldStart = (instruction: string) => [
  mark("begin"),
  new TextRun({
    children: [xml(`<w:instrText xml:space="preserve"> ${instruction} </w:instrText>`)],
  }),
  mark("separate"),
];
export const fieldEnd = () => mark("end");

/** What Word works out itself when asked to, with what to show until then. */
export const field = (instruction: string, text: string, look: IRunPropertiesOptions) => [
  ...fieldStart(instruction),
  new TextRun({ ...look, text }),
  fieldEnd(),
];
