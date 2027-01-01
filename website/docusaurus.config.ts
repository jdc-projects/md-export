import { join } from "node:path";
import type { Options as Redirects } from "@docusaurus/plugin-client-redirects";
import type { Options, ThemeConfig } from "@docusaurus/preset-classic";
import type { Config } from "@docusaurus/types";
import type { PluginOptions as Search } from "@easyops-cn/docusaurus-search-local";
import type { PluginOptions as Pages } from "docusaurus-plugin-llms";
import { themes } from "prism-react-renderer";
import { withQuotes } from "./quote.mts";
import released from "./versions.json";

// Their docs are gone, as search engines went on showing them.
const removed = ["1.1", "1.2", "1.3"];

const url = "https://md-export.jdc-projects.dev";
const repository = "https://github.com/jdc-projects/md-export";

export default {
  title: "md-export",
  tagline: "Turns Markdown into polished PDFs, Word files and web pages",
  url,
  favicon: "img/logo.svg",
  headTags: [
    // For programs that take no SVG, and for the home screen of a phone.
    { tagName: "link", attributes: { rel: "icon", href: "/favicon.ico", sizes: "32x32" } },
    { tagName: "link", attributes: { rel: "apple-touch-icon", href: "/img/made/phone.png" } },
  ],
  baseUrl: "/",
  trailingSlash: true, // GitHub Pages would otherwise redirect each page there
  onBrokenLinks: "throw",
  onBrokenAnchors: "throw",
  onDuplicateRoutes: "throw",
  future: {
    v4: {
      removeLegacyPostBuildHeadAttribute: true,
      useCssCascadeLayers: false, // as for older browsers, it makes Docusaurus's own colours win over ours
      siteStorageNamespacing: true,
      fasterByDefault: true,
      mdx1CompatDisabledByDefault: true,
    },
    faster: { rspackPersistentCache: false }, // it does not notice a change to a file that a page quotes
  },
  markdown: {
    format: "detect", // a .md file is ordinary Markdown, where < and { mean nothing
    mermaid: true,
    preprocessor: ({ fileContent }) => withQuotes(fileContent, join(__dirname, "..")),
    hooks: { onBrokenMarkdownLinks: "throw", onBrokenMarkdownImages: "throw" },
  },
  themes: [
    "@docusaurus/theme-mermaid",
    [
      "@easyops-cn/docusaurus-search-local",
      { docsRouteBasePath: "/", indexBlog: false, hashed: true } satisfies Partial<Search>,
    ],
  ],
  plugins: [
    [
      "@docusaurus/plugin-client-redirects",
      {
        createRedirects: (path: string) =>
          /^\/(trunk|older-versions|changelog|search)\//.test(path)
            ? []
            : removed.map((version) => `/${version}${path}`),
      } satisfies Redirects,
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
      } satisfies Pages,
    ],
  ],
  presets: [
    [
      "classic",
      {
        docs: {
          routeBasePath: "/",
          sidebarPath: "./sidebars.ts",
          editUrl: `${repository}/edit/trunk/website/`,
          versions: {
            current: { label: "trunk", path: "trunk", noIndex: true },
            // Search engines would show these beside the latest release's, which say much the same.
            ...Object.fromEntries(released.slice(1).map((version) => [version, { noIndex: true }])),
          },
        },
        blog: false,
        sitemap: { ignorePatterns: ["/search/"] },
        theme: { customCss: "./src/css/custom.css" },
      } satisfies Options,
    ],
  ],
  themeConfig: {
    image: "img/made/preview.png",
    metadata: [
      { property: "og:image:width", content: "1200" },
      { property: "og:image:height", content: "630" },
      { property: "og:image:alt", content: "The logo of md-export, a page with a #" },
    ],
    colorMode: { respectPrefersColorScheme: true },
    navbar: {
      title: "md-export",
      logo: { alt: "md-export logo", src: "img/logo.svg" },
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
  } satisfies ThemeConfig,
} satisfies Config;
