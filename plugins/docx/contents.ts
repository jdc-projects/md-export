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
import type { Counts } from "./counts.ts";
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
const start = (id: number, name: string) =>
  made(xml(`<w:bookmarkStart w:id="${id}" w:name="${name}"/>`));
const end = (id: number) => made(xml(`<w:bookmarkEnd w:id="${id}"/>`));

const childrenOf = (node: View) => ("children" in node ? node.children : []);

/** The headings, and the list itself, in the order of the document. */
const placesIn = (nodes: View[], list: List): Array<Heading | List> =>
  nodes.flatMap((node) =>
    node === list || node.type === "heading" ? [node] : placesIn(childrenOf(node), list),
  );

const hasPlace = (node: View): boolean =>
  (node.type !== "notes" && Boolean(node.place)) || childrenOf(node).some(hasPlace);

/** Dots, or the number of the page that `target` is on. */
const isPageOf = (node: View, target: string) =>
  node.type === "text"
    ? Boolean(node.data?.filler) && !node.value
    : node.type === "link" &&
      Boolean(node.data?.page) &&
      node.target === target &&
      !node.children.length;

/** Nothing if there is anything that Word's own would leave out, as the role is only a hint. `depths` has what may be listed. */
const entriesOf = (list: List, depths: Pick<Map<string, number>, "get">): Entry[] | undefined => {
  if (list.ordered) return undefined;
  const entries: Entry[] = [];
  for (const item of list.children) {
    if (item.type !== "listItem" || typeof item.checked === "boolean") return undefined;
    const [line, below, ...more] = item.children;
    const [link, ...rest] = line?.type === "paragraph" ? line.children : [];
    if (link?.type !== "link" || !link.target || more.length) return undefined;
    const { target: id, children: title } = link;
    const depth = depths.get(id);
    if (depth === undefined || !rest.every((node) => isPageOf(node, id))) return undefined;
    entries.push({ id, title, depth });
    if (!below) continue;
    const inside = below.type === "list" ? entriesOf(below, depths) : undefined;
    if (!inside) return undefined;
    entries.push(...inside);
  }
  return entries;
};

/** Lists of captions, by Word's own field if it would list the same. */
export const captionsList = (
  list: List,
  counts: Counts,
  { runs, bookmark }: Pick<Drawing, "runs" | "bookmark">,
): Block[] | undefined => {
  const entries = entriesOf(list, { get: () => 1 });
  const counted = entries?.map(({ id }) => counts.at(id));
  const kind = counted?.[0]?.kind;
  if (!entries || !counted || !kind || list.children.some(hasPlace)) return undefined;
  const all = counts.all(kind);
  if (all.length !== counted.length || all.some((one, index) => one !== counted[index]))
    return undefined;
  return entries.map(({ id, title }, index) => ({
    paragraph: {
      style: "TableofFigures",
      children: [
        ...(index === 0 ? fieldStart(`TOC \\h \\z \\c "${kind}"`) : []),
        new InternalHyperlink({ anchor: bookmark(id), children: runs(title) }),
        ...(index === entries.length - 1 ? [fieldEnd()] : []),
      ],
    },
  }));
};

type Drawing = {
  runs: (title: View[]) => ParagraphChild[];
  bookmark: (id: string) => string;
  /** The places that start at the list. */
  starts: () => string[];
};

/** `nodes` is all of the document that the list is in, or of its part of a combined one. */
type Around = {
  nodes: View[];
  isPart: boolean;
  /** How many levels to list, if that is known. */
  depth: number | undefined;
};

/** Those of one document. */
export class ContentsLists {
  #count = 0;
  #open: number[] = [];

  /** Nothing if it has to be an ordinary list. */
  add(list: List, around: Around, { runs, bookmark, starts }: Drawing): Block[] | undefined {
    const places = placesIn(around.nodes, list);
    const at = places.indexOf(list);
    const after = places.slice(at).filter((place) => place.type === "heading");
    const entries = entriesOf(list, new Map(after.map(({ id, depth }) => [id, depth])));
    if (!entries?.length || list.children.some(hasPlace)) return undefined;

    const listed = new Set(entries.map(({ id }) => id));
    const depths = entries.map(({ depth }) => depth);
    const top = around.depth ? 1 : Math.min(...depths);
    const last = Math.max(...depths);
    const isCut = after.some(({ id, depth }) => depth > last && !listed.has(id));
    const usual = isCut ? last : Math.min(6, Math.max(last, top + USUAL_LEVELS - 1));
    const levels = `${top}-${around.depth ?? usual}`;
    // Word would list the headings before it too, such as the title of the document, and those of other parts.
    const isLimited = around.isPart || at > 0;
    const scope = `contents_${this.#count + 1}`;
    const field = `TOC \\o "${levels}" ${isLimited ? `\\b ${scope} ` : ""}\\h \\z \\u`;
    // Word replaces all that is in the list, so links to it need a place before it.
    const marks = starts().flatMap((id) => {
      const number = this.#number();
      return [start(number, bookmark(id)), end(number)];
    });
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
    const contents = [...marks, made(new Contents(paragraphs))];
    this.#count++;
    if (!isLimited) return contents;
    const number = this.#number();
    this.#open.push(number);
    return [...contents, start(number, scope)];
  }

  #next = FIRST_BOOKMARK;
  #number() {
    return this.#next++;
  }

  /** What goes at the end of what the lists since the last end are about. */
  end(): Block[] {
    return this.#open.splice(0).map(end);
  }
}
