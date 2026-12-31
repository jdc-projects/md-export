import type { SidebarsConfig } from "@docusaurus/plugin-content-docs";

export default {
  docs: [
    "index",
    "install",
    "quick-start",
    "examples",
    {
      type: "category",
      label: "Guides",
      collapsed: false,
      items: [
        "guides/pdf-with-mermaid",
        "guides/word",
        "guides/folder-as-one-pdf",
        "guides/github-actions",
      ],
    },
    {
      type: "category",
      label: "Using md-export",
      collapsed: false,
      items: [
        "command-line",
        "config",
        "designs",
        "fonts",
        "jobs",
        "front-matter",
        "variables",
        "markdown",
        "safety",
        "ci",
        "troubleshooting",
      ],
    },
    {
      type: "category",
      label: "Plugins",
      collapsed: false,
      link: { type: "doc", id: "plugins/index" },
      items: [
        {
          type: "category",
          label: "Renderers",
          collapsed: false,
          link: {
            type: "generated-index",
            slug: "/plugins/renderers",
            description:
              "A renderer writes the finished document in a format. The one that runs is the one for the format you ask for.",
          },
          items: ["plugins/html", "plugins/pdf", "plugins/png", "plugins/docx"],
        },
        {
          type: "category",
          label: "Transforms",
          collapsed: false,
          link: {
            type: "generated-index",
            slug: "/plugins/transforms",
            description:
              "A transform changes parts of a document before it is written. Mermaid is on from the start, and you turn on the others in your config.",
          },
          items: [
            "plugins/mermaid",
            "plugins/callouts",
            "plugins/charts",
            "plugins/contents",
            "plugins/emoji",
            "plugins/includes",
            "plugins/maths",
            "plugins/numbering",
            "plugins/qr",
            "plugins/tables",
          ],
        },
        {
          type: "category",
          label: "Make your own",
          collapsed: false,
          items: ["plugins/writing", "plugins/examples", "plugins/contract"],
        },
      ],
    },
    "reference/commands",
  ],
} satisfies SidebarsConfig;
