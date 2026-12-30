// Turns the nodes of a document into what Word has for them.
import {
  Bookmark,
  PageNumber,
  Paragraph,
  Table,
  CheckBox,
  ExternalHyperlink,
  type HeadingLevel,
  InternalHyperlink,
  type IParagraphOptions,
  type ParagraphChild,
  TableCell,
  TableRow,
  Tab,
  TextRun,
} from "docx";
import type { Band, Piece, Style } from "../../crates/md-export-contract/types/1/render-request.ts";
import type { Problem } from "../../crates/md-export-contract/types/1/render-response.ts";
import { type Block, finish, onNewPage, space } from "./blocks.ts";
import { captionsList, ContentsLists } from "./contents.ts";
import { Counts, numberIn } from "./counts.ts";
import { addressOf, bookmarkOf } from "./links.ts";
import { Lists } from "./lists.ts";
import { coloured, isKeyAt, styled, stylesOf } from "./look.ts";
import { Notes } from "./notes.ts";
import { bar, Pictures } from "./pictures.ts";
import { type Look, type Place, roomIn } from "./place.ts";
import type { Prepared, View } from "./prepared.ts";
import {
  Boxes,
  cellLook,
  cellPadding,
  CODE_PADDING,
  codeSize,
  halves,
  linkLook,
  barOf,
  FURTHEST,
  type OwnBox,
  points,
  quoteIndent,
  shade,
} from "./styles.ts";
import { columnsOf, stretched } from "./tables.ts";
import { clean, runsLeft, textRuns, widthOf } from "./text.ts";
import type { Theme } from "./theme.ts";
import { field } from "./xml.ts";

type Of<Type extends View["type"]> = Extract<View, { type: Type }>;

/** Longer ones make Word say that the file is broken. */
const LONGEST_TIP = 260;
const HEADINGS = ["Heading1", "Heading2", "Heading3", "Heading4", "Heading5", "Heading6"] as const;
const TASK_INDENT = 1.6;
const BARE_INDENT = 1.2;
/** Between keys, as Word would draw one box around both. */
const THIN_SPACE = "\u2009";
/** At both ends of a badge, in its colour. No line breaks there. */
const BADGE_SPACE = "\u202f";

export class Writer {
  readonly boxes;
  readonly lists;
  readonly notes;
  readonly #contents = new ContentsLists();
  readonly #counts;
  readonly warnings: Problem[] = [];
  readonly #prepared;
  readonly #theme;
  /** That of what is in no other block. */
  readonly page: Place;
  readonly #pictures;
  readonly #isRightToLeft;
  /** The names that Word has for the headings, by ID. */
  readonly #bookmarks = new Map<string, string>();
  /** The IDs of places that start with the next paragraph. */
  #places: string[] = [];
  /** Word's own have no look of links. */
  #isInContents = false;
  #isInLink = false;
  /** The ID of the place that the link around this leads to. */
  #target: string | null = null;
  #isAfterTitle = false;
  #isInNote = false;
  /** Whether Word cannot count the headings itself, as a paragraph has only one number or bullet. */
  readonly #hasNumberInText;

  constructor(prepared: Prepared, theme: Theme, name: string, isRightToLeft: boolean) {
    this.#prepared = prepared;
    this.#theme = theme;
    this.#hasNumberInText = hasHeadingAtMark(prepared.root);
    this.boxes = new Boxes(theme);
    const { line, font_size: size } = prepared.options;
    const width = points(line - theme.indent);
    this.page = { indent: 0, width, depth: 0, isTight: false, size };
    this.#pictures = new Pictures(prepared);
    this.#isRightToLeft = isRightToLeft;
    this.lists = new Lists(prepared.options.font_size, name);
    this.notes = new Notes(prepared);
    this.#counts = new Counts(prepared.root);
  }

