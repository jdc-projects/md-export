// Puts pictures in the archive that a Word file is, as they are. The library would compress them, though they already are.
import { inflateRawSync } from "node:zlib";

/** The first four bytes of what is in an archive: a file, its entry in the list at the end, and the end of that. */
const [FILE, ENTRY, END] = [0x04034b50, 0x02014b50, 0x06054b50];
/** How long each is, without names and the like. */
const [FILE_LENGTH, ENTRY_LENGTH, END_LENGTH] = [30, 46, 22];

/** `method`, `sum` and sizes are at the same distance from here in both, and so is all between them. */
const store = (head: Buffer, from: number, sum: number, size: number) => {
  head.writeUInt16LE(0, from); // not compressed
  head.writeUInt32LE(sum, from + 6);
  head.writeUInt32LE(size, from + 10);
  head.writeUInt32LE(size, from + 14);
};

const PICTURES = "word/media/";

/** The archive, which has no comment. `files` has pictures in base64, by what the archive has in place of each. */
export const withPictures = (archive: Buffer, files: Map<string, string>): Buffer => {
  const end = archive.length - END_LENGTH;
  if (archive.readUInt32LE(end) !== END) throw new Error("the library wrote another archive");
  const sizes = [...files.values()].map((data) => Buffer.byteLength(data, "base64"));
  const most = sizes.reduce((sum, size) => sum + size, archive.length);
  const made = Buffer.allocUnsafe(most);
  const entries: Buffer[] = [];
  let to = 0;
  const add = (part: Buffer) => {
    to += part.copy(made, to);
  };
  let at = archive.readUInt32LE(end + 16);
  while (at < end) {
    if (archive.readUInt32LE(at) !== ENTRY) throw new Error("the library wrote another archive");
    const [name, extra, comment] = [28, 30, 32].map((field) => archive.readUInt16LE(at + field));
    const length = ENTRY_LENGTH + (name ?? 0) + (extra ?? 0) + (comment ?? 0);
    const entry = Buffer.from(archive.subarray(at, at + length));
    const start = archive.readUInt32LE(at + 42);
    if (archive.readUInt32LE(start) !== FILE) throw new Error("the library wrote another archive");
    const named = FILE_LENGTH + archive.readUInt16LE(start + 26) + archive.readUInt16LE(start + 28);
    const body = archive.subarray(start + named, start + named + archive.readUInt32LE(at + 20));
    const isPicture = entry.toString("latin1", ENTRY_LENGTH).startsWith(PICTURES);
    const data = isPicture ? files.get(inflateRawSync(body).toString("latin1")) : undefined;
    entry.writeUInt32LE(to, 42);
    const head = to;
    add(archive.subarray(start, start + named));
    if (data === undefined) {
      add(body);
    } else {
      const size = made.write(data, to, "base64");
      const sum = Bun.hash.crc32(made.subarray(to, to + size));
      to += size;
      store(made.subarray(head), 8, sum, size);
      store(entry, 10, sum, size);
    }
    entries.push(entry);
    at += length;
  }
  const last = Buffer.from(archive.subarray(end));
  last.writeUInt32LE(to, 16);
  for (const entry of entries) add(entry);
  add(last);
  return made.subarray(0, to);
};
