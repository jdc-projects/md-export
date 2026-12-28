// Puts the font that the config names in the file, for readers who do not have it.
import type { Document } from "docx";
import type { FontFile } from "../../crates/md-export-contract/types/1/render-request.ts";
import { WORD } from "./styles.ts";
import type { Theme } from "./theme.ts";
import { escape } from "./xml.ts";

/** What a font may allow, by the bits of its `fsType`: to be in a file that others edit, or only as pictures of letters. */
const [LIMITS, EDITABLE, ONLY_BITMAPS] = [0xf, 0x8, 0x200];
const TRUE_TYPE = 0x00010000;
const FAMILY = 1;
const WINDOWS = 3;

type Style = { data: Buffer; name: string };

/** The font with each of its styles, or nothing if Word could not use it: without a regular style, or not allowed. */
const embedded = async (family: string, files: FontFile[]) => {
  const own = files.filter((file) => file.family.toLowerCase() === family.toLowerCase());
  const styleOf = (weight: number, style: FontFile["style"]) =>
    readStyle(own.find((file) => file.weight === weight && file.style === style)?.path);
  const regular = await styleOf(400, "normal");
  if (!regular) return undefined;
  // Word finds a font by the name inside it.
  const { name, data } = regular;
  const [bold, italic, boldItalic] = [
    await styleOf(700, "normal"),
    await styleOf(400, "italic"),
    await styleOf(700, "italic"),
  ].map((style) => (style?.name === name ? style.data : undefined));
  return { name, data, bold, italic, boldItalic };
};

/** Those of the document's fonts that the config names. Changes `fonts` to what Word finds them by. */
export const embeddedIn = async (fonts: Theme["fonts"], files: FontFile[]) => {
  const found = new Map<string, Awaited<ReturnType<typeof embedded>>>();
  for (const family of new Set(Object.values(fonts)))
    found.set(family, await embedded(family, files));
  for (const use of ["body", "heading", "code"] as const)
    fonts[use] = found.get(fonts[use])?.name ?? fonts[use];
  return [...found.values()].filter((font) => font !== undefined);
};

const readStyle = async (path: string | null | undefined): Promise<Style | undefined> => {
  if (!path) return undefined;
  const data = Buffer.from(await Bun.file(path).arrayBuffer());
  try {
    const name = nameOf(data);
    return name && isUsable(data) ? { data, name } : undefined;
  } catch {
    throw new Error(`${path}: not a font that works`);
  }
};

const isUsable = (font: Buffer) => {
  const uses = font.readUInt16BE(tableAt(font, "OS/2") + 8);
  const isAllowed = (uses & LIMITS) === 0 || (uses & EDITABLE) !== 0;
  return font.readUInt32BE(0) === TRUE_TYPE && isAllowed && (uses & ONLY_BITMAPS) === 0;
};

const tableAt = (font: Buffer, name: string) => {
  const count = font.readUInt16BE(4);
  const entries = Array.from({ length: count }, (_, index) => 12 + 16 * index);
  const entry = entries.find((at) => font.toString("latin1", at, at + 4) === name);
  if (entry === undefined) throw new Error(`no ${name}`);
  return font.readUInt32BE(entry + 8);
};

const nameOf = (font: Buffer) => {
  const table = tableAt(font, "name");
  const texts = table + font.readUInt16BE(table + 4);
  const count = font.readUInt16BE(table + 2);
  const records = Array.from({ length: count }, (_, index) => table + 6 + 12 * index);
  const record = records.find(
    (at) => font.readUInt16BE(at) === WINDOWS && font.readUInt16BE(at + 6) === FAMILY,
  );
  if (record === undefined) return undefined;
  const start = texts + font.readUInt16BE(record + 10);
  const text = Buffer.from(font.subarray(start, start + font.readUInt16BE(record + 8)));
  return text.swap16().toString("utf16le");
};

/** The fonts in the file, and what else to take for `code`: a font whose letters are all as wide. */
export const fontTable = ({ FontTable: { files } }: Document, code: string) => {
  const embeds = files.map(({ name, bold, italic, fontKey }, index) => ({
    name,
    xml: `<w:embed${bold ? "Bold" : ""}${italic ? "Italic" : ""}${bold || italic ? "" : "Regular"} r:id="rId${index + 1}" w:fontKey="{${fontKey.toUpperCase()}}"/>`,
  }));
  const fonts = [...new Set([code, ...files.map(({ name }) => name)])].map((font) => {
    const own = embeds.flatMap(({ name, xml }) => (name === font ? xml : [])).join("");
    const kind =
      font === code
        ? '<w:panose1 w:val="020B0609020204030204"/><w:charset w:val="00"/><w:family w:val="modern"/><w:pitch w:val="fixed"/>'
        : '<w:charset w:val="00"/><w:family w:val="auto"/><w:pitch w:val="variable"/>';
    return `<w:font w:name="${escape(font)}">${kind}${own}</w:font>`;
  });
  return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:fonts xmlns:w="${WORD}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">${fonts.join("")}</w:fonts>`;
};
