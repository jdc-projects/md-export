// Turns the nodes of a document into what Word has for them.
import {
  Bookmark,
  BookmarkEnd,
  BookmarkStart,
  type HeadingLevel,
  type IParagraphOptions,
  type ParagraphChild,
  TextRun,
} from "docx";
import type { Problem } from "../../crates/md-export-contract/types/1/render-response.ts";
import { type Block, finish, onNewPage, space } from "./blocks.ts";
import { captionsList, ContentsLists } from "./contents.ts";
import { Counts } from "./counts.ts";
import { bookmarkOf } from "./links.ts";
import { Lists } from "./lists.ts";
import { Notes } from "./notes.ts";
import { Pictures } from "./pictures.ts";
import { type Place, roomIn } from "./place.ts";
import { childrenOf, type Of, type Prepared, type View } from "./prepared.ts";
import { Boxes, CODE_PADDING, FILL_PADDING, points } from "./styles.ts";
import { textRuns } from "./text.ts";
import type { Theme } from "./theme.ts";
import { callout, drawColumns, drawGroup, drawQuote } from "./write/boxes.ts";
import { dotsTo, indented } from "./write/lines.ts";
import { drawList, marked } from "./write/lists.ts";
import { drawTable } from "./write/tables.ts";
import { inline, runsOf, textOf } from "./write/text.ts";

/** The library's own bookmarks count on from one document to the next. */
class Mark extends Bookmark {
  override readonly start;
  override readonly end;
  constructor(id: string, children: ParagraphChild[], number: number) {
    super({ id, children });
    this.start = new BookmarkStart(id, number);
    this.end = new BookmarkEnd(number);
  }
}

export class Writer {
  readonly boxes;
  readonly lists;
  readonly notes;
  readonly #contents = new ContentsLists();
  readonly counts;
  readonly warnings: Problem[] = [];
  readonly prepared;
  readonly theme;
  /** That of what is in no other block. */
  page: Place;
  /** The width of the text of a page and of large headings, in points. */
  line = 0;
  readonly #pages;
  readonly pictures;
  readonly isRightToLeft;
  /** The names that Word has for the headings, by ID. */
  readonly #bookmarks = new Map<string, string>();
  #marks = 0;
  /** The IDs of places that start with the next paragraph. */
  #places: string[] = [];
  /** Word's own have no look of links. */
  isInContents = false;
  isInLink = false;
  /** The ID of the place that the link around this leads to. */
  target: string | null = null;
  #isAfterTitle = false;
  isInNote = false;
  /** Whether Word cannot count the headings itself, as a paragraph has only one number or bullet. */
  readonly #hasNumberInText;

  constructor(prepared: Prepared, theme: Theme, name: string, isRightToLeft: boolean) {
    this.prepared = prepared;
    this.theme = theme;
    this.#hasNumberInText = hasHeadingAtMark(prepared.root);
    this.boxes = new Boxes(theme);
    const { options } = prepared;
    const pageOf = ({ line, height }: { line: number; height: number }) => {
      const width = points(line - theme.indent);
      const place = { indent: 0, width, depth: 0, isTight: false, size: options.font_size };
      return { line, height, place };
    };
    this.#pages = { upright: pageOf(options), turned: options.turned && pageOf(options.turned) };
    this.page = this.#pages.upright.place;
    this.pictures = new Pictures(prepared);
    this.turn(false);
    this.isRightToLeft = isRightToLeft;
    this.lists = new Lists(prepared.options.font_size, name);
    this.notes = new Notes(prepared, this.mark.bind(this));
    this.counts = new Counts(prepared.root);
  }

  /** What comes next is on pages that are on their side, or not. */
  turn(isTurned: boolean) {
    const { upright, turned } = this.#pages;
    const { line, height, place } = (isTurned && turned) || upright;
    this.line = line;
    this.page = place;
    this.pictures.height = height;
  }

  /** `next` is what comes after them. */
  blocks(nodes: View[], place: Place, next?: View): Block[] {
    return nodes.flatMap((node, index) => {
      const { space: before, newPage } = node.data ?? {};
      const isSubtitle = node.data?.role === "subtitle";
      const isLead =
        place === this.page && node.type === "paragraph" && !isSubtitle && this.#isAfterTitle;
      const drawn = isLead ? this.#lead(node, place) : this.block(node, place);
      const hasSubtitle = (nodes[index + 1] ?? next)?.data?.role === "subtitle";
      const own = hasSubtitle ? drawn.map((block) => this.#aboveSubtitle(block)) : drawn;
      if (place === this.page && !isSubtitle)
        this.#isAfterTitle = node.type === "heading" && node.depth === 1;
      const blocks = before ? [space(before, this.prepared.options.font_size), ...own] : own;
      return newPage ? onNewPage(blocks) : blocks;
    });
  }

  /** Word adds up the space below a paragraph and that above the next, so the first has all of it. */
  #aboveSubtitle(block: Block): Block {
    if (!("paragraph" in block)) return block;
    const { subtitle, spacing = 1 } = this.theme.design;
    const after = points(this.page.size * (subtitle?.above ?? 0.3) * (spacing ?? 1));
    return { ...block, paragraph: { ...block.paragraph, spacing: { after } } };
  }