  blocks(nodes: View[], place: Place): Block[] {
    return nodes.flatMap((node) => {
      const { space: before, newPage } = node.data ?? {};
      const isLead = place === this.page && node.type === "paragraph" && this.#isAfterTitle;
      const own = isLead ? this.#lead(node, place) : this.#block(node, place);
      if (place === this.page) this.#isAfterTitle = node.type === "heading" && node.depth === 1;
      const blocks = before ? [space(before, this.#prepared.options.font_size), ...own] : own;
      return newPage ? onNewPage(blocks) : blocks;
    });
  }

  /** A header or footer: a table, so that each side has a place of its own however much there is. */
  band(band: Band, side: "top" | "bottom") {
    const { options } = this.#prepared;
    const { indent } = this.#theme;
    const size = options.font_size * band.size;
    const width = points(options.line);
    const look = {
      size: halves(size),
      color: band.colour ? this.#theme.colour(band.colour) : this.#theme.tones.quiet,
      bold: band.weight === "bold",
    };
    const slots = [band.left ?? [], band.middle ?? [], band.right ?? []];
    const natural = slots.map((slot) => Math.max(1, this.#widthOf(slot, size)));
    const [left = 1, middle = 1, right = 1] = natural;
    const isCentred = slots[1]?.length;
    const shares = isCentred
      ? [Math.max(left, right), middle, Math.max(left, right)]
      : [left, 0, right];
    const all = shares.reduce((sum, share) => sum + share, 0);
    const cells = slots.flatMap((slot, index) => {
      const share = Math.floor((width * (shares[index] ?? 0)) / all);
      return share ? [{ slot, share, alignment: SIDES[index] }] : [];
    });
    const place: Place = { ...this.page, size, width: Math.floor(width * 0.4) };
    const line = band.line ? this.#theme.edge(band.line) : undefined;
    const edge = line && { ...line, space: 0 };
    const pad = edge ? { [side === "top" ? "bottom" : "top"]: 100 } : {};
    const table = new Table({
      style: "Columns",
      width: { size: width, type: "dxa" },
      columnWidths: cells.map(({ share }) => share),
      layout: "fixed",
      rows: [
        new TableRow({
          children: cells.map(
            ({ slot, share, alignment }) =>
              new TableCell({
                width: { size: share, type: "dxa" },
                verticalAlign: "center",
                margins: pad,
                ...(edge && { borders: { [side === "top" ? "bottom" : "top"]: edge } }),
                children: [
                  new Paragraph({
                    alignment,
                    spacing: { before: 0, after: 0, line: 240 },
                    children: slot.flatMap((piece) =>
                      this.#piece(piece, { ...place, width: Math.min(place.width, share) }, look),
                    ),
                  }),
                ],
              }),
          ),
        }),
      ],
      ...this.#tablePlace({ ...place, indent: -points(indent) }),
    });
    const thick = band.bar?.width ?? (band.bar ? 0.75 : 0);
    const { margin } = options.bottom;
    const top = side === "top" ? 0 : options.top.margin + options.height + margin - thick;
    const color = this.#theme.edge(band.bar, this.#theme.tones.text)?.color;
    const bars = thick && color ? [bar(color, options.width, thick, top)] : [];
    return [
      ...(slots.some((slot) => slot.length) ? [table] : []),
      new Paragraph({ style: "Gap", children: bars }),
    ];
  }

  #widthOf(pieces: Piece[], size: number) {
    return pieces.reduce((sum, piece) => {
      if ("text" in piece) return sum + widthOf(piece.text) * size;
      if ("page" in piece) return sum + 2 * size;
      const { url, height } = piece.image;
      const picture = this.#prepared.pictures[url];
      return sum + (picture ? (height * picture.width) / picture.height : 0);
    }, 0);
  }

  #piece(piece: Piece, place: Place, look: Look): ParagraphChild[] {
    if ("text" in piece) return textRuns(piece.text, look);
    if ("page" in piece) {
      const number = piece.page === "number" ? PageNumber.CURRENT : PageNumber.TOTAL_PAGES;
      return [new TextRun({ ...look, children: [number] })];
    }
    const { url, alt, height } = piece.image;
    const image = {
      type: "image",
      url,
      title: null,
      alt,
      data: { height: (height * 96) / 72 },
    } as const;
    // So that text beside it is at its middle.
    const depth = Math.max(0, height / 2 - place.size * 0.35);
    const picture = this.#pictures.draw(image, place, depth);
    return picture ? [picture] : textRuns(alt, look);
  }

  /** The paragraph after the title. */
  #lead(node: Of<"paragraph">, place: Place): Block[] {
    const { lead } = this.#theme.design.body ?? {};
    if (!lead) return this.#block(node, place);
    const own = this.#block(node, { ...place, size: place.size * (lead.size ?? 1) });
    return own.map((block) =>
      "paragraph" in block && !block.paragraph.style
        ? { ...block, paragraph: { ...block.paragraph, style: "Lead" } }
        : block,
    );
  }

  /** The notes by number, in the order that the text refers to them. */
  footnotes() {
    this.#isInNote = true;
    const notes = this.notes.names.map((name, index) => {
      const nodes = this.#prepared.notes[name]?.children ?? [];
      const [first, ...more] = this.blocks(nodes, { ...this.page }).map(asNote);
      // The library puts the number in the first paragraph.
      const start: Block[] =
        first && "paragraph" in first
          ? [withSpace(first.paragraph)]
          : [withSpace(NOTE), ...(first ? [first] : [])];
      return [index + 1, { children: finish([...start, ...more]) }] as const;
    });
    this.#isInNote = false;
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
    this.#isInContents = true;
    const runs = this.#runs(nodes, this.page);
    this.#isInContents = false;
    return runs;
  }

  /** The part of the document that has the list right in it, as Word's own cannot be in other blocks. */
  #around(list: View) {
    const { root } = this.#prepared;
    const all = "children" in root ? root.children : [];
    const parts = all.flatMap((node) => (node.type === "part" ? [node.children] : []));
    const part = parts.find((nodes) => nodes.includes(list));
    if (part) return { nodes: part, isPart: true, depth: undefined };
    if (!all.includes(list)) return undefined;
    // That of a combined document is the core's.
    const depth = parts.length ? this.#prepared.options.contents_depth : undefined;
    return { nodes: all, isPart: false, depth };
  }

