// The documents that the performance suite converts, which are the same each time.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { crc32, deflateSync } from "node:zlib";

const WORDS =
  "the harbour ferry leaves before dawn with bread salt lamps and letters for every island that has a pier or none while gulls follow its wake over cold green water".split(
    " ",
  );

/** Numbers that look random, from 0 up to 1. */
function numbers(seed: number) {
  let state = seed + 1;
  return () => {
    state = (state * 48_271) % 2_147_483_647;
    return state / 2_147_483_647;
  };
}

function sentence(next: () => number): string {
  const words = Array.from({ length: 8 + Math.floor(next() * 12) }, () => {
    const word = WORDS[Math.floor(next() * WORDS.length)] ?? "";
    const style = next();
    if (style < 0.03) return `**${word}**`;
    return style < 0.05 ? `\`${word}\`` : word;
  });
  return `The ${words.join(" ")}.`;
}

const paragraph = (next: () => number) => Array.from({ length: 5 }, () => sentence(next)).join(" ");

/** A chapter of about a page, with a list, a table and code. */
function chapter(number: number): string {
  const next = numbers(number);
  const rows = Array.from(
    { length: 5 },
    (_, row) => `| Pier ${row} | ${Math.floor(next() * 900)} |`,
  );
  return `## Chapter ${number}

${paragraph(next)}

- ${sentence(next)}
- ${sentence(next)}

${paragraph(next)}

| Place | Boats |
| --- | ---: |
${rows.join("\n")}

\`\`\`js
const boats = harbours.filter((harbour) => harbour.id > ${number}).length; // all of them
\`\`\`

${paragraph(next)}
`;
}

const range = (length: number) => Array.from({ length }, (_, index) => index + 1);

export const long = (chapters: number) =>
  `# A long document\n\n${range(chapters).map(chapter).join("\n")}`;

export const table = (rows: number) =>
  `# A long table\n\n| Number | Name | Notes |\n| ---: | --- | --- |\n${range(rows)
    .map((row) => `| ${row} | Pier ${row} | ${sentence(numbers(row))} |`)
    .join("\n")}\n`;

export const drawings = (count: number) =>
  `# Drawings\n\n${range(count)
    .map((number) => {
      const next = numbers(number);
      const values = range(6).map((x) => `{ "x": ${x}, "y": ${Math.floor(next() * 100)} }`);
      return `## Drawing ${number}

\`\`\`mermaid
flowchart LR
  A[Harbour ${number}] --> B{Open?}
  B -->|yes| C[Ferry ${number}]
  B -->|no| D[Wait]
\`\`\`

\`\`\`vega-lite
{ "mark": "bar", "data": { "values": [${values.join(", ")}] }, "encoding": { "x": { "field": "x", "type": "ordinal" }, "y": { "field": "y", "type": "quantitative" } } }
\`\`\`

$$\\sum_{k=0}^{${number}} \\frac{x^k}{k!} = \\sqrt{${number} + y^2}$$
`;
    })
    .join("\n")}`;

function chunk(kind: string, data: Uint8Array): Buffer {
  const body = Buffer.concat([Buffer.from(kind, "latin1"), data]);
  const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
  length.writeUInt32BE(data.length);
  sum.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, sum]);
}

/** A PNG with the detail of a photo. */
export function picture(width: number, height: number, seed: number): Buffer {
  const next = numbers(seed);
  const rows = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const at = y * (width * 3 + 1) + 1 + x * 3;
      const grain = next() * 16;
      rows[at] = (x / width) * 200 + grain;
      rows[at + 1] = (y / height) * 200 + grain;
      rows[at + 2] = 120 + grain;
    }
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2], 8); // 8 bits each of red, green and blue
  const parts = [chunk("IHDR", header), chunk("IDAT", deflateSync(rows, { level: 1 }))];
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  return Buffer.concat([signature, ...parts, chunk("IEND", new Uint8Array())]);
}

/** Short documents, a hundred in each folder. */
export const short = (count: number): Record<string, string> =>
  Object.fromEntries(
    range(count).map((number) => {
      const name = `files/${Math.floor((number - 1) / 100)}/${String(number).padStart(5, "0")}.md`;
      return [name, `# Page ${number}\n\n${chapter(number)}`];
    }),
  );

export function write(folder: string, files: Record<string, string | Uint8Array>) {
  for (const [name, content] of Object.entries(files)) {
    const path = join(folder, name);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, content);
  }
}
