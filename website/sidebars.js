export default {
  docs: [
    "index",
    "install",
    "quick-start",
    {
      type: "category",
      label: "Using md-export",
      collapsed: false,
      items: ["command-line", "config", "jobs", "markdown", "safety", "ci", "troubleshooting"],
    },
    {
      type: "category",
      label: "Plugins",
      collapsed: false,
      link: { type: "doc", id: "plugins/index" },
      items: [
        "plugins/pdf",
        "plugins/mermaid",
        "plugins/callouts",
        "plugins/charts",
        "plugins/includes",
        "plugins/maths",
        "plugins/tables",
        "plugins/writing",
        "plugins/contract",
      ],
    },
    "reference/commands",
  ],
};