  /** What goes after all of a document: places that nothing else came after, and the end of what is listed. */
  end(): Block[] {
    const starts = this.#starts();
    const places: Block[] = starts.length
      ? [{ paragraph: { style: "Gap", children: starts } }]
      : [];
    return [...places, ...this.#contents.end()];
  }

  /** Bookmarks for the places that start here. */
  #starts() {
    return this.#places
      .splice(0)
      .map((id) => new Bookmark({ id: this.bookmark(id), children: [] }));
  }

  #startsAt(node: View | undefined) {
    if (node?.type !== "notes" && node?.place) this.#places.push(node.place);
  }

  #block(node: View, place: Place): Block[] {
    this.#startsAt(node);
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
              children: this.#starts(),
              ...indented(place),
            },
          },
        ];
      case "blockquote":
        return [this.#quote(node, place)].flat();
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
          captionsList(node, this.#counts, {
            runs: (title) => this.#title(title),
            bookmark: (id) => this.bookmark(id),
          });
        return contents || captions || this.#list(node, place);
      }
      case "code":
        return [this.#code(node, place)];
      case "table":
        return [this.#table(node, place)];
      case "containerDirective":
        if (node.data?.columns?.length) return this.#columns(node, node.data.columns, place);
        if (node.data?.group && node.data.marker === "") return this.#group(node, place);
        return typeof node.data?.marker === "string"
          ? this.#marked(node, node.data.marker, place)
          : [this.#callout(node, place)];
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
              children: [...this.#starts(), ...this.#inline(node, place, {})],
              ...indented(place),
            },
          },
        ];
    }
  }

  /** What a paragraph has by where it is. */
  #lines(node: View, place: Place) {
    return { ...indented(place), alignment: this.#side(node.data?.align), ...dotsTo(node, place) };
  }

  #paragraph(node: Of<"paragraph">, place: Place): Block[] {
    const [first, ...more] = node.children;
    const children = this.#runs(node.children, place);
    const lines = this.#lines(node, place);
    if (node.data?.caption) return [{ paragraph: { style: "Caption", children, ...lines } }];
    if (first?.type !== "image" || more.length) return [{ paragraph: { children, ...lines } }];
    if (this.#pictures.isInline(first.url))
      return [
        { paragraph: { style: lines.alignment ? undefined : "Formula", children, ...lines } },
      ];
    return [{ paragraph: { children, ...lines } }];
  }

  #heading(node: Of<"heading">, place: Place): Block {
    const size = this.#theme.headingSize(node.depth, place.size);
    const isOut = place !== this.page && this.#theme.isOut(node.depth);
    const block = this.#theme.block(this.#theme.heading(node.depth));
    const number = node.data?.number;
    const isText = number && this.#hasNumberInText;
    const text: View[] = isText ? [{ type: "text", value: `${number}\u00A0` }] : [];
    const children = this.#runs([...text, ...node.children], { ...place, size, block });
    const heading: (typeof HeadingLevel)[keyof typeof HeadingLevel] =
      HEADINGS[node.depth - 1] ?? "Heading6";
    const id = this.bookmark(node.id);
    return {
      paragraph: {
        heading,
        children: [new Bookmark({ id, children })],
        ...(isOut && { indent: { left: place.indent } }),
        ...(number && !isText && { numbering: this.lists.heading(number) }),
        ...this.#lines(node, place),
      },
    };
  }

  /** Word has no paragraph in another, so only quotes of plain text are paragraphs, and others boxes. */
  #quote(node: Of<"blockquote">, place: Place): Block | Block[] {
    const isPlain = node.children.every(
      (child) =>
        child.type === "paragraph" &&
        !child.data?.space &&
        !(child.children.length === 1 && child.children[0]?.type === "image"),
    );
    const wanted = points(quoteIndent(this.#prepared.options.font_size, this.#theme));
    const size = place.size * (this.#theme.design.quotes?.size ?? 1);
    // Word has no paragraph whose line is further from its text.
    const isFar = barOf(this.#theme) !== undefined && wanted > points(FURTHEST + 2);
    if (!isPlain || isFar) {
      const pad = this.#theme.design.quotes ? { left: wanted, right: 0 } : undefined;
      return this.#box(node, "QuoteBox", { ...place, size }, [], undefined, pad);
    }
    const room = roomIn(place.width, wanted);
    const indent = { left: place.indent + room };
    const inside = { ...place, width: place.width - room, size };
    return node.children.map((child, index) => {
      this.#startsAt(child);
      return {
        isOpen: index < node.children.length - 1,
        paragraph: {
          style: "Quote",
          children: this.#runs("children" in child ? child.children : [], inside),
          alignment: this.#side(child.data?.align),
          ...((place.indent || room < wanted) && { indent }),
          ...dotsTo(child, place),
        },
      };
    });
  }

  /** Its marker is a bullet. One that a reader could open elsewhere is always open, as Word can only fold headings. */
  #marked(node: Of<"containerDirective">, mark: string, place: Place): Block[] {
    const value = node.attributes.title;
    const label: View[] = value ? [{ type: "paragraph", children: [{ type: "text", value }] }] : [];
    const children = [...label, ...node.children];
    if (!mark) {
      const blocks = this.blocks(children, { ...place });
      return isCaptioned(node) ? withCaption(blocks) : blocks;
    }
    const [start] = children;
    const { hanging, numbering } = this.lists.add({
      ordered: false,
      start: 1,
      count: 1,
      mark,
      scale: start?.type === "heading" ? this.#theme.headingSize(start.depth, 1) : 1,
      depth: place.depth,
      indent: place.indent,
      width: place.width,
    });
    const inside: Place = {
      ...place,
      indent: place.indent + hanging,
      width: place.width - hanging,
      isTight: false,
    };
    const first = { style: "DetailsLabel", numbering };
    return this.#item({ type: "listItem", checked: null, children }, inside, first);
  }

  /** A table of one cell, as Word keeps only the lines of a row on one page. */
  #group(node: Of<"containerDirective">, place: Place): Block[] {
    const inside: View = { ...node, place: null, data: { marker: "" } };
    return this.#columns({ ...node, children: [inside] }, [1], place);
  }

  #callout(node: Of<"containerDirective">, place: Place): Block {
    const { style, look } = this.boxes.add(node.name, node.data?.look);
    return this.#box(node, style, place, this.#titleOf(node, look), look.band);
  }

  #titleOf({ attributes: { title } }: Of<"containerDirective">, { title: color }: OwnBox): Block[] {
    if (!title) return [];
    const children = [...this.#starts(), ...textRuns(title, { color })];
    return [{ paragraph: { style: "CalloutTitle", children } }];
  }

  /** A table for each row, as Word would draw the lines of a box that starts on a new page on the page before too. */
  #columns(node: Of<"containerDirective">, shares: number[], place: Place): Block[] {
    const count = shares.length;
    const gap = Math.min(points(place.size), Math.floor(place.width / (4 * count)));
    const all = shares.reduce((sum, share) => sum + share, 0);
    const room = place.width - gap * (count - 1);
    // An empty column between two keeps boxes apart.
    const widths = shares.flatMap((share, index) => [
      ...(index ? [gap] : []),
      Math.floor((room * share) / all),
    ]);
    return Array.from({ length: Math.ceil(node.children.length / count) }, (_, row) => {
      const children = widths.map((width, index) =>
        this.#cell(index % 2 ? undefined : node.children[row * count + index / 2], width, place),
      );
      return {
        table: {
          style: "Columns",
          width: { size: widths.reduce((sum, width) => sum + width, 0), type: "dxa" },
          columnWidths: widths,
          layout: "fixed",
          rows: [new TableRow({ children, cantSplit: true })],
          ...this.#tablePlace(place),
        },
      };
    });
  }

  /** A box is the cell itself, so that all in a row are as tall. */
  #cell(node: View | undefined, size: number, place: Place) {
    const width = { size, type: "dxa" } as const;
    if (!node) return new TableCell({ width, children: finish([], 0) });
    const inside = { ...place, indent: 0, width: size, isTight: false };
    if (node.type !== "containerDirective" || !isBox(node))
      return new TableCell({ width, children: finish(this.blocks([node], inside), 0) });
    this.#startsAt(node);
    const { own, cell } = cellLook(node.data?.look, this.#theme);
    // A cell has one background, so that of the title is only as wide as its paragraph.
    const title = this.#titleOf(node, own).map((block): Block =>
      own.band && "paragraph" in block
        ? { paragraph: { ...block.paragraph, shading: shade(own.band) } }
        : block,
    );
    const pad = Math.min(cellPadding("box"), Math.floor(size / 4 / boxesIn(node)));
    const blocks = [...title, ...this.blocks(node.children, { ...inside, width: size - 2 * pad })];
    const margins = { ...BOX_MARGINS, left: pad, right: pad };
    return new TableCell({ width, ...cell, margins, children: finish(blocks, 0) });
  }

  /** A table of one cell, which can hold anything. */
  #box(
    node: Extract<View, { children: View[] }>,
    style: string,
    place: Place,
    title: Block[] = [],
    band?: string,
    pad = { left: cellPadding("box"), right: cellPadding("box") },
  ): Block {
    const width = { size: place.width, type: "dxa" } as const;
    // Boxes in this one need room too.
    const most = Math.floor(place.width / 4 / boxesIn(node));
    const left = Math.min(pad.left, most);
    const right = Math.min(pad.right, most);
    const inside = { ...place, indent: 0, width: place.width - left - right, isTight: false };
    const own = this.blocks(node.children, inside);
    // A title on a block of colour is a row of its own.
    const isApart = band !== undefined && title.length > 0;
    const cell = new TableCell({ width, children: finish(isApart ? own : [...title, ...own], 0) });
    const head =
      isApart &&
      new TableRow({
        children: [
          new TableCell({
            width,
            shading: shade(band),
            margins: HEAD_MARGINS,
            children: finish(title, 0),
          }),
        ],
        cantSplit: true,
      });
    return {
      table: {
        style,
        width,
        columnWidths: [place.width],
        layout: "fixed",
        ...((left < pad.left || right < pad.right) && { margins: { left, right } }),
        // Columns that have to go on the next page would leave a sliver of the box on this one.
        rows: [
          ...(head ? [head] : []),
          new TableRow({
            children: [cell],
            cantSplit: Boolean(node.data?.group) || node.children.some(hasColumns),
          }),
        ],
        ...this.#tablePlace(place),
      },
    };
  }

  #tablePlace(place: Place) {
    return {
      ...(place.indent && { indent: { size: place.indent, type: "dxa" } as const }),
      visuallyRightToLeft: this.#isRightToLeft || undefined,
    };
  }

  #code(node: Of<"code">, place: Place): Block {
    const lines = node.lines.flatMap((line, index) => [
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
    const starts = this.#starts();
    if (node.end) this.#places.push(node.end);
    const children = [...starts, ...lines, ...this.#starts()];
    const room = roomIn(place.width, points(CODE_PADDING));
    const indent = { left: place.indent + room, right: room };
    return {
      paragraph: {
        style: "CodeBlock",
        bidirectional: this.#isRightToLeft ? false : undefined,
        children,
        ...((place.indent || room < points(CODE_PADDING)) && { indent }),
      },
    };
  }

  #list(node: Of<"list">, place: Place): Block[] {
    const items = node.children.filter((item) => item.type === "listItem");
    const mark = node.data?.marker ?? undefined;
    const ordered = node.ordered && mark === undefined;
    // Without a marker, only a list in another is further in.
    const list =
      mark === ""
        ? { hanging: place.depth ? roomIn(place.width, points(place.size * BARE_INDENT)) : 0 }
        : this.lists.add({
            ordered,
            mark,
            start: node.start ?? 1,
            count: items.length,
            depth: place.depth,
            indent: place.indent,
            width: place.width,
          });
    const blocks = items.flatMap((item) => {
      const isTask = item.checked !== null && !node.ordered;
      const room = isTask ? roomIn(place.width, points(place.size * TASK_INDENT)) : list.hanging;
      const inside: Place = {
        ...place,
        indent: place.indent + room,
        width: place.width - room,
        depth: place.depth + 1,
        isTight: !node.spread,
      };
      const lines =
        "numbering" in list ? { numbering: list.numbering } : { indent: { left: inside.indent } };
      const first: IParagraphOptions = isTask
        ? { style: "TaskList", indent: { left: inside.indent, hanging: room } }
        : { style: ordered ? "ListNumber" : "ListBullet", ...lines };
      this.#startsAt(item);
      return this.#item(item, inside, {
        ...first,
        contextualSpacing: node.spread ? false : undefined,
      });
    });
    const last = blocks.at(-1);
    if (last && "paragraph" in last) last.isTight = place.isTight;
    return blocks;
  }

  /** `first` is what the paragraph with the bullet or number has. */
  #item(item: Of<"listItem">, place: Place, first: IParagraphOptions): Block[] {
    const [start, ...rest] = item.children;
    // That of what has a caption, unless the caption is first.
    const top = isCaptioned(start) ? start.children[0] : start;
    const box =
      item.checked === null
        ? []
        : [
            new CheckBox({ checked: item.checked, alias: "Task" }),
            new TextRun({ children: [new Tab()] }),
          ];
    const isTight = place.isTight;
    const [head, ...more] = start ? this.#block(start, place) : [];
    // The bullet or number is on the first line, if there is text there.
    const hasText =
      head &&
      "paragraph" in head &&
      !top?.data?.caption &&
      (top?.type === "paragraph" || top?.type === "heading");
    const blocks: Block[] = hasText
      ? [
          {
            paragraph: {
              ...head.paragraph,
              ...first,
              style: head.paragraph.heading ? undefined : first.style,
              indent: first.indent,
              children: [...box, ...(head.paragraph.children ?? [])],
            },
            isTight,
          },
          ...more,
        ]
      : [
          {
            paragraph: { ...first, children: [...this.#starts(), ...box], keepNext: true },
            isTight: true,
          },
          ...(head ? [head] : []),
          ...more,
        ];
    const others = this.blocks(rest, place).map((block): Block =>
      !("paragraph" in block) || block.paragraph.style || block.paragraph.heading
        ? block
        : { paragraph: { style: "ListContinue", ...block.paragraph }, isTight },
    );
    return [...blocks, ...others];
  }

  #table(node: Of<"table">, place: Place): Block {
    const rows = node.children.map((row) => ("children" in row ? row.children : []));
    const { columns: own, padding, size } = columnsOf(rows, place, this.#pictures);
    const look = size < place.size ? { size: halves(size) } : {};
    const { width: wide, align: usual, stripes, header } = this.#theme.design.tables ?? {};
    const align = node.data?.align ?? (usual === "center" ? usual : undefined);
    // Programs do not agree on which side a narrow one is, where text runs from right to left.
    const isStretched = wide === "full" || (this.#isRightToLeft && align !== "center");
    const widths = isStretched ? stretched(own, place.width) : own;
    const hasHeader = !node.data?.headless;
    const cells = (row: View[], number: number) => {
      const block = number === 0 && hasHeader ? this.#theme.block(header ?? {}) : undefined;
      this.#startsAt(node.children[number]);
      return widths.map((width, index) => {
        const cell = row[index];
        this.#startsAt(cell);
        const inside = { ...place, indent: 0, size, width: width - 2 * padding, block };
        const children = cell && "children" in cell ? this.#runs(cell.children, inside, look) : [];
        const paragraph = {
          style: "TableText",
          alignment: this.#side(cell?.data?.align ?? node.align[index]),
          ...(cell && dotsTo(cell, inside)),
          // A header alone at the end of a page says nothing, and LibreOffice would lose the rows after it.
          keepNext: (number === 0 && hasHeader && rows.length > 1) || undefined,
          children,
        };
        return new TableCell({
          width: { size: width, type: "dxa" },
          children: finish([{ paragraph }]),
        });
      });
    };
    return {
      table: {
        style: "DocumentTable",
        tableLook: { firstRow: hasHeader, noHBand: !stripes, noVBand: true },
        width: { size: widths.reduce((all, width) => all + width, 0), type: "dxa" },
        columnWidths: widths,
        ...(padding < cellPadding("table") && { margins: { left: padding, right: padding } }),
        rows: rows.map((row, index) => {
          const isTall = this.#pictures.isIn(row);
          const isHeader = index === 0 && hasHeader;
          return new TableRow({
            children: cells(row, index),
            // It is there again on each page, so one with a picture would leave no room.
            tableHeader: (isHeader && !isTall) || undefined,
            cantSplit: isHeader || isTall || undefined,
          });
        }),
        alignment: isStretched ? undefined : align,
        ...this.#tablePlace(place),
      },
    };
  }

  /** In text from right to left, Word takes `left` as where a line starts. */
  #side(align: "left" | "center" | "right" | null | undefined) {
    if (!align || align === "center" || !this.#isRightToLeft) return align ?? undefined;
    return align === "left" ? "right" : "left";
  }

  #runs(nodes: View[], place: Place, look: Look = {}): ParagraphChild[] {
    const starts = this.#starts();
    const runs = nodes.flatMap((node, index) => {
      this.#startsAt(node);
      const runs = [...this.#starts(), ...this.#inline(node, place, look)];
      const isApart = isKeyAt(nodes[index - 1], -1) && isKeyAt(node, 0);
      return isApart ? [new TextRun(THIN_SPACE), ...runs] : runs;
    });
    return [...starts, ...runs];
  }

  #inline(node: View, place: Place, look: Look): ParagraphChild[] {
    switch (node.type) {
      case "text":
        return this.#text(node, place, look);
      case "inlineCode":
      case "inlineMath":
      case "math":
        return this.#text(node, place, look, "Code");
      case "emphasis":
        return this.#runs(node.children, place, { ...look, italics: true });
      case "strong":
        return this.#runs(node.children, place, { ...look, bold: true });
      case "delete":
        return this.#runs(node.children, place, { ...look, strike: true });
      case "break":
        return [new TextRun({ break: 1 })];
      case "link":
        return this.#link(node, place, look);
      case "image":
        return this.#image(node, place, look);
      case "footnoteReference":
        return this.#isInNote
          ? this.notes.again(node.identifier)
          : this.notes.refer(node.identifier);
      default:
        return "children" in node ? this.#runs(node.children, place, look) : [];
    }
  }

  #text(
    node: Of<"text" | "inlineCode" | "inlineMath" | "math">,
    place: Place,
    look: Look,
    own = look.style,
  ) {
    if (node.data?.filler) return [new TextRun({ children: [new Tab()] })];
    const styles = stylesOf(node);
    const style = styles.includes("kbd") ? "HTMLKeyboard" : own;
    // Text can only have one style.
    const link = look.style === "Hyperlink" && style !== look.style ? linkLook(this.#theme) : {};
    const scale = node.data?.look?.size;
    const around = place.size * (scale ?? 1);
    const isOther = around !== this.#prepared.options.font_size;
    const isCode = style === "HTMLKeyboard" || style === "Code";
    const size = isCode && isOther ? codeSize(around) : scale ? halves(around) : look.size;
    const all = {
      ...styled({ ...look, ...link, style, size }, styles, around),
      ...this.#onBlock(place, look, styles, style),
      ...coloured(node, this.#theme),
    };
    const { fill } = node.data?.look ?? {};
    const pad = (beside: string | undefined) =>
      fill ? [new TextRun({ ...all, text: BADGE_SPACE, rightToLeft: runsLeft(beside) })] : [];
    const runs = this.#counted(node, all) ?? textRuns(node.value, all);
    return [...pad(node.value[0]), ...runs, ...pad(node.value.at(-1))];
  }

  /** Text with a number that Word counts, or that says what such text does, so that both stay right when the file changes. */
  #counted(node: View & { value: string }, look: Look): ParagraphChild[] | undefined {
    if (this.#isInContents) return undefined;
    const own = this.#counts.of(node);
    if (own) {
      const {
        before,
        field: count,
        number,
      } = numberIn(node.value, own.kind, node.data?.count?.byChapter ?? false);
      const children = [...textRuns(before, look), ...field(count, number, look)];
      return [new Bookmark({ id: own.bookmark, children })];
    }
    const other = node.data?.label && this.#target ? this.#counts.at(this.#target) : undefined;
    return other && field(`REF ${other.bookmark} \\h \\* MERGEFORMAT`, node.value, look);
  }

  /** On a block of colour, the colours that links and backgrounds have elsewhere may be unreadable. */
  #onBlock({ block }: Place, look: Look, styles: Style[], style: string | undefined): Look {
    const isOnOwn = styles.includes("kbd") || styles.includes("mark");
    if (isOnOwn && this.#theme.hasDesign) return { color: this.#theme.tones.text };
    if (!block) return {};
    return {
      ...(look.style === "Hyperlink" && { color: block.ink }),
      ...(style === "Code" && { shading: shade(block.fill) }),
    };
  }

  #image(node: Of<"image">, place: Place, look: Look): ParagraphChild[] {
    const picture = this.#pictures.draw(node, place);
    return picture ? [picture] : textRuns(node.alt ?? "", look);
  }

  #link(node: Of<"link">, place: Place, look: Look): ParagraphChild[] {
    if (this.#isInContents || this.#isInLink) return this.#runs(node.children, place, look);
    if (node.data?.page && node.target) {
      const page = `PAGEREF ${this.bookmark(node.target)} \\h`;
      return field(page, node.children.map(textOf).join(""), look);
    }
    let link: string | undefined;
    try {
      link = node.target === null ? addressOf(node.url) : undefined;
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      this.warnings.push({ message, line: node.line, file: node.file });
      return this.#runs(node.children, place, look);
    }
    this.#isInLink = true;
    this.#target = node.target;
    const children = this.#runs(node.children, place, { ...look, style: "Hyperlink" });
    this.#isInLink = false;
    this.#target = null;
    if (link === undefined)
      return [new InternalHyperlink({ anchor: this.bookmark(node.target ?? ""), children })];
    const tip = clean(node.title ?? "");
    const tooltip = tip && tip.length <= LONGEST_TIP ? tip : undefined;
    return [new ExternalHyperlink({ link, children, tooltip })];
  }
}

