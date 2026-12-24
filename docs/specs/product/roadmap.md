# Roadmap

## Version 1

| In                                                                 | Out                                                       |
| ------------------------------------------------------------------ | --------------------------------------------------------- |
| CLI on macOS, Linux and Windows                                    | Web server, API or desktop app (the core allows for them) |
| CommonMark, GitHub Flavored Markdown (GFM) and front matter        | Other input languages                                     |
| Mermaid diagrams                                                   | Other diagram languages, except through plugins           |
| PDF: page numbers, bookmarks, highlighted code, accessibility tags | CSS themes and raw HTML, except through a renderer plugin |
| One config file for styling, behaviour and plugins                 | Installing plugins or their runtimes                      |

## Fast follows

Built-in transforms, added soon after version 1. They also test the architecture: each should need no
change to the core or the [plugin contract](../architecture/plugins.md) beyond being registered. If one
does, its ticket says why. Each starts disabled, so an upgrade changes no existing document or config.

| Transform       | Does                                                   | Tests                                     |
| --------------- | ------------------------------------------------------ | ----------------------------------------- |
| **Callouts**    | Draws GitHub's `> [!NOTE]` and its siblings as boxes   | Matching ordinary nodes; boxes            |
| **Maths**       | Draws `$...$` and `$$...$$`                            | Optional syntax; images in a line of text |
| **Includes**    | Brings in other Markdown files, or parts of code files | Reading files; parsing more Markdown      |
| **Data tables** | Turns a CSV or JSON file into a table                  | Reading files; producing tables           |
| **Charts**      | Draws Vega-Lite code blocks                            | A second JavaScript library in the engine |

## Ideas

Not committed to: other diagram languages (Graphviz, PlantUML, D2, WaveDrom), variables, filtering
sections by audience, link handling, OpenAPI documents, citations, QR codes, emoji shortcodes and music
notation. A table of contents with page numbers, page breaks and page references belong to a renderer,
because transforms run before pages exist.
