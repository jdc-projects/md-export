// Pictures, as large as in a browser.
import { deflateSync } from "node:zlib";
import { ImageRun, ImportedXmlComponent, XmlComponent } from "docx";
import type { Data } from "../../crates/md-export-contract/types/1/render-request.ts";
import type { Prepared, View } from "./prepared.ts";
import type { Place } from "./place.ts";
import { forXml } from "../shared/characters.ts";

const PIXELS_PER_POINT = 96 / 72;
/** Of the page, so that a heading fits above. */
const TALLEST = 0.85;

/** A picture that is lower than the text around it, by half-points. */
class LoweredRun extends ImageRun {
  constructor(options: ConstructorParameters<typeof ImageRun>[0], depth: number) {
    super(options);
    const properties: unknown = this.root[0];
    if (depth !== 0 && properties instanceof XmlComponent)
      properties.addChildElement(
        new ImportedXmlComponent("w:position", { "w:val": String(-depth) }),
      );
  }
}

type Image = Extract<View, { type: "image" }>;
type Size = { width: number; height: number };

const widthIn = (space: number, wanted: NonNullable<Data["width"]>) => {
  if (typeof wanted === "number") return wanted / PIXELS_PER_POINT;
  // In a table, there is no width before the pictures have theirs.
  return space === Infinity ? undefined : (wanted.percent / 100) * space;
};

/** As large as the document wants it, in points. */
const wantedSize = ({ data }: Image, own: Size, space: number): Size => {
  const width = data?.width ? widthIn(space, data.width) : undefined;
  const height = data?.height ? data.height / PIXELS_PER_POINT : undefined;
  return {
    width: width ?? (height ?? own.height) * (own.width / own.height),
    height: height ?? (width ?? own.width) * (own.height / own.width),
  };
};

/** One pixel of a colour. */
const pixel = (colour: string) => {
  const chunk = (name: string, data: Uint8Array) => {
    const body = Buffer.concat([Buffer.from(name, "latin1"), data]);
    const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    length.writeUInt32BE(data.length);
    sum.writeUInt32BE(Bun.hash.crc32(body));
    return Buffer.concat([length, body, sum]);
  };
  const header = Uint8Array.of(0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0);
  const row = Uint8Array.of(0, ...Buffer.from(colour, "hex"));
  const start = Uint8Array.of(0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a);
  const parts = [
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(row)), // Bun's own leaves out the header that this needs
    chunk("IEND", new Uint8Array()),
  ];
  return Buffer.concat([start, ...parts]);
};

/** A block of colour from one side of the paper to the other, `top` below its upper edge. Lengths are in points. */
export const bar = (color: string, width: number, height: number, top: number) => {
  const offset = (length: number) => Math.round(length * 12_700);
  return new ImageRun({
    type: "png",
    data: pixel(color),
    transformation: { width: width * PIXELS_PER_POINT, height: height * PIXELS_PER_POINT },
    altText: { name: "Bar", description: "" },
    floating: {
      horizontalPosition: { relative: "page", offset: 0 },
      verticalPosition: { relative: "page", offset: offset(top) },
      behindDocument: true,
    },
  });
};

const sha1 = (data: string) => new Bun.CryptoHasher("sha1").update(data).digest("hex");

export class Pictures {
  /** In base64, by the small text that the library has in place of each. */
  readonly files = new Map<string, string>();
  readonly #prepared;
  /** Of the text of the page, in points. */
  height;
  #count = 0;
  constructor(prepared: Prepared) {
    this.#prepared = prepared;
    this.height = prepared.options.height;
  }

  isInline(url: string) {
    return url in this.#prepared.inline;
  }

  /** Whether there is a picture of its own size, unlike a formula. */
  isIn(nodes: View[]): boolean {
    return nodes.some((node) =>
      node.type === "image"
        ? !this.isInline(node.url)
        : "children" in node && this.isIn(node.children),
    );
  }

  /** A document without one of its pictures does not get here. */
  #of(url: string) {
    const picture = this.#prepared.pictures[url];
    if (!picture) throw new Error(`no picture ${url}`);
    return picture;
  }

  /** In points, and how much of it is below the line of text. */
  sizeOf(image: Image, place: Pick<Place, "width" | "size">) {
    const { url } = image;
    const picture = this.#of(url);
    const inline = this.#prepared.inline[url];
    const own = inline
      ? {
          width: (inline.height * place.size * picture.width) / picture.height,
          height: inline.height * place.size,
        }
      : wantedSize(
          image,
          { width: picture.width / PIXELS_PER_POINT, height: picture.height / PIXELS_PER_POINT },
          place.width / 20,
        );
    const scale = Math.min(1, place.width / 20 / own.width, (TALLEST * this.height) / own.height);
    return {
      width: own.width * scale,
      height: own.height * scale,
      depth: (inline?.depth ?? 0) * place.size * scale,
    };
  }

  /** `lower` is how much of it is below the line of text, in points, if not what it says itself. */
  draw(image: Image, place: Place, lower?: number) {
    const { url, alt, title } = image;
    const picture = this.#of(url);
    const size = this.sizeOf(image, place);
    this.#count++;
    const pixels = (length: number) => Math.max(1, length * PIXELS_PER_POINT);
    const shared = {
      transformation: { width: pixels(size.width), height: pixels(size.height) },
      altText: {
        name: `Picture ${this.#count}`,
        description: forXml(alt ?? ""),
        ...(title && { title: forXml(title) }),
      },
    };
    const depth = Math.round((lower ?? size.depth) * 2);
    if (picture.type !== "svg") {
      const data = this.#standIn(picture.data);
      return new LoweredRun({ type: picture.type, data, ...shared }, depth);
    }
    const data = Buffer.from(picture.data, "base64");
    const fallback = { type: "png", data: this.#standIn(picture.bitmap) } as const;
    return new LoweredRun({ type: "svg", data, ...shared, fallback }, depth);
  }

  /** What the library gets for a picture. It would be slow with a large one, as it compresses and hashes each. */
  #standIn(data: string) {
    const own = sha1(data);
    this.files.set(own, data);
    return Buffer.from(own);
  }
}
