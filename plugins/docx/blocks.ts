// What is in a page, a cell or a note, one below the other, and the space between.
import { type IParagraphOptions, type ITableOptions, Paragraph, Table } from "docx";
import { GAP_HEIGHT, points } from "./styles.ts";

export type Block =
  | { table: ITableOptions }
  /** What the library has no options for, as one of the kinds that its types let be anywhere. */
  | { made: Table }
  /** `isTight` is without space before the next, and `isOpen` is one quote with it. */
  | { paragraph: IParagraphOptions; isTight?: boolean; isOpen?: boolean };

const GAP: Block = { paragraph: { style: "Gap" } };
/** Word draws two of these in a row as one. */
const JOINED = ["CodeBlock", "Quote"];

const isTable = (block: Block | undefined) => block !== undefined && "table" in block;
const styleOf = (block: Block | undefined) =>
  block && "paragraph" in block ? block.paragraph.style : undefined;

/** Puts a gap wherever Word needs a paragraph, or would join what is apart. */
const withGaps = (blocks: Block[]) =>
  blocks.flatMap((block, index) => {
    const next = blocks[index + 1];
    const style = styleOf(block);
    const isOpen = "paragraph" in block && block.isOpen;
    const isJoined =
      !isOpen && style !== undefined && JOINED.includes(style) && style === styleOf(next);
    if (isJoined && "paragraph" in block)
      return [{ paragraph: { ...block.paragraph, spacing: { after: 0 } } }, GAP];
    const isLast = !next && "made" in block;
    return isTable(block) || isLast ? [block, GAP] : [block];
  });

/** `after` is the space that the last paragraph leaves, if not that of its style. */
export const finish = (blocks: Block[], after?: number) => {
  const all = withGaps(blocks.length ? blocks : [{ paragraph: {} }]);
  return all.map((block, index) => {
    if ("made" in block) return block.made;
    if ("table" in block) return new Table(block.table);
    const { paragraph, isTight } = block;
    const next = all[index + 1];
    // Word leaves out the space by itself only between paragraphs of one style.
    const isClose = isTight && next && styleOf(next) !== paragraph.style;
    const space = isClose ? 0 : next ? undefined : after;
    return new Paragraph(
      space === undefined
        ? paragraph
        : { ...paragraph, spacing: { ...paragraph.spacing, after: space } },
    );
  });
};

/** Space of its own before what comes next, as a multiple of the `size` of text, of which the gap itself takes some. */
export const space = (times: number, size: number): Block => ({
  paragraph: { style: "Gap", spacing: { before: points(Math.max(0, times - GAP_HEIGHT) * size) } },
});

export const onNewPage = ([first, ...more]: Block[]): Block[] => {
  if (!first) return [];
  if (!("paragraph" in first))
    return [{ paragraph: { style: "Gap", pageBreakBefore: true } }, first, ...more];
  return [{ ...first, paragraph: { ...first.paragraph, pageBreakBefore: true } }, ...more];
};
