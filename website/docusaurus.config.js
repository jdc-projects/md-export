import { themes } from "prism-react-renderer";

// Their docs are gone, as search engines went on showing them.
const removed = ["1.1", "1.2", "1.3"];

const url = "https://md-export.jdc-projects.dev";
const repository = "https://github.com/jdc-projects/md-export";

/** @type {import("@docusaurus/types").Config} */
export default {
  title: "md-export",
  tagline: "Turns Markdown into polished PDFs, web pages and images",
  url,
  baseUrl: "/",
  trailingSlash: true, // GitHub Pages would otherwise redirect each page there
  onBrokenLinks: "throw",
  onBrokenAnchors: "throw",
  onDuplicateRoutes: "throw",
  future: { v4: true, faster: true },
  markdown: {
    format: "detect", // a .md file is ordinary Markdown, where < and { mean nothing
    mermaid: true,
    hooks: { onBrokenMarkdownLinks: "throw", onBrokenMarkdownImages: "throw" },
  },
  themes: [
    "@docusaurus/theme-mermaid",
    [
      "@easyops-cn/docusaurus-search-local",
      { docsRouteBasePath: "/", indexBlog: false, hashed: true },
    ],
  ],
  plugins: [
    [
      "@docusaurus/plugin-client-redirects",
      {
        createRedirects: (path) =>
          /^\/(trunk|older-versions|changelog|search)\//.test(path)
            ? []
            : removed.map((version) => `/${version}${path}`),
      },
    ],
    [
      "docusaurus-plugin-llms",
      {
        versions: "auto", // or trunk's docs would be at the latest release's addresses
        generateMarkdownFiles: true,
        rewriteImageUrls: true,
        includeOrder: ["index", "install", "quick-start"].map(
          (page) => `{docs,versioned_docs/*}/${page}.md`,
        ),
        rootContent:
          "Each page is in Markdown, and llms-full.txt has them all in one file. " +
          `The [changelog](${url}/changelog/) says what changed in each version.`,
      },
    ],
  ],
  presets: [
    [
      "classic",
      {
        docs: {
          routeBasePath: "/",
          sidebarPath: "./sidebars.js",
          editUrl: `${repository}/edit/trunk/website/`,
          versions: { current: { label: "trunk", path: "trunk", noIndex: true } },
        },
        blog: false,
        theme: { customCss: "./src/css/custom.css" },
      },
    ],
  ],
  themeConfig: {
    colorMode: { respectPrefersColorScheme: true },
    navbar: {
      title: "md-export",
      items: [
        { type: "docSidebar", sidebarId: "docs", label: "Docs", position: "left" },
        { to: "/changelog/", label: "Changelog", position: "left" },
        {
          type: "docsVersionDropdown",
          position: "right",
          dropdownItemsAfter: [{ to: "/older-versions/", label: "Older versions" }],
        },
        { href: repository, label: "GitHub", position: "right" },
      ],
    },
    prism: {
      theme: themes.github,
      darkTheme: themes.dracula,
      additionalLanguages: ["bash", "powershell", "toml", "json"],
    },
  },
};
