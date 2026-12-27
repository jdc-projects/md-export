// Pictures, as large as in a PDF.
import { ImageRun, ImportedXmlComponent, XmlComponent } from "docx";
import type { Prepared, View } from "./prepared.ts";
import type { Place } from "./place.ts";
import { clean } from "./text.ts";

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

export class Pictures {
  readonly #prepared;
  #count = 0;
  constructor(prepared: Prepared) {
    this.#prepared = prepared;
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

  /** In points, and how much of it is below the line of text. */
  sizeOf(url: string, place: Pick<Place, "width" | "size">) {
    const picture = this.#prepared.pictures[url];
    if (!picture) return undefined;
    const inline = this.#prepared.inline[url];
    const own = inline
      ? {
          width: (inline.height * place.size * picture.width) / picture.height,
          height: inline.height * place.size,
        }
      : { width: picture.width / PIXELS_PER_POINT, height: picture.height / PIXELS_PER_POINT };
    const scale = Math.min(
      1,
      place.width / 20 / own.width,
      (TALLEST * this.#prepared.options.height) / own.height,
    );
    return {
      width: own.width * scale,
      height: own.height * scale,
      depth: (inline?.depth ?? 0) * place.size * scale,
    };
  }

  draw(url: string, alt: string | null, title: string | null, place: Place) {
    const picture = this.#prepared.pictures[url];
    const size = this.sizeOf(url, place);
    if (!picture || !size) return undefined;
    this.#count++;
    const pixels = (length: number) => Math.max(1, length * PIXELS_PER_POINT);
    const shared = {
      data: Buffer.from(picture.data, "base64"),
      transformation: { width: pixels(size.width), height: pixels(size.height) },
      altText: {
        name: `Picture ${this.#count}`,
        description: clean(alt ?? ""),
        ...(title && { title: clean(title) }),
      },
    };
    const depth = Math.round(size.depth * 2);
    if (picture.type !== "svg") return new LoweredRun({ type: picture.type, ...shared }, depth);
    const fallback = { type: "png", data: Buffer.from(picture.bitmap, "base64") } as const;
    return new LoweredRun({ type: "svg", ...shared, fallback }, depth);
  }
}