const isCaptioned = (node: View | undefined): node is Of<"containerDirective"> =>
  node?.type === "containerDirective" && node.children.some((child) => child.data?.caption);
const isCaption = (block: Block) => "paragraph" in block && block.paragraph.style === "Caption";
/** On one page with its caption, and close to it. */
const withCaption = (blocks: Block[]): Block[] =>
  blocks.map((block, index) => {
    const next = blocks[index + 1];
    const isBeside = next && (isCaption(block) || isCaption(next));
    if (!isBeside || !("paragraph" in block)) return block;
    return {
      ...block,
      paragraph: {
        ...block.paragraph,
        keepNext: true,
        spacing: { ...block.paragraph.spacing, after: CAPTION_GAP },
      },
    };
  });

const fillersIn = (node: View): View[] =>
  node.data?.filler ? [node] : "children" in node ? node.children.flatMap(fillersIn) : [];

/** Where dots end: at the end of the line, or if there are several, with as much of it for each. */
const dotsTo = (node: View, { indent, width }: Place) => {
  const count = fillersIn(node).length;
  return (
    count && {
      tabStops: Array.from({ length: count }, (_, index) => ({
        type: "right" as const,
        leader: "dot" as const,
        position: Math.round(indent + (width * (index + 1)) / count),
      })),
    }
  );
};

