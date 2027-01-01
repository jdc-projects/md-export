---
search_title: Mermaid diagrams in Markdown
description: Draw Mermaid diagrams in a PDF, Word file, web page or image made from Markdown, and set their theme.
---

# Mermaid

Draws code blocks marked `mermaid` as diagrams, with [Mermaid](https://mermaid.js.org) itself. Every type of diagram in its
documentation works.

````md title="diagram.md"
```mermaid
sequenceDiagram
  accTitle: Ordering tea
  Ada->>Grace: Tea?
  Grace-->>Ada: Yes please
```
````

`accTitle` and `accDescr` become the text that a screen reader reads.

A diagram can also be [in a file of its own](includes.md#diagrams-and-charts), such as `flow.mmd`.

```yaml title="md-export.yaml"
version: 1
plugins:
  mermaid:
    options:
      theme: neutral
      config:
        flowchart:
          curve: linear
        themeVariables:
          lineColor: "#ff0000"
```

| Option    | Default  | Meaning                                                                                                                                               |
| --------- | -------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| `theme`   | `design` | `design` for the colours of your [design](../designs.md), or one of [Mermaid's themes](https://mermaid.js.org/config/theming.html), such as `default` |
| `shadows` | `false`  | The theme's shadows around boxes. In a PDF they turn each box into a picture, which is slower to draw                                                 |
| `config`  | `{}`     | Any other [Mermaid setting](https://mermaid.js.org/config/schema-docs/config.html)                                                                    |

- **A diagram's own settings win** over these.
- **With a design**, diagrams have its colours, unless the option `theme` or the diagram names a theme. Sankey, event modelling and Cynefin diagrams, and the icons of architecture diagrams, keep Mermaid's. Without
  a design, so do all others.
- **A broken diagram stops the conversion**, unless the config has `on_error: warn`.
- **Fonts are the built-in ones**, whatever a diagram asks for, so that it looks the same everywhere.
- **Dates** are always in UTC, and "today" is the document's date.
- **Extra layouts and icon packs** that Mermaid publishes separately, such as ELK, are not included. Mermaid falls back to
  simpler ones, with a warning.