  /** The paragraph after the title. */
  #lead(node: Of<"paragraph">, place: Place): Block[] {
    const { lead } = this.theme.design.body ?? {};
    if (!lead) return this.block(node, place);
    const own = this.block(node, { ...place, size: place.size * (lead.size ?? 1) });
    return own.map((block) =>
      "paragraph" in block && !block.paragraph.style
        ? { ...block, paragraph: { ...block.paragraph, style: "Lead" } }
        : block,
    );
  }

  /** The notes by number, in the order that the text refers to them. */
  footnotes() {
    this.isInNote = true;
    const notes = this.notes.names.map((name, index) => {
      const nodes = this.prepared.notes[name]?.children ?? [];
      const [first, ...more] = this.blocks(nodes, { ...this.page }).map(asNote);
      // The library puts the number in the first paragraph.
      const start: Block[] =
        first && "paragraph" in first
          ? [withSpace(first.paragraph)]
          : [withSpace(NOTE), ...(first ? [first] : [])];
      return [index + 1, { children: finish([...start, ...more]) }] as const;
    });
    this.isInNote = false;
    return Object.fromEntries(notes);
  }

  bookmark(id: string) {
    const known = this.#bookmarks.get(id);
    if (known) return known;
    const name = bookmarkOf(id, this.#bookmarks.size + 1);
    this.#bookmarks.set(id, name);
    return name;
  }

  /** What a list of contents says of a heading. */
  #title(nodes: View[]) {
    this.isInContents = true;
    const runs = runsOf(this, nodes, this.page);
    this.isInContents = false;
    return runs;
  }

  /** The part of the document that has the list right in it, as Word's own cannot be in other blocks. */
  #around(list: View) {
    const { root } = this.prepared;
    const all = childrenOf(root);
    const parts = all.flatMap((node) => (node.type === "part" ? [node.children] : []));
    const part = parts.find((nodes) => nodes.includes(list));
    if (part) return { nodes: part, isPart: true, depth: undefined };
    if (!all.includes(list)) return undefined;
    // That of a combined document is the core's.
    const depth = parts.length ? this.prepared.options.contents_depth : undefined;
    return { nodes: all, isPart: false, depth };
  }

  /** What goes after all of a document: places that nothing else came after, and the end of what is listed. */
  end(): Block[] {
    const starts = this.starts();
    const places: Block[] = starts.length
      ? [{ paragraph: { style: "Gap", children: starts } }]
      : [];
    return [...places, ...this.#contents.end()];
  }

  mark(name: string, children: ParagraphChild[]): ParagraphChild {
    return new Mark(name, children, ++this.#marks);
  }

  /** Bookmarks for the places that start here. */
  starts() {
    return this.#places.splice(0).map((id) => this.mark(this.bookmark(id), []));
  }

  startsAt(node: View | undefined) {
    if (node?.type !== "notes" && node?.place) this.#places.push(node.place);
  }

  block(node: View, place: Place): Block[] {
    this.startsAt(node);
    switch (node.type) {
      case "root":
      case "part":
        return this.blocks(node.children, place);
      case "paragraph":
        return this.#paragraph(node, place);
      case "heading":
        return [this.#heading(node, place)];
      case "thematicBreak":
        return [
          {
            paragraph: {
              style: "HorizontalLine",
              children: this.starts(),
              ...indented(place),
            },
          },
        ];
      case "blockquote":
        return [drawQuote(this, node, place)].flat();
      case "list": {
        const around = node.data?.role === "contents" && this.#around(node);
        const contents =
          around &&
          this.#contents.add(node, around, {
            runs: (title) => this.#title(title),
            bookmark: (id) => this.bookmark(id),
            starts: () => this.#places.splice(0),
          });
        const captions =
          node.data?.role === "captions" &&
          captionsList(node, this.counts, {
            runs: (title) => this.#title(title),
            bookmark: (id) => this.bookmark(id),
          });
        return contents || captions || drawList(this, node, place);
      }
      case "code":
        return [this.#code(node, place)];
      case "table":
        return [drawTable(this, node, place)];
      case "containerDirective":
        if (node.data?.columns?.length) return drawColumns(this, node, node.data.columns, place);
        if (node.data?.group && node.data.marker === "") return drawGroup(this, node, place);
        return typeof node.data?.marker === "string"
          ? marked(this, node, node.data.marker, place)
          : [callout(this, node, place)];
      // Their parents draw these.
      case "listItem":
      case "tableRow":
      case "tableCell":
      case "footnoteDefinition":
      case "notes":
        return [];
      default:
        return [
          {
            paragraph: {
              children: [...this.starts(), ...inline(this, node, place, {})],
              ...indented(place),
            },
          },
        ];
    }
  }

  /** What a paragraph has by where it is. */
  #lines(node: View, place: Place) {
    return { ...indented(place), alignment: this.side(node.data?.align), ...dotsTo(node, place) };
  }

  #paragraph(node: Of<"paragraph">, place: Place): Block[] {
    const [first, ...more] = node.children;
    const children = runsOf(this, node.children, place);
    const lines = this.#lines(node, place);
    if (node.data?.role === "subtitle") {
      // Its look is that of the style, but for the colour of a block that it is on.
      const isOnBlock = place !== this.page && this.theme.heading(1).fill !== undefined;
      const color = isOnBlock ? colourIn(node, this.theme) : undefined;
      const beside = points(FILL_PADDING);
      const indent = isOnBlock ? { indent: { left: beside, right: beside } } : {};
      const isText = node.children.every((child) => isPlain(child));
      const children = isText
        ? textRuns(textOf(node), { color })
        : runsOf(this, node.children, place);
      return [{ paragraph: { style: "Subtitle", children, ...lines, ...indent } }];
    }
    if (node.data?.caption) return [{ paragraph: { style: "Caption", children, ...lines } }];
    if (first?.type !== "image" || more.length) return [{ paragraph: { children, ...lines } }];
    if (this.pictures.isInline(first.url))
      return [
        { paragraph: { style: lines.alignment ? undefined : "Formula", children, ...lines } },
      ];
    return [{ paragraph: { children, ...lines } }];
  }

  #heading(node: Of<"heading">, place: Place): Block {
    const size = this.theme.headingSize(node.depth, place.size);
    const isOut = place !== this.page && this.theme.isOut(node.depth);
    const block = this.theme.block(this.theme.heading(node.depth));
    const number = node.data?.number;
    const isText = number && this.#hasNumberInText;
    const text: View[] = isText ? [{ type: "text", value: `${number}\u00A0` }] : [];
    const children = runsOf(this, [...text, ...node.children], { ...place, size, block });
    const heading: (typeof HeadingLevel)[keyof typeof HeadingLevel] =
      HEADINGS[node.depth - 1] ?? "Heading6";
    const id = this.bookmark(node.id);
    return {
      paragraph: {
        heading,
        children: [this.mark(id, children)],
        ...(isOut && { indent: { left: place.indent } }),
        ...(number && !isText && { numbering: this.lists.heading(number) }),
        ...this.#lines(node, place),
      },
    };
  }

  #code(node: Of<"code">, place: Place): Block {
    const lines = node.drawn.flatMap((line, index) => [
      ...(index ? [new TextRun({ break: 1 })] : []),
      ...line.flatMap(({ text, colour, bold, italic, underline }) =>
        textRuns(text, {
          color: colour?.slice(1).toUpperCase(),
          bold: bold || undefined,
          italics: italic || undefined,
          underline: underline ? {} : undefined,
        }),
      ),
    ]);
    const starts = this.starts();
    if (node.end) this.#places.push(node.end);
    const children = [...starts, ...lines, ...this.starts()];
    const room = roomIn(place.width, points(CODE_PADDING));
    const indent = { left: place.indent + room, right: room };
    return {
      paragraph: {
        style: "CodeBlock",
        bidirectional: this.isRightToLeft ? false : undefined,
        children,
        ...((place.indent || room < points(CODE_PADDING)) && { indent }),
      },
    };
  }

  /** In text from right to left, Word takes `left` as where a line starts. */
  side(align: "left" | "center" | "right" | null | undefined) {
    if (!align || align === "center" || !this.isRightToLeft) return align ?? undefined;
    return align === "left" ? "right" : "left";
  }
}

