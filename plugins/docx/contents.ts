// Tables of contents of Word's own, which it can make again, with the numbers of pages, when asked to.
import {
  FileChild,
  ImportedXmlComponent,
  InternalHyperlink,
  Paragraph,
  type ParagraphChild,
  type Table,
} from "docx";
import type { Block } from "./blocks.ts";
import type { View } from "./prepared.ts";
import { fieldEnd, fieldStart, xml } from "./xml.ts";

type List = Extract<View, { type: "list" }>;
type Heading = Extract<View, { type: "heading" }>;
type Entry = { id: string; depth: number; title: View[] };

/** Those of the library count from 1. */
const FIRST_BOOKMARK = 1_000_000;
/** How many levels there are to be if the document does not say, as it has no headings further down. */
const USUAL_LEVELS = 3;

/** It has no numbers of pages until Word makes it again, as only Word knows them. */
class Contents extends FileChild {
  constructor(entries: Paragraph[]) {
    super("w:sdt");
    this.addChildElement(
      xml(
        '<w:sdtPr><w:docPartObj><w:docPartGallery w:val="Table of Contents"/><w:docPartUnique/></w:docPartObj></w:sdtPr>',
      ),
    );
    const content = new ImportedXmlComponent("w:sdtContent");
    for (const entry of entries) content.push(entry);
    this.addChildElement(content);
  }
}

// oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the library writes them all the same way
const made = (element: FileChild | ImportedXmlComponent): Block => ({ made: element as Table });
const mark = (text: string) => made(xml(text));

const childrenOf = (node: View) => ("children" in node ? node.children : []);

/** The headings, and the list itself, in the order of the document. */
const placesIn = (nodes: View[], list: List): Array<Heading | List> =>
  nodes.flatMap((node) =>
    node === list || node.type === "heading" ? [node] : placesIn(childrenOf(node), list),
  );

const entriesOf = (list: List, depths: Map<string, number>, level = 1): Entry[] =>
  list.children.flatMap(childrenOf).flatMap((node): Entry[] => {
    if (node.type === "list") return entriesOf(node, depths, level + 1);
    const link = childrenOf(node).find((child) => child.type === "link");
    if (link?.type !== "link" || !link.target) return [];
    const { target: id, children: title } = link;
    return [{ id, title, depth: depths.get(id) ?? level }];
  });

type Drawing = {
  runs: (title: View[]) => ParagraphChild[];
  bookmark: (id: string) => string;
};

/** Those of one document. */
export class ContentsLists {
  #count = 0;
  #open: number[] = [];

  /** `nodes` is all of the document that the list is in, or of its part of a combined one. */
  add(list: List, nodes: View[], { runs, bookmark }: Drawing): Block[] {
    const places = placesIn(nodes, list);
    const at = places.indexOf(list);
    const headings = places.filter((place) => place.type === "heading");
    const entries = entriesOf(list, new Map(headings.map(({ id, depth }) => [id, depth])));
    if (!entries.length) return [];

    const listed = new Set(entries.map(({ id }) => id));
    const depths = entries.map(({ depth }) => depth);
    const [top, last] = [Math.min(...depths), Math.max(...depths)];
    const isCut = headings.some(({ id, depth }) => depth > last && !listed.has(id));
    const deepest = isCut ? last : Math.min(6, Math.max(last, top + USUAL_LEVELS - 1));
    // Word would list what is before too, such as the title of the document.
    const hasMore = places
      .slice(0, at)
      .some((place) => place.type === "heading" && place.depth >= top && place.depth <= deepest);
    const number = FIRST_BOOKMARK + this.#count++;
    const scope = `contents_${this.#count}`;
    const field = `TOC \\o "${top}-${deepest}" ${hasMore ? `\\b ${scope} ` : ""}\\h \\z \\u`;
    const paragraphs = entries.map(
      ({ id, depth, title }, index) =>
        new Paragraph({
          style: `TOC${depth}`,
          children: [
            ...(index === 0 ? fieldStart(field) : []),
            new InternalHyperlink({ anchor: bookmark(id), children: runs(title) }),
            ...(index === entries.length - 1 ? [fieldEnd()] : []),
          ],
        }),
    );
    const contents = made(new Contents(paragraphs));
    if (!hasMore) return [contents];
    this.#open.push(number);
    return [contents, mark(`<w:bookmarkStart w:id="${number}" w:name="${scope}"/>`)];
  }

  /** What goes at the end of what the lists since the last end are about. */
  end(): Block[] {
    return this.#open.splice(0).map((number) => mark(`<w:bookmarkEnd w:id="${number}"/>`));
  }
}