const textOf = (node: View): string => {
  if ("value" in node) return node.value;
  return "children" in node ? node.children.map(textOf).join("") : "";
};

const HEAD_MARGINS = { top: points(3), bottom: points(3) };
const SIDES = ["start", "center", "end"] as const;

/** Whether a heading starts beside a bullet, a number or a marker. */
const hasHeadingAtMark = (node: View): boolean => {
  if (!("children" in node)) return false;
  const isMarked = node.type === "listItem" || Boolean(node.data?.marker);
  return (isMarked && startsWithHeading(node.children)) || node.children.some(hasHeadingAtMark);
};

const startsWithHeading = ([first]: View[]): boolean =>
  first !== undefined &&
  (first.type === "heading" || ("children" in first && startsWithHeading(first.children)));

/** Above and below what is in one, as in the style of a box. */
const BOX_MARGINS = { top: points(6), bottom: points(6) };

const indented = ({ indent }: Place) => (indent ? { indent: { left: indent } } : {});

/** Between a caption and what it is of. */
const CAPTION_GAP = points(5);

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

/** How many are in each other, with this one. */
const boxesIn = (node: View): number => {
  const inside = "children" in node ? Math.max(0, ...node.children.map(boxesIn)) : 0;
  return inside + (isBox(node) ? 1 : 0);
};
const isBox = (node: View) =>
  node.type === "blockquote" ||
  (node.type === "containerDirective" &&
    typeof node.data?.marker !== "string" &&
    !hasColumns(node));
const hasColumns = (node: View) =>
  node.type === "containerDirective" && Boolean(node.data?.columns?.length);