const HEADINGS = ["Heading1", "Heading2", "Heading3", "Heading4", "Heading5", "Heading6"] as const;
/** Whether a heading starts beside a bullet, a number or a marker. */
const hasHeadingAtMark = (node: View): boolean => {
  if (!("children" in node)) return false;
  const isMarked = node.type === "listItem" || Boolean(node.data?.marker);
  return (isMarked && startsWithHeading(node.children)) || node.children.some(hasHeadingAtMark);
};
const startsWithHeading = ([first]: View[]): boolean =>
  first !== undefined &&
  (first.type === "heading" || ("children" in first && startsWithHeading(first.children)));
const NOTE: IParagraphOptions = { style: "FootnoteText" };
const asNote = (block: Block): Block =>
  !("paragraph" in block) || block.paragraph.style || block.paragraph.heading
    ? block
    : { ...block, paragraph: { ...block.paragraph, ...NOTE } };
/** Between the number of a note and its text. */
const withSpace = (paragraph: IParagraphOptions): Block => ({
  paragraph: {
    ...paragraph,
    children: [new TextRun({ text: " " }), ...(paragraph.children ?? [])],
  },
});

/** Whether it is only a text, in bold or italics if at all. */
const isPlain = (node: View): boolean =>
  node.type === "text" ||
  ((node.type === "strong" || node.type === "emphasis") && node.children.every(isPlain));

/** The first that any text in it has. */
const colourIn = (node: View, theme: Theme): string | undefined => {
  const own = node.data?.look?.colour;
  if (own) return theme.colour(own);
  return childrenOf(node)
    .map((child) => colourIn(child, theme))
    .find(Boolean);
};
