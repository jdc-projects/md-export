import { themes } from "prism-react-renderer";

const repository = "https://github.com/jdc-projects/md-export";

/** @type {import("@docusaurus/types").Config} */
export default {
  title: "md-export",
  tagline: "Turns Markdown into polished PDFs, web pages and images",
  url: "https://md-export.jdc-projects.dev",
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
  presets: [
    [
      "classic",
      {
        docs: {
          routeBasePath: "/",
          sidebarPath: "./sidebars.js",
          editUrl: `${repository}/edit/trunk/website/`,
          versions: { current: { label: "trunk", path: "trunk" } },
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
        { type: "docsVersionDropdown", position: "right" },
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
