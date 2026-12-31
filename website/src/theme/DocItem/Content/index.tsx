// Adds the Markdown of the page, which the build writes, to its top. docs/decisions/0017-copy-button.md says why it is ours.
import Head from "@docusaurus/Head";
import { useDoc } from "@docusaurus/plugin-content-docs/client";
import type { Props } from "@theme/DocItem/Content";
import Content from "@theme-original/DocItem/Content";
import { useState } from "react";

async function fetchText(address: string) {
  const response = await fetch(address);
  if (!response.ok) throw new Error(`${address}: ${response.status}`);
  return new Blob([await response.text()], { type: "text/plain" });
}

export default function ContentWithMarkdown(props: Props) {
  const { permalink, slug } = useDoc().metadata;
  const markdown = slug === "/" ? `${permalink}index.md` : permalink.replace(/\/?$/, ".md");
  const [label, setLabel] = useState("Copy as Markdown");

  const copy = async () => {
    try {
      // Safari only allows it at once after the click, so it gets the promise.
      await navigator.clipboard.write([new ClipboardItem({ "text/plain": fetchText(markdown) })]);
      setLabel("Copied");
    } catch (error) {
      console.error(error);
      setLabel("Could not copy");
    }
    setTimeout(() => setLabel("Copy as Markdown"), 2000);
  };

  return (
    <>
      <Head>
        <link rel="alternate" type="text/markdown" href={markdown} />
      </Head>
      <div className="page-markdown">
        <button
          type="button"
          className="button button--secondary button--sm"
          onClick={() => void copy()}
        >
          <span aria-live="polite">{label}</span>
        </button>
        <a href={markdown}>View as Markdown</a>
      </div>
      <Content {...props} />
    </>
  );
}
