// The title and list of contents of a combined document.
import { FileChild, ImportedXmlComponent, InternalHyperlink, Paragraph } from "docx";
import type { Options, View } from "./prepared.ts";
import { textRuns } from "./text.ts";
import type { Writer } from "./write.ts";
import { fieldEnd, fieldStart, xml } from "./xml.ts";

type Heading = Extract<View, { type: "heading" }>;

const headingsIn = (nodes: View[]): Heading[] =>
  nodes.flatMap((node) => {
    if (node.type === "heading") return [node];
    return "children" in node ? headingsIn(node.children) : [];
  });

/** A list that Word can make again, with page numbers, when asked to. It has none until then, as only Word knows them. */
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

export const frontOf = (
  nodes: View[],
  title: string | null,
  writer: Writer,
  { contents_depth: deepest }: Options,
) => {
  const listed = headingsIn(nodes).filter(({ depth }) => depth <= deepest);
  const entries = listed.map((heading, index) => {
    const anchor = writer.bookmark(heading.id);
    return new Paragraph({
      style: `TOC${heading.depth}`,
      children: [
        ...(index === 0 ? fieldStart(`TOC \\o "1-${deepest}" \\h \\z \\u`) : []),
        new InternalHyperlink({ anchor, children: writer.brief(heading) }),
        ...(index === listed.length - 1 ? [fieldEnd()] : []),
      ],
    });
  });
  return [
    ...(title?.trim() ? [new Paragraph({ style: "Title", children: textRuns(title) })] : []),
    ...(entries.length ? [new Contents(entries)] : []),
  ];
};
