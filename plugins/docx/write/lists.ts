// Lists, and what else has a marker.
import { CheckBox, type IParagraphOptions, Tab, TextRun } from "docx";
import type { Block } from "../blocks.ts";
import { type Place, roomIn } from "../place.ts";
import type { Of, View } from "../prepared.ts";
import { points } from "../styles.ts";
import type { Writer } from "../write.ts";

const TASK_INDENT = 1.6;
const BARE_INDENT = 1.2;
const isCaptioned = (node: View | undefined): node is Of<"containerDirective"> =>
  node?.type === "containerDirective" && node.children.some((child) => child.data?.caption);
const isCaption = (block: Block) => "paragraph" in block && block.paragraph.style === "Caption";
/** Between a caption and what it is of. */
const CAPTION_GAP = points(5);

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

/** Its marker is a bullet. One that a reader could open elsewhere is always open, as Word can only fold headings. */
export const marked = (
  writer: Writer,
  node: Of<"containerDirective">,
  mark: string,
  place: Place,
): Block[] => {
  const value = node.attributes.title;
  const label: View[] = value ? [{ type: "paragraph", children: [{ type: "text", value }] }] : [];
  const children = [...label, ...node.children];
  if (!mark) {
    const blocks = writer.blocks(children, { ...place });
    return isCaptioned(node) ? withCaption(blocks) : blocks;
  }
  const [start] = children;
  const { hanging, numbering } = writer.lists.add({
    ordered: false,
    start: 1,
    count: 1,
    mark,
    scale: start?.type === "heading" ? writer.theme.headingSize(start.depth, 1) : 1,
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
  return drawItem(writer, { type: "listItem", checked: null, children }, inside, first);
};

export const drawList = (writer: Writer, node: Of<"list">, place: Place): Block[] => {
  const items = node.children.filter((item) => item.type === "listItem");
  const mark = node.data?.marker ?? undefined;
  const ordered = node.ordered && mark === undefined;
  // Without a marker, only a list in another is further in.
  const list =
    mark === ""
      ? { hanging: place.depth ? roomIn(place.width, points(place.size * BARE_INDENT)) : 0 }
      : writer.lists.add({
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
    writer.startsAt(item);
    return drawItem(writer, item, inside, {
      ...first,
      contextualSpacing: node.spread ? false : undefined,
    });
  });
  const last = blocks.at(-1);
  if (last && "paragraph" in last) last.isTight = place.isTight;
  return blocks;
};

/** `first` is what the paragraph with the bullet or number has. */
const drawItem = (
  writer: Writer,
  item: Of<"listItem">,
  place: Place,
  first: IParagraphOptions,
): Block[] => {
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
  const [head, ...more] = start ? writer.block(start, place) : [];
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
          paragraph: { ...first, children: [...writer.starts(), ...box], keepNext: true },
          isTight: true,
        },
        ...(head ? [head] : []),
        ...more,
      ];
  const others = writer
    .blocks(rest, place)
    .map((block): Block =>
      !("paragraph" in block) || block.paragraph.style || block.paragraph.heading
        ? block
        : { paragraph: { style: "ListContinue", ...block.paragraph }, isTight },
    );
  return [...blocks, ...others];
};
