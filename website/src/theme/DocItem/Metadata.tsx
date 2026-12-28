// Lets a page have a `search_title` in its front matter, for search results and link previews alone: `title` would also rename it in the
// sidebar and in its Markdown.
import { useDoc } from "@docusaurus/plugin-content-docs/client";
import { PageMetadata } from "@docusaurus/theme-common";

export default function Metadata() {
  const { metadata, frontMatter } = useDoc();
  const title = "search_title" in frontMatter ? String(frontMatter.search_title) : metadata.title;
  return <PageMetadata title={title} description={metadata.description} />;
}
