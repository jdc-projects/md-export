// Makes the website's pictures from its two drawings, for programs that take no SVG.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { initWasm, Resvg } from "@resvg/resvg-wasm";

const root = import.meta.dirname;
const to = join(root, "static/img/made");
const wasm = createRequire(import.meta.url).resolve("@resvg/resvg-wasm/index_bg.wasm");
await initWasm(readFileSync(wasm));

const draw = (drawing: string, width: number, background?: string) =>
  new Resvg(readFileSync(join(root, drawing), "utf8"), {
    fitTo: { mode: "width", value: width },
    background,
  })
    .render()
    .asPng();

/** An ICO file with these square pictures in it: a header, 16 bytes about each, and then the files. */
const icon = (images: Array<{ side: number; png: Uint8Array }>) => {
  const head = Buffer.alloc(6 + 16 * images.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(images.length, 4);
  let start = head.length;
  for (const [index, { side, png }] of images.entries()) {
    const at = 6 + 16 * index;
    head.writeUInt8(side, at);
    head.writeUInt8(side, at + 1);
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(png.length, at + 8);
    head.writeUInt32LE(start, at + 12);
    start += png.length;
  }
  return Buffer.concat([head, ...images.map(({ png }) => png)]);
};

const logo = "static/img/logo.svg";
mkdirSync(to, { recursive: true });
writeFileSync(
  join(root, "static/favicon.ico"),
  icon([16, 32, 48].map((side) => ({ side, png: draw(logo, side) }))),
);
writeFileSync(join(to, "phone.png"), draw(logo, 180, "#fff")); // phones make what is clear black
writeFileSync(join(to, "preview.png"), draw("preview.svg", 1200));
